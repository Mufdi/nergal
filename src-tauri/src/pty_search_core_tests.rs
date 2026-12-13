use super::*;
use crate::terminal::TerminalSession;

fn lines_of(bytes: &str, cols: u16) -> crate::terminal::session::LogicalLines {
    let mut session = TerminalSession::new(cols, 24, Box::new(std::io::sink()));
    session.advance_bytes(bytes.as_bytes());
    session.collect_logical_lines()
}

fn numbered(n: usize) -> String {
    (1..=n).map(|i| format!("line {i}\r\n")).collect()
}

#[test]
fn a_hit_returns_the_whole_logical_line() {
    let lines = lines_of("error[E0382]: borrow of moved value\r\nok\r\n", 80);

    let out = search_output_from_lines(&lines, "E0382", false, 20).unwrap();

    assert_eq!(out.matches.len(), 1);
    assert!(out.matches[0].text.contains("E0382"));
    assert!(out.matches[0].text.contains("borrow of moved value"));
    assert!(!out.truncated);
}

#[test]
fn several_hits_in_one_row_count_once() {
    let lines = lines_of("error error error\r\nother\r\n", 80);

    let out = search_output_from_lines(&lines, "error", false, 20).unwrap();

    assert_eq!(out.matches.len(), 1);
    assert_eq!(out.matches[0].text.trim_end(), "error error error");
}

#[test]
fn each_matching_row_is_a_separate_entry_in_row_order() {
    let lines = lines_of(&numbered(5), 80);

    let out = search_output_from_lines(&lines, "line", false, 20).unwrap();

    assert_eq!(out.matches.len(), 5);
    let rows: Vec<i64> = out.matches.iter().map(|m| m.row).collect();
    let mut sorted = rows.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(rows, sorted);
}

#[test]
fn the_limit_applies_after_the_row_grouping_and_flags_truncation() {
    let lines = lines_of(&numbered(500), 80);

    let out = search_output_from_lines(&lines, "line", false, 100).unwrap();

    assert_eq!(out.matches.len(), 100);
    assert!(out.truncated);
}

#[test]
fn a_long_line_is_cut_to_200_characters() {
    let lines = lines_of(&format!("needle {}\r\n", "x".repeat(400)), 500);

    let out = search_output_from_lines(&lines, "needle", false, 20).unwrap();

    assert_eq!(out.matches.len(), 1);
    assert!(out.matches[0].text.chars().count() <= 200);
    assert!(out.matches[0].text.starts_with("needle"));
}

#[test]
fn case_sensitivity_follows_the_flag() {
    let lines = lines_of("Error here\r\n", 80);

    assert_eq!(
        search_output_from_lines(&lines, "error", false, 20)
            .unwrap()
            .matches
            .len(),
        1
    );
    assert!(
        search_output_from_lines(&lines, "error", true, 20)
            .unwrap()
            .matches
            .is_empty()
    );
}

#[test]
fn a_blank_query_is_refused() {
    let lines = lines_of("anything\r\n", 80);

    for query in ["", "   "] {
        assert_eq!(
            search_output_from_lines(&lines, query, false, 20).unwrap_err(),
            SearchError::BlankQuery,
            "{query:?}"
        );
    }
}

#[test]
fn a_query_over_256_characters_is_refused_not_answered_with_nothing() {
    let lines = lines_of("anything\r\n", 80);

    let result = search_output_from_lines(&lines, &"q".repeat(300), false, 20);

    assert_eq!(result.unwrap_err(), SearchError::QueryTooLong);
}

#[tokio::test]
async fn a_session_without_a_terminal_is_not_live() {
    let pty = PtyManager::new();

    let result = terminal_search_core(&pty, "no-such-session", "x", false, 20).await;

    assert_eq!(result.unwrap_err(), SearchError::NotLive);
}
