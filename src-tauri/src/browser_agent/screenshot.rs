use super::host::{RawSnapshot, SnapshotRegion};

pub const MAX_SIDE: u32 = 1568;
pub const FULL_PAGE_CUT: u32 = 8000;
pub const FULL_PAGE_LIMIT: u32 = 16000;
pub const FULL_PAGE_AREA_LIMIT: u64 = 48_000_000;
pub const SURFACE_AREA_BUDGET: u64 = 64_000_000;
pub const PNG_LIMIT: usize = 1536 * 1024;
const JPEG_QUALITY: u8 = 80;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CssRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PixelRect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CropPlan {
    pub region: SnapshotRegion,
    pub crop: PixelRect,
    pub out_w: u32,
    pub out_h: u32,
    pub truncated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    Png,
    Jpeg,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    pub mime: &'static str,
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

fn device(css: f64, dpr: f64) -> u32 {
    (css * dpr).round().max(0.0) as u32
}

#[cfg(test)]
pub fn plan_output(
    viewport_w: u32,
    viewport_h: u32,
    dpr: f64,
    scroll_height_css: f64,
    full_page: bool,
    element: Option<CssRect>,
) -> CropPlan {
    plan_output_sized(
        viewport_w,
        viewport_h,
        dpr,
        0.0,
        scroll_height_css,
        full_page,
        element,
    )
}

/// The page measures in CSS pixels and the engine snapshot is in device pixels, so every size here
/// is multiplied by `dpr` first and the limits count device pixels. `viewport_*` are device pixels.
/// A full-document capture is as wide as the document, so the width counts against the area limit.
pub fn plan_output_sized(
    viewport_w: u32,
    viewport_h: u32,
    dpr: f64,
    scroll_width_css: f64,
    scroll_height_css: f64,
    full_page: bool,
    element: Option<CssRect>,
) -> CropPlan {
    let visible = PixelRect {
        x: 0,
        y: 0,
        w: viewport_w,
        h: viewport_h,
    };
    let (region, crop, truncated) = match element {
        Some(rect) => (
            SnapshotRegion::Visible,
            PixelRect {
                x: device(rect.x, dpr),
                y: device(rect.y, dpr),
                w: device(rect.width, dpr).max(1),
                h: device(rect.height, dpr).max(1),
            },
            false,
        ),
        None if full_page => {
            let document_h = device(scroll_height_css, dpr);
            let document_w = device(scroll_width_css, dpr).max(viewport_w);
            let area = u64::from(document_w) * u64::from(document_h);
            if document_h > FULL_PAGE_LIMIT || area > FULL_PAGE_AREA_LIMIT {
                (SnapshotRegion::Visible, visible, true)
            } else {
                (
                    SnapshotRegion::FullDocument,
                    PixelRect {
                        h: document_h.clamp(1, FULL_PAGE_CUT),
                        ..visible
                    },
                    document_h > FULL_PAGE_CUT,
                )
            }
        }
        None => (SnapshotRegion::Visible, visible, false),
    };
    let (out_w, out_h) = scale_to(crop.w, crop.h, MAX_SIDE);
    CropPlan {
        region,
        crop,
        out_w,
        out_h,
        truncated,
    }
}

/// Which side a full-page capture was cut on: past the area limit while within the height limit it
/// is the width that pushed it over.
pub fn cut_dimension(document_w: u32, document_h: u32) -> &'static str {
    let area = u64::from(document_w) * u64::from(document_h);
    if area > FULL_PAGE_AREA_LIMIT && document_h <= FULL_PAGE_LIMIT {
        "wider"
    } else {
        "taller"
    }
}

pub fn scale_to(w: u32, h: u32, max_side: u32) -> (u32, u32) {
    let longest = w.max(h);
    if longest <= max_side || longest == 0 {
        return (w, h);
    }
    let scale = |side: u32| ((f64::from(side) * f64::from(max_side)) / f64::from(longest)).round();
    ((scale(w) as u32).max(1), (scale(h) as u32).max(1))
}

