use super::clears_status;
use crate::terminal::program_status::parse_report;

#[test]
fn a_codex_exit_clear_counts_without_the_foreground_check() {
    assert!(clears_status(&parse_report(b"state=clear")));
}

#[test]
fn a_status_report_still_needs_the_foreground_check() {
    assert!(!clears_status(&parse_report(b"state=done:app=codex")));
    assert!(!clears_status(&parse_report(b"state=idle:app=codex")));
    assert!(!clears_status(&parse_report(
        b"state=blocked:app=codex:kind=question"
    )));
}
