use super::{VirtualImage, VirtualImages, VirtualOp, VirtualPixels};
use crate::terminal::image_fetch::payload_for;
use crate::terminal::kitty_placeholder::{PlaceholderCell, Tile, parse_cell, resolve_line};
use std::io::Cursor;
use termwiz::color::ColorAttribute;
use termwiz::image::ImageDataType;

fn raw(width: u32, height: u32, bytes_per_pixel: u8, fill: u8) -> VirtualPixels {
    VirtualPixels::Raw {
        bytes_per_pixel,
        bytes: vec![fill; (width * height * u32::from(bytes_per_pixel)) as usize],
    }
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::new();
    image::DynamicImage::new_rgba8(width, height)
        .write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
        .expect("encode png fixture");
    out
}

fn store(image_id: u32, width: u32, height: u32, pixels: VirtualPixels) -> VirtualOp {
    VirtualOp::Store {
        image_id,
        width,
        height,
        pixels,
        columns: 2,
        rows: 2,
    }
}

fn held(images: &VirtualImages, id: u32) -> &VirtualImage {
    images.get(id).expect("the store holds this id")
}

fn rgba_bytes(image: &VirtualImage) -> Vec<u8> {
    let guard = image.data.data();
    let ImageDataType::Rgba8 { data, .. } = &*guard else {
        panic!("expected an Rgba8 image");
    };
    data.clone()
}

fn tiles_for(images: &VirtualImages, id: u32) -> Vec<Tile> {
    let cells: Vec<PlaceholderCell> = ["\u{10EEEE}\u{305}\u{305}", "\u{10EEEE}\u{305}\u{30D}"]
        .iter()
        .enumerate()
        .map(|(col, text)| PlaceholderCell {
            col,
            parsed: parse_cell(text).expect("placeholder text"),
            fg: ColorAttribute::PaletteIndex(id as u8),
            underline: ColorAttribute::Default,
        })
        .collect();
    let lookup = |asked: u32| {
        images
            .get(asked)
            .map(|i| (i.data.clone(), i.width, i.height, i.columns, i.rows))
    };
    resolve_line(&cells, lookup, 10, 20)
}

fn shape(tiles: &[Tile]) -> Vec<(usize, usize, [f32; 4])> {
    tiles
        .iter()
        .map(|t| (t.col as usize, t.span as usize, [t.u0, t.v0, t.u1, t.v1]))
        .collect()
}

#[test]
fn the_store_keeps_one_entry_per_id_and_a_new_store_replaces_it() {
    let mut images = VirtualImages::default();
    images.apply(store(1, 1, 1, raw(1, 1, 4, 0)));
    images.apply(store(1, 2, 2, raw(2, 2, 4, 0)));

    assert_eq!(images.len(), 1);
    assert_eq!((held(&images, 1).width, held(&images, 1).height), (2, 2));
}

#[test]
fn rgb_pixels_are_expanded_to_opaque_rgba() {
    let mut images = VirtualImages::default();
    images.apply(store(
        1,
        2,
        1,
        VirtualPixels::Raw {
            bytes_per_pixel: 3,
            bytes: vec![1, 2, 3, 4, 5, 6],
        },
    ));

    assert_eq!(
        rgba_bytes(held(&images, 1)),
        vec![1, 2, 3, 255, 4, 5, 6, 255]
    );
}

#[test]
fn a_24_bit_20x40_image_stores_3200_rgba_bytes() {
    let mut images = VirtualImages::default();
    images.apply(store(42, 20, 40, raw(20, 40, 3, 7)));

    let image = held(&images, 42);
    assert_eq!(rgba_bytes(image).len(), 3200);
    assert_eq!(
        (image.width, image.height, image.columns, image.rows),
        (20, 40, 2, 2)
    );
}

#[test]
fn a_png_is_kept_as_the_encoded_file_with_its_header_size() {
    let bytes = png(20, 40);
    let mut images = VirtualImages::default();
    images.apply(store(42, 20, 40, VirtualPixels::Png(bytes.clone())));

    let image = held(&images, 42);
    assert!(matches!(&*image.data.data(), ImageDataType::EncodedFile(b) if *b == bytes));
    assert_eq!((image.width, image.height), (20, 40));

    let payload = payload_for(&image.data).expect("a PNG entry is servable");
    assert_eq!(payload[0], 1);
    assert_eq!(payload[1..5], 20u32.to_le_bytes());
    assert_eq!(payload[5..9], 40u32.to_le_bytes());
    assert_eq!(payload[9..], bytes[..]);
}

#[test]
fn place_changes_columns_and_rows_only_for_a_held_id() {
    let mut images = VirtualImages::default();
    images.apply(store(42, 20, 40, raw(20, 40, 4, 0)));

    images.apply(VirtualOp::Place {
        image_id: 42,
        columns: 5,
        rows: 6,
    });
    images.apply(VirtualOp::Place {
        image_id: 9,
        columns: 5,
        rows: 6,
    });

    assert_eq!((held(&images, 42).columns, held(&images, 42).rows), (5, 6));
    assert!(images.get(9).is_none());
    assert_eq!(images.len(), 1);
}

#[test]
fn remove_drops_one_id_and_clear_drops_all() {
    let mut images = VirtualImages::default();
    images.apply(store(42, 1, 1, raw(1, 1, 4, 0)));
    images.apply(store(43, 1, 1, raw(1, 1, 4, 0)));

    images.apply(VirtualOp::Remove(42));
    assert!(images.get(42).is_none());
    assert_eq!(images.len(), 1);

    images.apply(VirtualOp::Clear);
    assert_eq!(images.len(), 0);
}

#[test]
fn a_png_entry_resolves_to_the_same_runs_as_the_rgba_one() {
    let mut images = VirtualImages::default();
    images.apply(store(42, 20, 40, raw(20, 40, 4, 9)));
    images.apply(store(43, 20, 40, VirtualPixels::Png(png(20, 40))));

    let from_rgba = shape(&tiles_for(&images, 42));
    let from_png = shape(&tiles_for(&images, 43));

    assert_eq!(from_rgba, vec![(0, 2, [0.0, 0.0, 1.0, 0.5])]);
    assert_eq!(from_png, from_rgba);
}