pub fn pick_format(png_len: usize) -> ImageFormat {
    if png_len > PNG_LIMIT {
        ImageFormat::Jpeg
    } else {
        ImageFormat::Png
    }
}

/// Cairo's ARGB32 is premultiplied and stored as BGRA bytes on little-endian machines.
pub fn argb32_to_rgba(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for &[blue, green, red, alpha] in bytes.as_chunks::<4>().0 {
        match alpha {
            255 => out.extend_from_slice(&[red, green, blue, 255]),
            0 => out.extend_from_slice(&[0, 0, 0, 0]),
            alpha => {
                let straight = |channel: u8| {
                    let value =
                        (u32::from(channel) * 255 + u32::from(alpha) / 2) / u32::from(alpha);
                    value.min(255) as u8
                };
                out.extend_from_slice(&[straight(red), straight(green), straight(blue), alpha]);
            }
        }
    }
    out
}

/// The engine hands the surface over whole, so its size is bounded before it is copied.
pub fn check_surface_area(width: u64, height: u64) -> Result<(), String> {
    if width.saturating_mul(height) > SURFACE_AREA_BUDGET {
        return Err(format!(
            "the page is too large to capture ({width}x{height} pixels)"
        ));
    }
    Ok(())
}

pub fn render(raw: &RawSnapshot, plan: &CropPlan) -> Result<Rendered, String> {
    check_surface_area(u64::from(raw.width), u64::from(raw.height))?;
    let expected = (raw.width as usize) * (raw.height as usize) * 4;
    if raw.width == 0 || raw.height == 0 || raw.argb32.len() != expected {
        return Err("the engine returned a snapshot with no usable pixels".into());
    }
    let x = plan.crop.x.min(raw.width - 1);
    let y = plan.crop.y.min(raw.height - 1);
    let w = plan.crop.w.min(raw.width - x).max(1);
    let h = plan.crop.h.min(raw.height - y).max(1);
    let mut cropped = Vec::with_capacity((w as usize) * (h as usize) * 4);
    for row in y..y + h {
        let start = ((row as usize) * (raw.width as usize) + x as usize) * 4;
        cropped.extend_from_slice(&argb32_to_rgba(
            &raw.argb32[start..start + (w as usize) * 4],
        ));
    }
    let mut picture = image::RgbaImage::from_raw(w, h, cropped)
        .ok_or("the snapshot pixels do not fit their size")?;
    let (out_w, out_h) = scale_to(w, h, MAX_SIDE);
    if (out_w, out_h) != (w, h) {
        picture = image::imageops::resize(
            &picture,
            out_w,
            out_h,
            image::imageops::FilterType::Triangle,
        );
    }
    let png = encode_png(&picture)?;
    if pick_format(png.len()) == ImageFormat::Png {
        return Ok(Rendered {
            mime: "image/png",
            bytes: png,
            width: out_w,
            height: out_h,
        });
    }
    Ok(Rendered {
        mime: "image/jpeg",
        bytes: encode_jpeg(&picture)?,
        width: out_w,
        height: out_h,
    })
}

fn encode_png(picture: &image::RgbaImage) -> Result<Vec<u8>, String> {
    use image::ImageEncoder;

    let mut bytes = Vec::new();
    image::codecs::png::PngEncoder::new(&mut bytes)
        .write_image(
            picture.as_raw(),
            picture.width(),
            picture.height(),
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|err| format!("encoding the PNG failed: {err}"))?;
    Ok(bytes)
}

fn encode_jpeg(picture: &image::RgbaImage) -> Result<Vec<u8>, String> {
    let rgb = image::DynamicImage::ImageRgba8(picture.clone()).to_rgb8();
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY)
        .encode(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|err| format!("encoding the JPEG failed: {err}"))?;
    Ok(bytes)
}
