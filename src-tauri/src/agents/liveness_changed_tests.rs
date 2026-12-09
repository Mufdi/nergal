use super::*;

// The five `live_ptys` transitions emit `session:liveness` only when the set
// really changed; a recording AppHandle is not available in this harness, so
// the contract is pinned on the bool each state mutation returns.

#[test]
fn mark_live_reports_a_change_only_when_the_session_was_not_live() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    assert!(state.mark_live("s", "pty-1"));
    assert!(!state.mark_live("s", "pty-2"));
}

#[test]
fn mark_dead_reports_a_change_only_when_the_session_was_live() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    assert!(!state.mark_dead("s"));
    state.mark_live("s", "pty-1");
    assert!(state.mark_dead("s"));
    assert!(!state.mark_dead("s"));
}

#[test]
fn mark_dead_if_reports_a_change_only_when_the_pty_still_owns_the_entry() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    state.mark_live("s", "pty-2");
    assert!(!state.mark_dead_if("s", "pty-1"));
    assert!(state.live_session_ids().contains("s"));
    assert!(state.mark_dead_if("s", "pty-2"));
    assert!(!state.mark_dead_if("s", "pty-2"));
}
