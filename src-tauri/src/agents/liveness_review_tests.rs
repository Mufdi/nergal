use super::*;

#[test]
fn forget_session_reports_true_only_for_a_live_session() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    state.mark_live("s", "pty-1");
    assert!(state.forget_session("s"));
    assert!(!state.live_session_ids().contains("s"));
    assert!(!state.forget_session("s"));
    assert!(!state.forget_session("never-live"));
}

#[test]
fn mark_dead_if_notes_is_none_when_the_pty_did_not_own_the_entry() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    state.mark_live("s", "pty-2");
    assert_eq!(state.mark_dead_if_notes("s", "pty-1"), None);
    assert!(state.live_session_ids().contains("s"));
    assert_eq!(state.mark_dead_if_notes("missing", "pty-1"), None);
}

#[test]
fn mark_dead_if_notes_is_some_when_the_pty_owned_the_entry() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    state.mark_live("s", "pty-1");
    let notes = state.mark_dead_if_notes("s", "pty-1");
    assert!(notes.is_some());
    assert!(!state.live_session_ids().contains("s"));
}
