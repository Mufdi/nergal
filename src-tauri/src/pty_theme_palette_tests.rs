use super::{invalidate_all, store_theme_palette};
use crate::terminal::config::{AnsiCell, AnsiPalette, NergalTerminalConfig, set_ansi};
use crate::terminal::{GridDiffer, TerminalSession};
use std::sync::{Arc, Mutex, RwLock};

fn palette_with_red(red: [u8; 3]) -> AnsiPalette {
    let mut palette = [[0u8; 3]; 16];
    palette[1] = red;
    palette
}

fn live_session(ansi: &AnsiCell) -> (TerminalSession, Arc<Mutex<GridDiffer>>) {
    let mut s = TerminalSession::with_config(
        20,
        3,
        Box::new(std::io::sink()),
        NergalTerminalConfig::with_theme(Arc::new(RwLock::new(None)), Arc::clone(ansi)),
    );
    s.advance_bytes(b"\x1b[31mx");
    let differ = Arc::new(Mutex::new(GridDiffer::new()));
    let first = differ
        .lock()
        .unwrap()
        .compute_update("s", &s.grid_snapshot());
    assert!(first.is_some(), "first emission must happen");
    (s, differ)
}

#[test]
fn a_theme_switch_re_emits_every_row_with_the_new_color() {
    let ansi: AnsiCell = Arc::new(RwLock::new(None));
    set_ansi(&ansi, Some(palette_with_red([207, 34, 46])));
    let (mut s, differ) = live_session(&ansi);

    assert!(store_theme_palette(
        &ansi,
        Some(palette_with_red([1, 2, 3]))
    ));
    invalidate_all(std::slice::from_ref(&differ));

    let update = differ
        .lock()
        .unwrap()
        .compute_update("s", &s.grid_snapshot())
        .expect("invalidated differ must emit");
    assert_eq!(update.rows.len(), update.total_rows);
    assert_eq!(update.rows[0].cells[0].fg, Some([1, 2, 3, 255]));
}

#[test]
fn an_unchanged_palette_neither_reports_a_change_nor_re_emits() {
    let ansi: AnsiCell = Arc::new(RwLock::new(None));
    assert!(store_theme_palette(
        &ansi,
        Some(palette_with_red([207, 34, 46]))
    ));
    let (mut s, differ) = live_session(&ansi);

    assert!(!store_theme_palette(
        &ansi,
        Some(palette_with_red([207, 34, 46]))
    ));
    let update = differ
        .lock()
        .unwrap()
        .compute_update("s", &s.grid_snapshot());
    assert!(update.is_none());
}

#[test]
fn clearing_a_stored_palette_falls_back_to_the_wezterm_default() {
    let ansi: AnsiCell = Arc::new(RwLock::new(None));
    assert!(store_theme_palette(
        &ansi,
        Some(palette_with_red([207, 34, 46]))
    ));
    let (mut s, differ) = live_session(&ansi);

    assert!(store_theme_palette(&ansi, None));
    invalidate_all(std::slice::from_ref(&differ));

    let update = differ
        .lock()
        .unwrap()
        .compute_update("s", &s.grid_snapshot())
        .expect("invalidated differ must emit");
    assert_eq!(update.rows[0].cells[0].fg, Some([0xcc, 0x55, 0x55, 255]));
}

#[test]
fn clearing_an_empty_slot_reports_no_change() {
    let ansi: AnsiCell = Arc::new(RwLock::new(None));
    assert!(!store_theme_palette(&ansi, None));
}
