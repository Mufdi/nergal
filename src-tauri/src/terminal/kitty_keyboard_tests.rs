use super::kitty_keyboard::{Route, encode, kitty_keys_active, route};
use super::types::TerminalKeyEvent;

const F1: u16 = 1;
const F5: u16 = 5;
const F9: u16 = 9;
const F13: u16 = 13;

// L legacy termwiz, T direct text, D direct bytes, E the Escape wrapper, K kitty encoder bytes.
#[derive(Clone, Copy)]
enum Cell {
    L,
    T,
    D(&'static [u8]),
    E,
    K(&'static [u8]),
}

pub(crate) fn ev(code: &str, key: &str, mods: &str) -> TerminalKeyEvent {
    let mut chars = key.chars();
    let single_printable =
        matches!((chars.next(), chars.next()), (Some(c), None) if !c.is_control());
    TerminalKeyEvent {
        code: code.to_string(),
        key: key.to_string(),
        text: single_printable.then(|| key.to_string()),
        ctrl: mods.contains('c'),
        shift: mods.contains('s'),
        alt: mods.contains('a'),
        meta: mods.contains('m'),
    }
}

fn mismatch(name: &str, flags: u16, event: &TerminalKeyEvent, cell: Cell) -> Option<String> {
    let got = route(event, flags);
    let want = match cell {
        Cell::L => Route::Legacy,
        Cell::T => Route::Text,
        Cell::D(bytes) => Route::Direct(bytes),
        Cell::E => Route::Escape,
        Cell::K(_) => Route::Kitty,
    };
    if got != want {
        return Some(format!(
            "{name} @flags {flags}: route {got:?}, want {want:?}"
        ));
    }
    let Cell::K(bytes) = cell else {
        return None;
    };
    let encoded = encode(event, flags);
    (encoded.as_deref() != Some(bytes)).then(|| {
        format!(
            "{name} @flags {flags}: encode {:?}, want {:?}",
            encoded.map(|b| String::from_utf8_lossy(&b).into_owned()),
            String::from_utf8_lossy(bytes)
        )
    })
}

type Row = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    [Cell; 3],
);

use Cell::{D, E, K, L, T};

#[rustfmt::skip]
const ROWS: &[Row] = &[
    ("1 Enter", "Enter", "Enter", "", [D(b"\r"), D(b"\r"), K(b"\x1b[13;1u")]),
    ("2 Shift+Enter", "Enter", "Enter", "s", [K(b"\x1b[13;2u"), K(b"\x1b[13;2u"), K(b"\x1b[13;2u")]),
    ("3 Ctrl+Enter", "Enter", "Enter", "c", [K(b"\x1b[13;5u"), K(b"\x1b[13;5u"), K(b"\x1b[13;5u")]),
    ("4 Alt+Enter", "Enter", "Enter", "a", [K(b"\x1b[13;3u"), K(b"\x1b[13;3u"), K(b"\x1b[13;3u")]),
    ("5 Escape", "Escape", "Escape", "", [E, E, K(b"\x1b[27;1u")]),
    ("6 Ctrl+Escape", "Escape", "Escape", "c", [K(b"\x1b[27;5u"), K(b"\x1b[27;5u"), K(b"\x1b[27;5u")]),
    ("6 Alt+Escape", "Escape", "Escape", "a", [K(b"\x1b[27;3u"), K(b"\x1b[27;3u"), K(b"\x1b[27;3u")]),
    ("6 Shift+Escape", "Escape", "Escape", "s", [K(b"\x1b[27;2u"), K(b"\x1b[27;2u"), K(b"\x1b[27;2u")]),
    ("7 Tab", "Tab", "Tab", "", [D(b"\t"), D(b"\t"), K(b"\x1b[9;1u")]),
    ("8 Shift+Tab", "Tab", "Tab", "s", [K(b"\x1b[9;2u"), K(b"\x1b[9;2u"), K(b"\x1b[9;2u")]),
    ("9 Backspace", "Backspace", "Backspace", "", [D(b"\x7f"), D(b"\x7f"), K(b"\x1b[127;1u")]),
    ("10 Ctrl+Backspace", "Backspace", "Backspace", "c", [K(b"\x1b[127;5u"), K(b"\x1b[127;5u"), K(b"\x1b[127;5u")]),
    ("11 Delete", "Delete", "Delete", "", [L, L, L]),
    ("12 Ctrl+Delete", "Delete", "Delete", "c", [L, L, L]),
    ("13 a", "KeyA", "a", "", [T, T, T]),
    ("14 Shift+a", "KeyA", "A", "s", [T, T, T]),
    ("15 Shift+Space", "Space", " ", "s", [T, T, T]),
    ("16 Alt+a", "KeyA", "a", "a", [K(b"\x1b[97;3u"), K(b"\x1b[97;3u"), K(b"\x1b[97;3u")]),
    ("17 Ctrl+c", "KeyC", "c", "c", [K(b"\x1b[99;5u"), K(b"\x1b[99;5u"), K(b"\x1b[99;5u")]),
    ("18 Ctrl+Shift+a", "KeyA", "A", "cs", [K(b"\x1b[97;6u"), K(b"\x1b[97:65;6u"), K(b"\x1b[97;6u")]),
    ("19 Ctrl+Space", "Space", " ", "c", [K(b"\x1b[32;5u"), K(b"\x1b[32;5u"), K(b"\x1b[32;5u")]),
    ("20 Space", "Space", " ", "", [T, T, K(b"\x1b[32;1u")]),
    ("21 e-acute", "Semicolon", "é", "", [T, T, K(b"\x1b[233;1u")]),
    ("22 Alt+e-acute", "Semicolon", "é", "a", [K(b"\x1b[233;3u"), K(b"\x1b[233;3u"), K(b"\x1b[233;3u")]),
    ("23 IME text", "IME", "é", "", [T, T, T]),
    ("24 Up", "ArrowUp", "ArrowUp", "", [L, L, L]),
    ("24 Ctrl+Up", "ArrowUp", "ArrowUp", "c", [L, L, L]),
    ("25 Home", "Home", "Home", "", [L, L, L]),
    ("25 End", "End", "End", "", [L, L, L]),
    ("25 PageUp", "PageUp", "PageUp", "", [L, L, L]),
    ("25 Insert", "Insert", "Insert", "", [L, L, L]),
    ("26 F1", "F1", "F1", "", [L, L, L]),
    ("26 Ctrl+F5", "F5", "F5", "c", [L, L, L]),
    ("27 F13", "F13", "F13", "", [K(b"\x1b[57376;1u"), K(b"\x1b[57376;1u"), K(b"\x1b[57376;1u")]),
    ("28 Numpad1 typed 1", "Numpad1", "1", "", [T, T, K(b"\x1b[57400;129u")]),
    ("29 Numpad1 typed End", "Numpad1", "End", "", [L, L, L]),
    ("29 Numpad8 typed ArrowUp", "Numpad8", "ArrowUp", "", [L, L, L]),
    ("30 NumpadEnter", "NumpadEnter", "Enter", "", [D(b"\r"), D(b"\r"), K(b"\x1b[57414;1u")]),
    ("31 Ctrl+NumpadEnter", "NumpadEnter", "Enter", "c", [K(b"\x1b[13;5u"), K(b"\x1b[13;5u"), K(b"\x1b[57414;5u")]),
    ("31 Shift+NumpadEnter", "NumpadEnter", "Enter", "s", [K(b"\x1b[13;2u"), K(b"\x1b[13;2u"), K(b"\x1b[57414;2u")]),
];

#[rustfmt::skip]
const F13_ROWS: &[(&str, &str, &str, &str, Cell)] = &[
    ("13 a", "KeyA", "a", "", K(b"\x1b[97;1u")),
    ("14 Shift+a", "KeyA", "A", "s", T),
    ("21 e-acute", "Semicolon", "é", "", K(b"\x1b[233;1u")),
];

fn failures_for_column(index: usize, flags: u16) -> Vec<String> {
    ROWS.iter()
        .filter_map(|(name, code, key, mods, cells)| {
            mismatch(name, flags, &ev(code, key, mods), cells[index])
        })
        .collect()
}

#[test]
fn kitty_keys_are_active_only_when_disambiguate_or_report_all_keys_is_set() {
    let active: Vec<u16> = [0u16, 1, 2, 4, 5, 8, 9, 16]
        .into_iter()
        .filter(|f| kitty_keys_active(*f))
        .collect();
    assert_eq!(active, vec![1, 5, 8, 9]);
}

#[test]
fn matrix_at_flags_1_routes_and_encodes_each_key() {
    assert_eq!(failures_for_column(0, F1), Vec::<String>::new());
}

#[test]
fn matrix_at_flags_5_routes_and_encodes_each_key() {
    assert_eq!(failures_for_column(1, F5), Vec::<String>::new());
}

#[test]
fn matrix_at_flags_9_routes_and_encodes_each_key() {
    assert_eq!(failures_for_column(2, F9), Vec::<String>::new());
}

#[test]
fn report_all_keys_with_alternate_keys_escapes_unshifted_text_but_keeps_shifted_text() {
    let failures: Vec<String> = F13_ROWS
        .iter()
        .filter_map(|(name, code, key, mods, cell)| {
            mismatch(name, F13, &ev(code, key, mods), *cell)
        })
        .collect();
    assert_eq!(failures, Vec::<String>::new());
}

#[test]
fn a_control_character_is_never_routed_as_text() {
    let control = ev("Unidentified", "\u{1}", "");
    assert_ne!(route(&control, F5), Route::Text);
}

#[test]
fn flags_that_hold_neither_disambiguate_nor_all_keys_leave_every_key_legacy() {
    let enter_ctrl = ev("Enter", "Enter", "c");
    assert_eq!(route(&enter_ctrl, 2), Route::Legacy);
    assert_eq!(route(&enter_ctrl, 0), Route::Legacy);
}
