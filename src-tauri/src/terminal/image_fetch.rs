use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, LazyLock, Mutex, Weak};

use termwiz::image::{ImageData, ImageDataType};

use super::session::TerminalSession;

const KIND_RGBA: u8 = 0;
const KIND_ENCODED: u8 = 1;
const KIND_ANIMATED: u8 = 2;
const HEADER_LEN: usize = 9;
// Matches the frontend cache's accepted frame count, so a payload it would refuse is never built.
const MAX_ANIMATION_FRAMES: usize = 1000;
// Mirrors wezterm's check_image_dimensions cap so a decoded image never exceeds what the terminal accepts.
const MAX_DECODED_BYTES: u64 = 100_000_000;
// image 0.24's TIFF decoder splits max_alloc between the output buffer and the strip buffer, and a single-strip image needs both at full size plus the copy.
const MAX_DECODER_WORK_BYTES: u64 = 3 * MAX_DECODED_BYTES;
// One decode at the cap peaks near 300 MB, and a small compressed file can reach it, so a burst of hostile images must not decode all at once.
const DECODE_PERMITS: usize = 2;

static DECODE_SLOTS: LazyLock<tokio::sync::Semaphore> =
    LazyLock::new(|| tokio::sync::Semaphore::new(DECODE_PERMITS));

// A still-falling GIF can cost up to ~100 MB of decode work, and the frontend refetches it whenever the session is shown again.
const STILL_MEMO_CAP: usize = 256;

#[derive(Default)]
struct StillMemo {
    seen: HashSet<[u8; 32]>,
    order: VecDeque<[u8; 32]>,
}

static STILL_GIFS: LazyLock<Mutex<StillMemo>> = LazyLock::new(Mutex::default);

fn is_known_still(hash: &[u8; 32]) -> bool {
    STILL_GIFS
        .lock()
        .map(|memo| memo.seen.contains(hash))
        .unwrap_or(false)
}

fn remember_still(hash: [u8; 32]) {
    let Ok(mut memo) = STILL_GIFS.lock() else {
        return;
    };
    if !memo.seen.insert(hash) {
        return;
    }
    memo.order.push_back(hash);
    if memo.order.len() > STILL_MEMO_CAP
        && let Some(oldest) = memo.order.pop_front()
    {
        memo.seen.remove(&oldest);
    }
}

#[cfg(test)]
thread_local! {
    pub(crate) static GIF_DECODES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub fn decode_slots() -> &'static tokio::sync::Semaphore {
    &DECODE_SLOTS
}

/// The permit moves into the blocking closure, so dropping this future cannot free a slot while the decode still runs.
pub async fn payload_for_bounded(image: Arc<ImageData>) -> Result<Vec<u8>, ImageFetchError> {
    let permit = decode_slots()
        .acquire()
        .await
        .map_err(|_| ImageFetchError::UnsupportedFormat)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        payload_for(&image)
    })
    .await
    .map_err(|_| ImageFetchError::UnsupportedFormat)?
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFetchError {
    MalformedHash,
    UnknownHash,
    Dropped,
    UnsupportedFormat,
}

impl std::fmt::Display for ImageFetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::MalformedHash => "malformed image hash",
            Self::UnknownHash => "unknown image hash",
            Self::Dropped => "image no longer held by the terminal",
            Self::UnsupportedFormat => "unsupported image format",
        })
    }
}

impl std::error::Error for ImageFetchError {}

/// Weak entries so a registered image never outlives wezterm's own LRU.
#[derive(Default)]
pub struct ImageRegistry {
    images: HashMap<[u8; 32], Weak<ImageData>>,
}

impl ImageRegistry {
    pub fn insert(&mut self, image: &Arc<ImageData>) {
        self.images.insert(image.hash(), Arc::downgrade(image));
    }

    pub fn get(&self, hash: &[u8; 32]) -> Result<Arc<ImageData>, ImageFetchError> {
        self.images
            .get(hash)
            .ok_or(ImageFetchError::UnknownHash)?
            .upgrade()
            .ok_or(ImageFetchError::Dropped)
    }

