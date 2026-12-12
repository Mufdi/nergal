use super::*;
use crate::terminal::config::NergalTerminalConfig;
use crate::terminal::types::{ScrollOutcome, SearchResult};

fn session(cols: u16, rows: u16) -> TerminalSession {
    TerminalSession::new(cols, rows, Box::new(std::io::sink()))
}

fn lines(n: usize) -> String {
    (1..=n).map(|i| format!("line{i}\r\n")).collect()
}

fn find_in(bytes: &str, cols: u16, rows: u16, query: &str, case_sensitive: bool) -> SearchResult {
    let mut s = session(cols, rows);
    s.advance_bytes(bytes.as_bytes());
    // The session is dropped before matching: find_matches must not need it.
    let logical = s.collect_logical_lines();
    drop(s);
    find_matches(&logical, query, case_sensitive)
}

fn spans(result: &SearchResult) -> Vec<Vec<(i64, usize, usize)>> {
    result
        .matches
        .iter()
        .map(|m| {
            m.segments
                .iter()
                .map(|g| (g.stable_row, g.start_col, g.end_col))
                .collect()
        })
        .collect()
}

fn visible_index(s: &mut TerminalSession, needle: &str) -> Option<usize> {
    s.grid_snapshot().rows.iter().position(|row| {
        row.iter()
            .map(|c| c.ch.as_str())
            .collect::<String>()
            .contains(needle)
    })
}

#[test]
fn scrollback_matches_come_oldest_first_and_the_first_is_above_the_viewport() {
    let mut s = session(80, 5);
    s.advance_bytes(lines(20).trim_end().as_bytes());
    let result = find_matches(&s.collect_logical_lines(), "line1", false);

    let rows: Vec<i64> = result
        .matches
        .iter()
        .map(|m| m.segments[0].stable_row)
        .collect();
    let base = *rows.first().expect("line1 is in the scrollback");
    let mut expected = vec![base];
    expected.extend((9..=18).map(|offset| base + offset));
    assert_eq!(rows, expected);
    assert!(base < s.grid_snapshot().viewport_top);
}

#[test]
fn matching_is_case_insensitive_unless_the_toggle_says_otherwise() {
    let text = "Error: boom\r\nerror again";
    assert_eq!(find_in(text, 40, 5, "ERROR", false).matches.len(), 2);
    assert_eq!(find_in(text, 40, 5, "ERROR", true).matches.len(), 0);

    let sensitive = find_in(text, 40, 5, "error", true);
    assert_eq!(spans(&sensitive), vec![vec![(1, 0, 4)]]);
    assert_eq!(find_in(text, 40, 5, "error", false).matches.len(), 2);
}

#[test]
fn the_snapshot_keeps_the_raw_text_not_a_folded_copy() {
    let mut s = session(40, 5);
    s.advance_bytes(b"Error: boom");
    assert!(
        s.collect_logical_lines()
            .texts()
            .contains(&"Error: boom".to_string())
    );
}

#[test]
fn a_wrapped_match_is_split_into_one_segment_per_row() {
    let result = find_in("hello world", 10, 5, "world", false);
    assert_eq!(spans(&result), vec![vec![(0, 6, 9), (1, 0, 0)]]);
}

#[test]
fn columns_follow_the_screen_not_the_character_index() {
    let wide = find_in("ab中cd", 20, 5, "cd", false);
    assert_eq!(spans(&wide), vec![vec![(0, 4, 5)]]);

    let combined = find_in("e\u{301}x", 20, 5, "x", false);
    assert_eq!(spans(&combined), vec![vec![(0, 1, 1)]]);
}

#[test]
fn matches_do_not_overlap() {
    let result = find_in("aaaa", 20, 5, "aa", false);
    assert_eq!(spans(&result), vec![vec![(0, 0, 1)], vec![(0, 2, 3)]]);
}

