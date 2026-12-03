use super::TerminalSession;

fn session() -> TerminalSession {
    TerminalSession::new_with_pixels(80, 24, Some(640), Some(192), Box::new(std::io::sink()))
}

fn sixel_16x16(trailing_newlines: usize) -> Vec<u8> {
    let mut bytes = b"\x1bPq\"1;1;16;16#0;2;100;0;0#0!16~-#0!16~-#0!16~".to_vec();
    bytes.extend(std::iter::repeat_n(b'-', trailing_newlines));
    bytes.extend_from_slice(b"\x1b\\");
    bytes
}

fn at(row: usize, col: usize) -> Vec<u8> {
    format!("\x1b[{row};{col}H").into_bytes()
}

fn cursor(s: &mut TerminalSession) -> (usize, usize) {
    let c = s.grid_snapshot().cursor;
    (c.y + 1, c.x + 1)
}

fn rows_with_images(s: &mut TerminalSession) -> Vec<usize> {
    s.grid_snapshot()
        .images
        .iter()
        .enumerate()
        .filter(|(_, runs)| !runs.is_empty())
        .map(|(i, _)| i + 1)
        .collect()
}

fn row_text(s: &mut TerminalSession, row: usize) -> String {
    s.grid_snapshot().rows[row - 1]
        .iter()
        .map(|c| c.ch.as_str())
        .collect::<String>()
        .trim_end()
        .to_owned()
}

fn feed(s: &mut TerminalSession, parts: &[&[u8]]) {
    let bytes: Vec<u8> = parts.concat();
    s.advance_bytes(&bytes);
}

#[test]
fn chafa_1_8_sixel_frames_stay_in_place() {
    let mut s = session();
    feed(&mut s, &[&at(5, 1)]);
    for _ in 0..50 {
        feed(&mut s, &[&sixel_16x16(1), b"\x1b[2A"]);
        assert_eq!(cursor(&mut s), (5, 1));
    }
    assert_eq!(rows_with_images(&mut s), vec![5, 6]);
}

#[test]
fn a_trailing_graphics_newline_adds_one_row() {
    let mut s = session();
    feed(&mut s, &[&at(1, 3), &sixel_16x16(1)]);
    assert_eq!(cursor(&mut s), (3, 3));
}

#[test]
fn without_a_trailing_graphics_newline_the_cursor_stays_on_the_last_image_row() {
    let mut s = session();
    feed(&mut s, &[&at(1, 1), &sixel_16x16(0)]);
    assert_eq!(cursor(&mut s), (2, 1));
}

#[test]
fn many_trailing_graphics_newlines_add_only_one_row() {
    let mut s = session();
    feed(&mut s, &[&at(1, 1), &sixel_16x16(10)]);
    assert_eq!(cursor(&mut s), (3, 1));
}

#[test]
fn sixel_display_mode_adds_no_row() {
    let mut s = session();
    feed(&mut s, &[b"\x1b[?80h", &at(5, 5), &sixel_16x16(1)]);
    assert_eq!(cursor(&mut s), (5, 5));
}

#[test]
fn sixel_scrolls_right_adds_no_row() {
    let mut s = session();
    feed(&mut s, &[b"\x1b[?8452h", &at(1, 1), &sixel_16x16(1)]);
    assert_eq!(cursor(&mut s), (2, 3));
}

#[test]
fn a_full_reset_turns_the_modes_off() {
    let mut s = session();
    feed(&mut s, &[b"\x1b[?80h\x1bc", &at(1, 1), &sixel_16x16(1)]);
    assert_eq!(cursor(&mut s), (3, 1));
}

#[test]
fn a_rejected_sixel_adds_no_row() {
    let mut s = session();
    feed(&mut s, &[&at(1, 1), b"\x1bPq\"1;1;0;0-\x1b\\"]);
    assert_eq!(cursor(&mut s), (1, 1));
}

#[test]
fn the_extra_row_comes_before_the_next_action() {
    let mut s = session();
    feed(&mut s, &[&at(1, 1), &sixel_16x16(1), b"X"]);
    assert_eq!(row_text(&mut s, 3), "X");
}

#[test]
fn the_rule_also_applies_to_reads_that_carry_kitty_actions() {
    let mut s = session();
    feed(
        &mut s,
        &[&at(1, 1), b"\x1b_Ga=d,d=a\x1b\\", &sixel_16x16(1), b"X"],
    );
    assert_eq!(row_text(&mut s, 3), "X");
}

#[test]
fn a_mode_set_in_one_read_applies_in_a_later_read_with_kitty_actions() {
    let mut s = session();
    feed(&mut s, &[&at(5, 5), b"\x1b[?80h"]);
    feed(&mut s, &[b"\x1b_Ga=d,d=a\x1b\\", &sixel_16x16(1)]);
    assert_eq!(cursor(&mut s), (5, 5));
}

#[test]
fn chafa_1_8_frames_cut_below_the_cell_grid_stay_in_place() {
    let mut s =
        TerminalSession::new_with_pixels(80, 24, Some(640), Some(408), Box::new(std::io::sink()));
    let mut frame = b"\x1bPq\"1;1;32;66".to_vec();
    for _ in 0..11 {
        frame.extend_from_slice(b"#0!32~-");
    }
    frame.extend_from_slice(b"\x1b\\\x1b[4A");
    feed(&mut s, &[&at(5, 1)]);
    for n in 0..20 {
        feed(&mut s, &[&frame]);
        assert_eq!(cursor(&mut s), (5, 1), "frame {n}");
    }
    assert_eq!(rows_with_images(&mut s), vec![5, 6, 7, 8]);
}
