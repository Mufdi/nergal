use super::{Parsed, PlaceholderCell, ROW_COLUMN_DIACRITICS, Tile, parse_cell, resolve_line};
use std::sync::Arc;
use termwiz::color::{ColorAttribute, SrgbaTuple};
use termwiz::image::{ImageData, ImageDataType};

const EPS: f32 = 1e-4;
const CELL_W: u32 = 10;
const CELL_H: u32 = 20;

type Lookup = (Arc<ImageData>, u32, u32, u32, u32);
type Expected = (usize, usize, [f32; 4], [u16; 4]);

fn image(width: u32, height: u32) -> Arc<ImageData> {
    Arc::new(ImageData::with_data(ImageDataType::new_single_frame(
        width,
        height,
        vec![0; (width * height * 4) as usize],
    )))
}

fn entry(width: u32, height: u32, columns: u32, rows: u32) -> Lookup {
    (image(width, height), width, height, columns, rows)
}

fn holding(id: u32, held: Lookup) -> impl Fn(u32) -> Option<Lookup> {
    move |asked| (asked == id).then(|| held.clone())
}

fn cell(col: usize, text: &str, fg: ColorAttribute) -> PlaceholderCell {
    PlaceholderCell {
        col,
        parsed: parse_cell(text).expect("test text starts with U+10EEEE"),
        fg,
        underline: ColorAttribute::Default,
    }
}

fn palette(n: u8) -> ColorAttribute {
    ColorAttribute::PaletteIndex(n)
}

fn assert_runs(actual: &[Tile], expected: &[Expected]) {
    assert_eq!(actual.len(), expected.len(), "number of runs");
    for (tile, (col, span, uv, pad)) in actual.iter().zip(expected) {
        assert_eq!((tile.col as usize, tile.span as usize), (*col, *span));
        let got_uv = [tile.u0, tile.v0, tile.u1, tile.v1];
        for (g, e) in got_uv.iter().zip(uv) {
            assert!((g - e).abs() < EPS, "uv {got_uv:?} vs {uv:?}");
        }
        let got_pad = [
            tile.pad_left as u16,
            tile.pad_top as u16,
            tile.pad_right as u16,
            tile.pad_bottom as u16,
        ];
        assert_eq!(&got_pad, pad);
    }
}

#[test]
fn the_diacritic_table_has_297_sorted_entries_with_known_ends() {
    assert_eq!(ROW_COLUMN_DIACRITICS.len(), 297);
    assert!(ROW_COLUMN_DIACRITICS.windows(2).all(|w| w[0] < w[1]));
    assert_eq!(ROW_COLUMN_DIACRITICS[0] as u32, 0x0305);
    assert_eq!(ROW_COLUMN_DIACRITICS[1] as u32, 0x030D);
    assert_eq!(ROW_COLUMN_DIACRITICS[2] as u32, 0x030E);
    assert_eq!(ROW_COLUMN_DIACRITICS[296] as u32, 0x1D244);
}

#[test]
fn parse_cell_reads_row_column_and_high_byte() {
    assert_eq!(
        parse_cell("\u{10EEEE}\u{305}\u{30D}\u{30E}"),
        Some(Parsed::Placeholder {
            row: Some(0),
            col: Some(1),
            msb: Some(2)
        })
    );
    assert_eq!(
        parse_cell("\u{10EEEE}\u{30D}"),
        Some(Parsed::Placeholder {
            row: Some(1),
            col: None,
            msb: None
        })
    );
    assert_eq!(
        parse_cell("\u{10EEEE}"),
        Some(Parsed::Placeholder {
            row: None,
            col: None,
            msb: None
        })
    );
}

#[test]
fn parse_cell_accepts_the_largest_high_byte_index() {
    assert_eq!(
        parse_cell("\u{10EEEE}\u{305}\u{305}\u{A8E5}"),
        Some(Parsed::Placeholder {
            row: Some(0),
            col: Some(0),
            msb: Some(255)
        })
    );
}