#[test]
fn trailing_blanks_never_match() {
    assert!(find_in("ab", 20, 5, "  ", false).matches.is_empty());
    assert!(find_in("ab", 20, 5, "b ", false).matches.is_empty());
}

#[test]
fn an_empty_query_and_a_query_over_256_chars_match_nothing() {
    let text = "a".repeat(300);
    assert!(find_in(&text, 400, 5, "", false).matches.is_empty());
    assert!(
        find_in(&text, 400, 5, &"a".repeat(257), false)
            .matches
            .is_empty()
    );
    assert!(
        !find_in(&text, 400, 5, &"a".repeat(256), false)
            .matches
            .is_empty()
    );
}

#[test]
fn ten_thousand_and_one_matches_are_capped_and_flagged() {
    let text = "x\r\n".repeat(10_001);
    let result = find_in(&text, 10, 5, "x", false);
    assert_eq!(result.matches.len(), 10_000);
    assert!(result.truncated);
}

#[test]
fn stable_rows_survive_new_output() {
    let mut s = session(80, 5);
    s.advance_bytes(lines(20).as_bytes());
    let before = spans(&find_matches(&s.collect_logical_lines(), "line3", false));
    s.advance_bytes(lines(5).as_bytes());
    let after = spans(&find_matches(&s.collect_logical_lines(), "line3", false));
    assert_eq!(&after[..before.len()], &before[..]);
}

#[test]
fn an_alt_screen_search_reports_the_alt_screen() {
    let result = find_in("\x1b[?1049hmenu: save", 40, 5, "save", false);
    assert_eq!(result.matches.len(), 1);
    assert!(result.alt_screen);
}

#[test]
fn the_result_carries_the_epoch_of_the_session() {
    let mut s = session(80, 5);
    s.resize_with_pixels(60, 5, None, None);
    s.advance_bytes(b"abc");
    let result = find_matches(&s.collect_logical_lines(), "abc", false);
    assert_eq!(result.epoch, 1);
    assert_eq!(result.epoch, s.grid_snapshot().reflow_epoch);
}

fn history_session() -> TerminalSession {
    let mut s = session(20, 5);
    let text: String = (0..105).map(|i| format!("row{i:03}\r\n")).collect();
    s.advance_bytes(text.as_bytes());
    s
}

fn locate(s: &TerminalSession, query: &str) -> (i64, u64) {
    let result = find_matches(&s.collect_logical_lines(), query, true);
    (result.matches[0].segments[0].stable_row, result.epoch)
}

#[test]
fn scrolling_to_a_row_places_it_at_visible_index_two() {
    let mut s = history_session();
    s.grid_snapshot();
    let (row, epoch) = locate(&s, "row050");

    assert_eq!(s.scroll_to_stable_row(row, epoch), ScrollOutcome::Scrolled);
    assert_eq!(visible_index(&mut s, "row050"), Some(2));
    assert_eq!(s.grid_snapshot().viewport_top, row - 2);
}

#[test]
fn output_written_after_the_last_snapshot_does_not_move_the_target() {
    let mut s = history_session();
    s.grid_snapshot();
    let (row, epoch) = locate(&s, "row050");
    s.advance_bytes(lines(5).as_bytes());

    assert_eq!(s.scroll_to_stable_row(row, epoch), ScrollOutcome::Scrolled);
    assert_eq!(visible_index(&mut s, "row050"), Some(2));
    assert_eq!(s.grid_snapshot().viewport_top, row - 2);
}

#[test]
fn the_oldest_row_clamps_to_the_top_of_the_viewport() {
    let mut s = history_session();
    s.grid_snapshot();
    let (row, epoch) = locate(&s, "row000");

    assert_eq!(s.scroll_to_stable_row(row, epoch), ScrollOutcome::Scrolled);
    assert_eq!(visible_index(&mut s, "row000"), Some(0));
    assert_eq!(s.grid_snapshot().viewport_top, row);
}

