use super::record_permission_mode;
use crate::agents::state::AgentRuntimeState;
use serde_json::json;

fn mode_after(raw: serde_json::Value) -> Option<String> {
    let state = AgentRuntimeState::bootstrap().unwrap();
    record_permission_mode(&state, "S1", &raw);
    state.permission_mode("S1")
}

#[test]
fn the_three_hook_events_that_carry_the_mode_store_it() {
    for event in ["UserPromptSubmit", "Stop", "PreToolUse"] {
        let raw = json!({"hook_event_name": event, "permission_mode": "bypassPermissions"});

        assert_eq!(
            mode_after(raw).as_deref(),
            Some("bypassPermissions"),
            "{event}"
        );
    }
}

#[test]
fn an_event_that_is_not_one_of_the_three_does_not_store_it() {
    for event in ["SessionStart", "Notification", "SessionEnd", "PostToolUse"] {
        let raw = json!({"hook_event_name": event, "permission_mode": "bypassPermissions"});

        assert_eq!(mode_after(raw), None, "{event}");
    }
}

#[test]
fn a_codex_event_without_the_field_leaves_the_mode_empty() {
    let raw = json!({"hook_event_name": "Stop", "nergal_agent": "codex"});

    assert_eq!(mode_after(raw), None);
}

#[test]
fn an_event_without_the_field_keeps_the_last_known_mode() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    record_permission_mode(
        &state,
        "S1",
        &json!({"hook_event_name": "Stop", "permission_mode": "auto"}),
    );

    record_permission_mode(&state, "S1", &json!({"hook_event_name": "Stop"}));

    assert_eq!(state.permission_mode("S1").as_deref(), Some("auto"));
}

#[test]
fn a_mode_that_is_not_a_string_is_ignored() {
    let raw = json!({"hook_event_name": "Stop", "permission_mode": {"x": 1}});

    assert_eq!(mode_after(raw), None);
}

#[test]
fn the_stored_mode_feeds_the_escalation_decision() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    record_permission_mode(
        &state,
        "S1",
        &json!({"hook_event_name": "UserPromptSubmit", "permission_mode": "bypassPermissions"}),
    );

    let live = state.permission_mode("S1");

    assert!(crate::mcp::worktree_sessions::session_escalates(
        "claude-code",
        None,
        live.as_deref()
    ));
}