    pub fn prune(&mut self) {
        self.images.retain(|_, image| image.strong_count() > 0);
    }
}

pub fn parse_hash_hex(hex: &str) -> Result<[u8; 32], ImageFetchError> {
    let bytes = hex.as_bytes();
    if bytes.len() != 64 {
        return Err(ImageFetchError::MalformedHash);
    }
    let mut out = [0u8; 32];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = (nibble(bytes[2 * i])? << 4) | nibble(bytes[2 * i + 1])?;
    }
    Ok(out)
}

fn nibble(c: u8) -> Result<u8, ImageFetchError> {
    match c {
        b'0'..=b'9' => Ok(c - b'0'),
        b'a'..=b'f' => Ok(c - b'a' + 10),
        b'A'..=b'F' => Ok(c - b'A' + 10),
        _ => Err(ImageFetchError::MalformedHash),
    }
}

pub fn hash_to_hex(hash: &[u8; 32]) -> String {
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn image_payload(
    session: &TerminalSession,
    hash: &[u8; 32],
) -> Result<Vec<u8>, ImageFetchError> {
    let image = session.image_registry().get(hash)?;
    payload_for(&image)
}

/// Header: kind u8, width u32 LE, height u32 LE; then the pixels or file bytes.
pub fn payload_for(image: &ImageData) -> Result<Vec<u8>, ImageFetchError> {
    let bytes = match &*image.data() {
        ImageDataType::Rgba8 {
            data,
            width,
            height,
            ..
        } => return Ok(pack(KIND_RGBA, *width, *height, data)),
        data @ ImageDataType::EncodedFile(bytes) if is_allowed_encoding(bytes) => {
            if is_gif(bytes) && !is_known_still(&image.hash()) {
                match animated_gif_payload(bytes) {
                    Some(animated) => return Ok(animated),
                    None => remember_still(image.hash()),
                }
            }
            let (width, height) = data
                .dimensions()
                .map_err(|_| ImageFetchError::UnsupportedFormat)?;
            return Ok(pack(KIND_ENCODED, width, height, bytes));
        }
        ImageDataType::EncodedFile(bytes) => {
            if !matches!(
                image::guess_format(bytes),
                Ok(image::ImageFormat::Tiff | image::ImageFormat::Bmp | image::ImageFormat::WebP)
            ) {
                return Err(ImageFetchError::UnsupportedFormat);
            }
            bytes.clone()
        }
        _ => return Err(ImageFetchError::UnsupportedFormat),
    };
    let (width, height, rgba) = decode_to_rgba(&bytes)?;
    Ok(pack(KIND_RGBA, width, height, &rgba))
}

fn is_gif(bytes: &[u8]) -> bool {
    bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")
}

/// `None` sends the file down the encoded path, which WebKit decodes as a still frame; every limit and every decoder failure lands there instead of surfacing an error.
fn animated_gif_payload(bytes: &[u8]) -> Option<Vec<u8>> {
    use image::{AnimationDecoder, ImageDecoder, codecs::gif::GifDecoder};

    #[cfg(test)]
    GIF_DECODES.with(|n| n.set(n.get() + 1));
    if !is_gif(bytes) {
        return None;
    }
    let mut decoder = GifDecoder::new(std::io::Cursor::new(bytes)).ok()?;
    let (width, height) = decoder.dimensions();
    let frame_size = u64::from(width) * u64::from(height) * 4 + 4;
    if frame_size.checked_mul(2)? > MAX_DECODED_BYTES {
        return None;
    }
    let mut limits = image::io::Limits::default();
    limits.max_alloc = Some(MAX_DECODER_WORK_BYTES);
    decoder.set_limits(limits).ok()?;

    let mut out = vec![0u8; HEADER_LEN + 4];
    let mut delays: Vec<u32> = Vec::new();
    let mut total = 0u64;
    for frame in decoder.into_frames() {
        let Ok(frame) = frame else {
            // Browsers animate a GIF that only lacks its trailer; a cut inside a frame keeps the still, as the decoder cannot tell the two apart.
            if delays.len() >= 2 && ends_on_block_boundary(bytes) {
                break;
            }
            return None;
        };
        total += frame_size;
        if delays.len() >= MAX_ANIMATION_FRAMES || total > MAX_DECODED_BYTES {
            return None;
        }
        let (numer, denom) = frame.delay().numer_denom_ms();
        delays.push(numer.div_ceil(denom.max(1)));
        let buffer = frame.into_buffer();
        if buffer.dimensions() != (width, height) {
            return None;
        }
        out.extend_from_slice(buffer.as_raw());
    }
    if delays.len() < 2 {
        return None;
    }
    out[0] = KIND_ANIMATED;
    out[1..5].copy_from_slice(&width.to_le_bytes());
    out[5..9].copy_from_slice(&height.to_le_bytes());
    out[HEADER_LEN..HEADER_LEN + 4]
        .copy_from_slice(&u32::try_from(delays.len()).ok()?.to_le_bytes());
    for delay in delays {
        out.extend_from_slice(&delay.to_le_bytes());
    }
    Some(out)
}

fn ends_on_block_boundary(bytes: &[u8]) -> bool {
    fn skip_sub_blocks(bytes: &[u8], mut at: usize) -> Option<usize> {
        loop {
            let len = usize::from(*bytes.get(at)?);
            at += 1 + len;
            if len == 0 {
                return (at <= bytes.len()).then_some(at);
            }
        }
    }
    fn color_table_len(packed: u8) -> usize {
        if packed & 0x80 == 0 {
            0
        } else {
            3 << (usize::from(packed & 0x07) + 1)
        }
    }

    let Some(&screen_packed) = bytes.get(10) else {
        return false;
    };
    let mut at = 13 + color_table_len(screen_packed);
    loop {
        if at == bytes.len() {
            return true;
        }
        let next = match bytes.get(at) {
            Some(0x21) => skip_sub_blocks(bytes, at + 2),
            Some(0x2C) => bytes
                .get(at + 9)
                .and_then(|&packed| skip_sub_blocks(bytes, at + 10 + color_table_len(packed) + 1)),
            _ => None,
        };
        match next {
            Some(n) => at = n,
            None => return false,
        }
    }
}

fn pack(kind: u8, width: u32, height: u32, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER_LEN + body.len());
    out.push(kind);
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.extend_from_slice(body);
    out
}

