use super::*;

#[test]
fn a_session_with_no_report_has_no_mode() {
    let state = AgentRuntimeState::bootstrap().unwrap();

    assert_eq!(state.permission_mode("S1"), None);
}

#[test]
fn the_last_reported_mode_is_kept_per_session() {
    let state = AgentRuntimeState::bootstrap().unwrap();

    state.set_permission_mode("S1", "default");
    state.set_permission_mode("S1", "bypassPermissions");
    state.set_permission_mode("S2", "plan");

    assert_eq!(
        state.permission_mode("S1").as_deref(),
        Some("bypassPermissions")
    );
    assert_eq!(state.permission_mode("S2").as_deref(), Some("plan"));
}
