use super::record_permission_mode;
use crate::agents::state::AgentRuntimeState;
use serde_json::json;

#[test]
fn a_session_start_with_a_mode_stores_it() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    let raw = json!({"hook_event_name": "SessionStart", "permission_mode": "bypassPermissions"});

    record_permission_mode(&state, "S1", &raw);

    assert_eq!(
        state.permission_mode("S1").as_deref(),
        Some("bypassPermissions")
    );
}