fn decode_to_rgba(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), ImageFetchError> {
    use image::codecs::{bmp::BmpDecoder, tiff::TiffDecoder, webp::WebPDecoder};

    let unsupported = |_| ImageFetchError::UnsupportedFormat;
    let cursor = std::io::Cursor::new(bytes);
    match image::guess_format(bytes).map_err(unsupported)? {
        image::ImageFormat::Tiff => decode_with(TiffDecoder::new(cursor).map_err(unsupported)?),
        image::ImageFormat::Bmp => decode_with(BmpDecoder::new(cursor).map_err(unsupported)?),
        image::ImageFormat::WebP => decode_with(WebPDecoder::new(cursor).map_err(unsupported)?),
        _ => Err(ImageFetchError::UnsupportedFormat),
    }
}

fn decode_with<'a>(
    mut decoder: impl image::ImageDecoder<'a>,
) -> Result<(u32, u32, Vec<u8>), ImageFetchError> {
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) * 4 > MAX_DECODED_BYTES {
        return Err(ImageFetchError::UnsupportedFormat);
    }
    let mut limits = image::io::Limits::default();
    limits.max_alloc = Some(MAX_DECODER_WORK_BYTES);
    decoder
        .set_limits(limits)
        .map_err(|_| ImageFetchError::UnsupportedFormat)?;
    let decoded = image::DynamicImage::from_decoder(decoder)
        .map_err(|_| ImageFetchError::UnsupportedFormat)?;
    Ok((
        decoded.width(),
        decoded.height(),
        decoded.into_rgba8().into_raw(),
    ))
}

fn is_allowed_encoding(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(&[0xff, 0xd8, 0xff])
        || bytes.starts_with(b"GIF87a")
        || bytes.starts_with(b"GIF89a")
}
