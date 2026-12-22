use super::*;
use crate::terminal::config::NergalTerminalConfig;

// Scrollback 10 plus 3 screen rows: 13 retained rows, so 30 lines have filled the ring.
fn full_ring_scrolled_up_two() -> TerminalSession {
    let mut s = TerminalSession::with_config(
        20,
        3,
        Box::new(std::io::sink()),
        NergalTerminalConfig::new().with_scrollback(10),
    );
    write_lines(&mut s, 0..30);
    s.grid_snapshot();
    s.scroll_by(2);
    assert_eq!(view(&mut s), ["line26", "line27", "line28"]);
    s
}

fn write_lines(s: &mut TerminalSession, range: std::ops::Range<usize>) {
    let text: String = range.map(|i| format!("line{i:02}\r\n")).collect();
    s.advance_bytes(text.as_bytes());
}

fn view(s: &mut TerminalSession) -> Vec<String> {
    s.grid_snapshot()
        .rows
        .iter()
        .map(|row| {
            let text: String = row.iter().map(|c| c.ch.as_str()).collect();
            text.trim_end().to_string()
        })
        .collect()
}

#[test]
fn anchor_holds_the_view_when_a_full_ring_evicts_rows() {
    let mut s = full_ring_scrolled_up_two();

    write_lines(&mut s, 30..32);

    assert_eq!(view(&mut s), ["line26", "line27", "line28"]);
}

#[test]
fn anchor_clamps_to_the_oldest_row_once_the_anchored_rows_are_evicted() {
    let mut s = full_ring_scrolled_up_two();

    write_lines(&mut s, 30..50);

    assert_eq!(view(&mut s), ["line38", "line39", "line40"]);
}
