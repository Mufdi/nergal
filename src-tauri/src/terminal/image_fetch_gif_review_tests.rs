use std::sync::Arc;

use termwiz::image::{ImageData, ImageDataType};

use super::image_fetch::{GIF_DECODES, payload_for};

const SIZE: u32 = 8;

fn encode(colors: &[[u8; 4]]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = image::codecs::gif::GifEncoder::new(&mut out);
        for color in colors {
            let img = image::RgbaImage::from_pixel(SIZE, SIZE, image::Rgba(*color));
            let delay = image::Delay::from_numer_denom_ms(100, 1);
            encoder
                .encode_frame(image::Frame::from_parts(img, 0, 0, delay))
                .expect("frame encodes");
        }
    }
    out
}

fn image_of(bytes: Vec<u8>) -> ImageData {
    ImageData::with_data(ImageDataType::EncodedFile(bytes))
}

fn frame_count(payload: &[u8]) -> u32 {
    u32::from_le_bytes([payload[9], payload[10], payload[11], payload[12]])
}

#[test]
fn a_gif_without_its_trailer_animates_the_complete_frames() {
    let mut gif = encode(&[[200, 0, 0, 255], [0, 200, 0, 255], [0, 0, 200, 255]]);
    assert_eq!(gif.pop(), Some(0x3B));

    let payload = payload_for(&image_of(gif)).expect("no error");

    assert_eq!(payload[0], 2);
    assert_eq!(frame_count(&payload), 3);
}

#[test]
fn a_gif_cut_inside_its_second_frame_serves_the_still() {
    let one = encode(&[[10, 0, 0, 255]]).len();
    let two = encode(&[[10, 0, 0, 255], [0, 11, 0, 255]]).len();
    let mut gif = encode(&[[10, 0, 0, 255], [0, 11, 0, 255], [0, 0, 12, 255]]);
    gif.truncate((one + two) / 2);

    let payload = payload_for(&image_of(gif.clone())).expect("no error");

    assert_eq!(payload[0], 1);
    assert_eq!(&payload[9..], gif.as_slice());
}

#[test]
fn a_gif_that_fell_back_to_still_is_not_decoded_again() {
    let one = encode(&[[20, 0, 0, 255]]).len();
    let mut gif = encode(&[[20, 0, 0, 255], [0, 21, 0, 255], [0, 0, 22, 255]]);
    gif.truncate(one + 5);
    let image = Arc::new(image_of(gif));

    let before = GIF_DECODES.with(|n| n.get());
    let first = payload_for(&image).expect("no error");
    let after_first = GIF_DECODES.with(|n| n.get());
    let second = payload_for(&image).expect("no error");
    let after_second = GIF_DECODES.with(|n| n.get());

    assert_eq!(first[0], 1);
    assert_eq!(second, first);
    assert_eq!(after_first - before, 1);
    assert_eq!(after_second, after_first);
}