#[test]
fn scrolling_with_less_history_than_rows_does_not_panic() {
    let mut s = session(20, 10);
    s.advance_bytes(b"a\r\nb\r\nc");
    s.grid_snapshot();
    let (row, epoch) = locate(&s, "b");

    assert_eq!(s.scroll_to_stable_row(row, epoch), ScrollOutcome::Scrolled);
    assert_eq!(visible_index(&mut s, "a"), Some(0));
}

#[test]
fn a_row_that_left_the_ring_is_stale_and_the_offset_stays() {
    let mut s = TerminalSession::with_config(
        20,
        5,
        Box::new(std::io::sink()),
        NergalTerminalConfig::new().with_scrollback(10),
    );
    s.advance_bytes(lines(100).as_bytes());
    s.grid_snapshot();
    s.scroll_by(3);
    let before = s.scroll_offset();

    assert_eq!(s.scroll_to_stable_row(0, 0), ScrollOutcome::Stale);
    assert_eq!(s.scroll_offset(), before);
}

#[test]
fn out_of_range_stable_rows_are_stale_without_panicking() {
    let mut s = history_session();
    for row in [-1, i64::MIN, i64::MAX] {
        assert_eq!(
            s.scroll_to_stable_row(row, 0),
            ScrollOutcome::Stale,
            "{row}"
        );
    }
    assert_eq!(s.grid_snapshot().rows.len(), 5);
}

#[test]
fn the_alt_screen_cannot_scroll_to_a_row() {
    let mut s = history_session();
    s.grid_snapshot();
    s.scroll_by(4);
    let before = s.scroll_offset();
    s.advance_bytes(b"\x1b[?1049h");

    assert_eq!(s.scroll_to_stable_row(10, 0), ScrollOutcome::Unavailable);
    assert_eq!(s.scroll_offset(), before);
}

#[test]
fn a_column_change_stales_older_epochs_and_a_rows_only_resize_does_not() {
    let mut s = TerminalSession::new(80, 5, Box::new(std::io::sink()));
    s.advance_bytes(lines(30).as_bytes());
    s.grid_snapshot();
    let (row, epoch) = locate(&s, "line10");

    s.resize_with_pixels(60, 5, None, None);
    assert_eq!(s.scroll_to_stable_row(row, epoch), ScrollOutcome::Stale);

    let (row, epoch) = locate(&s, "line10");
    s.resize_with_pixels(60, 6, None, None);
    assert_eq!(s.scroll_to_stable_row(row, epoch), ScrollOutcome::Scrolled);
}

#[test]
fn scrolling_up_by_three_lowers_the_viewport_top_by_three() {
    let mut s = history_session();
    let bottom = s.grid_snapshot().viewport_top;
    s.scroll_by(3);
    assert_eq!(s.grid_snapshot().viewport_top, bottom - 3);
}

#[test]
fn a_full_ring_raises_the_viewport_top_by_one_per_new_line() {
    let mut s = TerminalSession::with_config(
        20,
        5,
        Box::new(std::io::sink()),
        NergalTerminalConfig::new().with_scrollback(10),
    );
    s.advance_bytes(lines(50).trim_end().as_bytes());
    let before = s.grid_snapshot().viewport_top;
    s.advance_bytes(b"\r\nmore");
    assert_eq!(s.grid_snapshot().viewport_top, before + 1);
}

#[test]
fn the_reflow_epoch_counts_column_changes_only() {
    let mut s = session(80, 5);
    assert_eq!(s.grid_snapshot().reflow_epoch, 0);

    s.resize_with_pixels(80, 8, None, None);
    assert_eq!(s.grid_snapshot().reflow_epoch, 0);

    s.resize_with_pixels(60, 8, None, None);
    s.resize_with_pixels(80, 8, None, None);
    assert_eq!(s.grid_snapshot().reflow_epoch, 2);
}