#[test]
fn parse_cell_rejects_what_kitty_does_not_define() {
    let malformed = [
        ("a character outside the table", "\u{10EEEE}\u{301}"),
        (
            "a fourth combining character",
            "\u{10EEEE}\u{305}\u{305}\u{305}\u{305}",
        ),
        (
            "a high byte index above 255",
            "\u{10EEEE}\u{305}\u{305}\u{A8E6}",
        ),
    ];
    for (name, text) in malformed {
        assert_eq!(parse_cell(text), Some(Parsed::Malformed), "{name}");
    }
}

#[test]
fn parse_cell_ignores_text_that_is_not_a_placeholder() {
    for text in ["", "a", "\u{305}", "\u{10EEED}\u{305}"] {
        assert_eq!(parse_cell(text), None, "{text:?}");
    }
}

#[test]
fn a_2x2_placeholder_draws_two_runs() {
    let held = holding(42, entry(20, 40, 2, 2));
    let row0 = [
        cell(0, "\u{10EEEE}\u{305}\u{305}", palette(42)),
        cell(1, "\u{10EEEE}\u{305}\u{30D}", palette(42)),
    ];
    let row1 = [
        cell(0, "\u{10EEEE}\u{30D}\u{305}", palette(42)),
        cell(1, "\u{10EEEE}\u{30D}\u{30D}", palette(42)),
    ];

    assert_runs(
        &resolve_line(&row0, &held, CELL_W, CELL_H),
        &[(0, 2, [0.0, 0.0, 1.0, 0.5], [0; 4])],
    );
    assert_runs(
        &resolve_line(&row1, &held, CELL_W, CELL_H),
        &[(0, 2, [0.0, 0.5, 1.0, 1.0], [0; 4])],
    );
}

#[test]
fn row_diacritics_alone_are_enough() {
    let held = holding(42, entry(30, 40, 3, 2));
    let row0 = [
        cell(0, "\u{10EEEE}\u{305}", palette(42)),
        cell(1, "\u{10EEEE}", palette(42)),
        cell(2, "\u{10EEEE}", palette(42)),
    ];
    let row1 = [
        cell(0, "\u{10EEEE}\u{30D}", palette(42)),
        cell(1, "\u{10EEEE}", palette(42)),
        cell(2, "\u{10EEEE}", palette(42)),
    ];

    assert_runs(
        &resolve_line(&row0, &held, CELL_W, CELL_H),
        &[(0, 3, [0.0, 0.0, 1.0, 0.5], [0; 4])],
    );
    assert_runs(
        &resolve_line(&row1, &held, CELL_W, CELL_H),
        &[(0, 3, [0.0, 0.5, 1.0, 1.0], [0; 4])],
    );
}

#[test]
fn the_third_diacritic_adds_the_high_byte() {
    let held = holding(33554474, entry(10, 20, 1, 1));
    let cells = [cell(0, "\u{10EEEE}\u{305}\u{305}\u{30E}", palette(42))];

    assert_runs(
        &resolve_line(&cells, &held, CELL_W, CELL_H),
        &[(0, 1, [0.0, 0.0, 1.0, 1.0], [0; 4])],
    );
}

#[test]
fn a_true_color_names_a_24_bit_id() {
    let held = holding(658188, entry(10, 20, 1, 1));
    let fg = ColorAttribute::TrueColorWithDefaultFallback(SrgbaTuple(
        10.0 / 255.0,
        11.0 / 255.0,
        12.0 / 255.0,
        1.0,
    ));
    let cells = [cell(0, "\u{10EEEE}\u{305}\u{305}", fg)];

    assert_runs(
        &resolve_line(&cells, &held, CELL_W, CELL_H),
        &[(0, 1, [0.0, 0.0, 1.0, 1.0], [0; 4])],
    );
}

