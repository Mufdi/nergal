use super::{SixelModes, needs_extra_row};
use termwiz::escape::parser::Parser;
use termwiz::escape::{Action, Sixel};

fn parse(bytes: &[u8]) -> Vec<Action> {
    Parser::new().parse_as_vec(bytes)
}

fn sixel_from(raster: Option<(u32, u32)>, bands: usize, trailing_newline: bool) -> Sixel {
    let mut bytes = b"\x1bPq".to_vec();
    if let Some((w, h)) = raster {
        bytes.extend_from_slice(format!("\"1;1;{w};{h}").as_bytes());
    }
    bytes.extend_from_slice(b"#0;2;100;0;0");
    for band in 0..bands {
        bytes.extend_from_slice(b"#0!16~");
        if band + 1 < bands || trailing_newline {
            bytes.push(b'-');
        }
    }
    bytes.extend_from_slice(b"\x1b\\");
    let sixel = parse(&bytes).into_iter().find_map(|a| match a {
        Action::Sixel(s) => Some(*s),
        _ => None,
    });
    sixel.expect("bytes parse to a sixel")
}

fn bands_for(height: u32) -> usize {
    height.div_ceil(6) as usize
}

const CELL_HEIGHTS: [u32; 5] = [8, 17, 18, 19, 20];

#[test]
fn chafa_1_8_framing_with_a_dash_after_every_band_needs_the_extra_row() {
    for cell_h in CELL_HEIGHTS {
        let h = 4 * cell_h;
        let sixel = sixel_from(Some((16, h)), bands_for(h), true);
        assert!(
            needs_extra_row(&sixel, cell_h, SixelModes::default()),
            "cell height {cell_h}"
        );
    }
}

#[test]
fn current_chafa_framing_without_a_dash_after_the_last_band_needs_no_extra_row() {
    for cell_h in CELL_HEIGHTS {
        let h = 4 * cell_h;
        let sixel = sixel_from(Some((16, h)), bands_for(h), false);
        assert!(
            !needs_extra_row(&sixel, cell_h, SixelModes::default()),
            "cell height {cell_h}"
        );
    }
}

#[test]
fn a_raster_height_padded_to_a_multiple_of_six_needs_no_extra_row() {
    for cell_h in CELL_HEIGHTS {
        let h = (4 * cell_h).div_ceil(6) * 6;
        let sixel = sixel_from(Some((16, h)), bands_for(h), false);
        assert!(
            !needs_extra_row(&sixel, cell_h, SixelModes::default()),
            "cell height {cell_h}"
        );
    }
}

#[test]
fn either_sixel_mode_suppresses_the_extra_row() {
    let sixel = sixel_from(Some((16, 32)), bands_for(32), true);
    assert!(needs_extra_row(&sixel, 8, SixelModes::default()));
    let display = SixelModes {
        display_mode: true,
        scrolls_right: false,
    };
    let scrolls = SixelModes {
        display_mode: false,
        scrolls_right: true,
    };
    assert!(!needs_extra_row(&sixel, 8, display));
    assert!(!needs_extra_row(&sixel, 8, scrolls));
}

#[test]
fn a_zero_sized_sixel_needs_no_extra_row() {
    let sixel = sixel_from(Some((0, 0)), 0, true);
    assert!(!needs_extra_row(&sixel, 8, SixelModes::default()));
}

#[test]
fn an_image_over_the_emulator_byte_cap_needs_no_extra_row() {
    let sixel = sixel_from(Some((10_000, 10_000)), 3, true);
    assert!(!needs_extra_row(&sixel, 8, SixelModes::default()));
}

#[test]
fn many_trailing_dashes_still_need_the_extra_row() {
    let mut bytes = b"\x1bPq\"1;1;16;16#0;2;100;0;0#0!16~-#0!16~-#0!16~-".to_vec();
    bytes.extend_from_slice(b"----------\x1b\\");
    let sixel = parse(&bytes)
        .into_iter()
        .find_map(|a| match a {
            Action::Sixel(s) => Some(*s),
            _ => None,
        })
        .expect("sixel");
    assert!(needs_extra_row(&sixel, 8, SixelModes::default()));
}

#[test]
fn observe_sets_and_resets_both_modes_and_clears_them_on_full_reset() {
    let mut modes = SixelModes::default();
    let feed = |modes: &mut SixelModes, bytes: &[u8]| {
        for action in parse(bytes) {
            modes.observe(&action);
        }
    };

    feed(&mut modes, b"\x1b[?80h");
    assert_eq!(
        modes,
        SixelModes {
            display_mode: true,
            scrolls_right: false
        }
    );
    feed(&mut modes, b"\x1b[?8452h");
    assert_eq!(
        modes,
        SixelModes {
            display_mode: true,
            scrolls_right: true
        }
    );
    feed(&mut modes, b"\x1b[?80l");
    assert_eq!(
        modes,
        SixelModes {
            display_mode: false,
            scrolls_right: true
        }
    );
    feed(&mut modes, b"\x1b[?80h\x1bc");
    assert_eq!(modes, SixelModes::default());
}

#[test]
fn chafa_1_8_raster_cut_down_to_a_multiple_of_six_needs_the_extra_row() {
    for (cell_h, rows) in [(17u32, 26u32), (19, 23), (20, 22)] {
        let h = rows * cell_h / 6 * 6;
        assert!(h < rows * cell_h, "cell height {cell_h} must lose pixels");
        let sixel = sixel_from(Some((16, h)), (h / 6) as usize, true);
        assert!(
            needs_extra_row(&sixel, cell_h, SixelModes::default()),
            "cell height {cell_h}"
        );
    }
}
