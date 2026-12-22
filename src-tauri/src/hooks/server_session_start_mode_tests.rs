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

#[test]
fn an_event_from_a_subagent_does_not_overwrite_the_mode() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    record_permission_mode(
        &state,
        "S1",
        &json!({"hook_event_name": "Stop", "permission_mode": "default"}),
    );

    record_permission_mode(
        &state,
        "S1",
        &json!({
            "hook_event_name": "PreToolUse",
            "permission_mode": "bypassPermissions",
            "agent_id": "sub-1",
            "agent_type": "Explore",
        }),
    );

    assert_eq!(state.permission_mode("S1").as_deref(), Some("default"));
}

#[test]
fn an_event_of_a_nested_process_does_not_overwrite_the_mode() {
    use super::record_permission_mode_of_main_agent;
    let state = AgentRuntimeState::bootstrap().unwrap();
    let main = json!({"hook_event_name": "Stop", "permission_mode": "bypassPermissions"});
    let nested = json!({"hook_event_name": "Stop", "permission_mode": "default"});
    record_permission_mode_of_main_agent(&state, "S1", &main, true);

    record_permission_mode_of_main_agent(&state, "S1", &nested, false);

    assert_eq!(
        state.permission_mode("S1").as_deref(),
        Some("bypassPermissions")
    );
}