#[test]
fn a_fitted_image_is_centered() {
    let held = holding(5, entry(25, 30, 3, 2));
    let row0 = [
        cell(0, "\u{10EEEE}\u{305}\u{305}", palette(5)),
        cell(1, "\u{10EEEE}\u{305}\u{30D}", palette(5)),
        cell(2, "\u{10EEEE}\u{305}\u{30E}", palette(5)),
    ];
    let row1 = [
        cell(0, "\u{10EEEE}\u{30D}\u{305}", palette(5)),
        cell(1, "\u{10EEEE}\u{30D}\u{30D}", palette(5)),
        cell(2, "\u{10EEEE}\u{30D}\u{30E}", palette(5)),
    ];

    assert_runs(
        &resolve_line(&row0, &held, CELL_W, CELL_H),
        &[(0, 3, [0.0, 0.0, 1.0, 0.5], [0, 2, 0, 0])],
    );
    assert_runs(
        &resolve_line(&row1, &held, CELL_W, CELL_H),
        &[(0, 3, [0.0, 0.5, 1.0, 1.0], [0, 0, 0, 2])],
    );
}

#[test]
fn a_cell_outside_the_fitted_image_has_no_run() {
    // 10x10 image in a 1x3 box of 10x20 cells: fitted rows span y 25..35, only row 1.
    let held = holding(42, entry(10, 10, 1, 3));
    let at_row = |row_mark: &str| {
        [cell(
            0,
            &format!("\u{10EEEE}{row_mark}\u{305}"),
            palette(42),
        )]
    };

    assert_eq!(
        resolve_line(&at_row("\u{305}"), &held, CELL_W, CELL_H).len(),
        0
    );
    assert_eq!(
        resolve_line(&at_row("\u{30D}"), &held, CELL_W, CELL_H).len(),
        1
    );
    assert_eq!(
        resolve_line(&at_row("\u{30E}"), &held, CELL_W, CELL_H).len(),
        0
    );
}

#[test]
fn cells_that_name_nothing_drawable_have_no_run() {
    let held = holding(42, entry(20, 40, 2, 2));
    let cases = [
        (
            "an unknown id",
            cell(0, "\u{10EEEE}\u{305}\u{305}", palette(7)),
        ),
        (
            "a malformed cell",
            cell(0, "\u{10EEEE}\u{301}", palette(42)),
        ),
        (
            "the default foreground",
            cell(0, "\u{10EEEE}\u{305}\u{305}", ColorAttribute::Default),
        ),
        (
            "a column past the box",
            cell(0, "\u{10EEEE}\u{305}\u{30E}", palette(42)),
        ),
        (
            "a row past the box",
            cell(0, "\u{10EEEE}\u{30E}\u{305}", palette(42)),
        ),
    ];
    for (name, placeholder) in cases {
        assert_eq!(
            resolve_line(&[placeholder], &held, CELL_W, CELL_H).len(),
            0,
            "{name}"
        );
    }
}

#[test]
fn a_value_no_rule_supplies_counts_as_zero() {
    let held = holding(42, entry(20, 40, 2, 2));
    let cells = [cell(4, "\u{10EEEE}", palette(42))];

    assert_runs(
        &resolve_line(&cells, &held, CELL_W, CELL_H),
        &[(4, 1, [0.0, 0.0, 0.5, 0.5], [0; 4])],
    );
}

#[test]
fn a_left_neighbor_of_another_color_supplies_nothing() {
    let both = |id: u32| -> Option<Lookup> { (id == 42 || id == 43).then(|| entry(20, 40, 2, 2)) };
    let cells = [
        cell(0, "\u{10EEEE}\u{30D}\u{30D}", palette(42)),
        cell(1, "\u{10EEEE}", palette(43)),
    ];

    assert_runs(
        &resolve_line(&cells, &both, CELL_W, CELL_H),
        &[
            (0, 1, [0.5, 0.5, 1.0, 1.0], [0; 4]),
            (1, 1, [0.0, 0.0, 0.5, 0.5], [0; 4]),
        ],
    );
}

#[test]
fn cells_separated_by_a_gap_are_separate_runs() {
    let held = holding(42, entry(20, 40, 2, 2));
    let cells = [
        cell(0, "\u{10EEEE}\u{305}\u{305}", palette(42)),
        cell(2, "\u{10EEEE}\u{305}\u{30D}", palette(42)),
    ];

    assert_runs(
        &resolve_line(&cells, &held, CELL_W, CELL_H),
        &[
            (0, 1, [0.0, 0.0, 0.5, 0.5], [0; 4]),
            (2, 1, [0.5, 0.0, 1.0, 0.5], [0; 4]),
        ],
    );
}
