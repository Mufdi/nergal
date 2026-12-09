use super::TerminalSession;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;

// 64x48 solid PNG; the `image` crate is not a direct dependency.
const PNG_64X48_B64: &str = "iVBORw0KGgoAAAANSUhEUgAAAEAAAAAwCAIAAAAuKetIAAAAQElEQVR42u3PQQkAAAgAsetfWiv4FQYrsKZeS0BAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEDgagGlwfSmsRz7tgAAAABJRU5ErkJggg==";

fn session(cols: u16) -> TerminalSession {
    TerminalSession::new(cols, 4, Box::new(std::io::sink()))
}

fn chars(s: &mut TerminalSession, row: usize, upto: usize) -> Vec<String> {
    s.grid_snapshot().rows[row][..upto]
        .iter()
        .map(|c| c.ch.clone())
        .collect()
}

#[test]
fn a_wide_emoji_row_is_indexed_by_screen_column() {
    let mut s = session(20);
    s.advance_bytes("✅ https://a.test".as_bytes());
    assert_eq!(chars(&mut s, 0, 4), ["✅", "", " ", "h"]);
}

#[test]
fn a_cjk_row_has_an_empty_continuation_after_each_character() {
    let mut s = session(20);
    s.advance_bytes("中文".as_bytes());
    assert_eq!(chars(&mut s, 0, 4), ["中", "", "文", ""]);
}

#[test]
fn a_narrow_row_is_unchanged() {
    let mut s = session(20);
    s.advance_bytes(b"abc");
    assert_eq!(chars(&mut s, 0, 4), ["a", "b", "c", " "]);
}

#[test]
fn image_runs_after_a_wide_character_keep_their_screen_column() {
    let mut s =
        TerminalSession::new_with_pixels(80, 24, Some(800), Some(480), Box::new(std::io::sink()));
    let png = STANDARD
        .decode(PNG_64X48_B64)
        .expect("fixture is valid base64");
    let mut bytes = "中".as_bytes().to_vec();
    bytes.extend_from_slice(
        format!(
            "\x1b]1337;File=inline=1;size={}:{PNG_64X48_B64}\x07",
            png.len()
        )
        .as_bytes(),
    );
    s.advance_bytes(&bytes);
    let runs = &s.grid_snapshot().images[0];
    assert_eq!(runs.first().map(|r| r.col), Some(2));
}

#[test]
fn a_wide_cell_inside_a_colored_link_gets_a_continuation_with_the_same_link_and_background() {
    let mut s = session(20);
    s.advance_bytes(b"\x1b]8;;https://a.test\x07\x1b[41m\xe4\xb8\xad\x1b]8;;\x07\x1b[0m");
    let snap = s.grid_snapshot();
    let (owner, cont) = (&snap.rows[0][0], &snap.rows[0][1]);
    assert_eq!(owner.ch, "中");
    assert_eq!(cont.ch, "");
    assert_eq!(cont.hyperlink.as_deref(), Some("https://a.test"));
    assert_eq!(cont.bg, owner.bg);
    assert!(cont.bg.is_some());
}

#[test]
fn a_row_that_overflows_the_width_is_flagged_as_wrapped() {
    let mut s = session(10);
    s.advance_bytes(b"abcdefghijklmno");
    let wrapped = s.grid_snapshot().wrapped;
    assert!(wrapped[0], "row 0 continues on row 1");
    assert!(!wrapped[1], "row 1 ends the logical line");
}
