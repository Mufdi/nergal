use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::tool_definitions;

const READ_ONLY_LOCAL: [&str; 12] = [
    "whoami",
    "list_sessions",
    "search_sessions",
    "list_threads",
    "get_worktree_request_status",
    "list_tracker_tasks",
    "get_tracker_task",
    "get_git_status",
    "ctl_help",
    "browser_snapshot",
    "browser_screenshot",
    "browser_console",
];
const READ_ONLY_OPEN_WORLD: [&str; 2] = ["get_session", "get_pr_status"];
const STATE_CHANGING: [&str; 21] = [
    "send_to_session",
    "read_messages",
    "create_worktree_session",
    "request_session_resume",
    "cancel_worktree_request",
    "ctl",
    "browser_navigate",
    "browser_history",
    "browser_click",
    "browser_hover",
    "browser_type",
    "browser_fill",
    "browser_select",
    "browser_press_key",
    "browser_scroll",
    "browser_wait",
    "browser_tabs",
    "browser_upload",
    "browser_dialog",
    "browser_drag",
    "browser_evaluate",
];

fn expected_annotations() -> BTreeMap<&'static str, Value> {
    let mut table = BTreeMap::new();
    for name in READ_ONLY_LOCAL {
        table.insert(
            name,
            json!({ "readOnlyHint": true, "openWorldHint": false }),
        );
    }
    for name in READ_ONLY_OPEN_WORLD {
        table.insert(name, json!({ "readOnlyHint": true, "openWorldHint": true }));
    }
    for name in STATE_CHANGING {
        table.insert(
            name,
            json!({ "readOnlyHint": false, "destructiveHint": false, "openWorldHint": false }),
        );
    }
    table
}

fn tool_name(tool: &Value) -> &str {
    tool["name"].as_str().unwrap_or("<unnamed>")
}

/// Mirrors Codex 0.171's `auto` rule: a missing hint counts as the worst case.
fn codex_auto_needs_approval(annotations: &Value) -> bool {
    if annotations["readOnlyHint"].as_bool() == Some(true) {
        return false;
    }
    annotations["destructiveHint"].as_bool().unwrap_or(true)
        || annotations["openWorldHint"].as_bool().unwrap_or(true)
}

#[test]
fn tools_list_carries_the_annotations() {
    let expected = expected_annotations();
    let tools = tool_definitions();

    let mut registry_names: Vec<&str> = tools.iter().map(tool_name).collect();
    registry_names.sort_unstable();
    let table_names: Vec<&str> = expected.keys().copied().collect();
    assert_eq!(
        registry_names, table_names,
        "registry tool names must match the spec table rows one to one"
    );

    for tool in &tools {
        let name = tool_name(tool);
        assert_eq!(
            tool["annotations"], expected[name],
            "tool `{name}` has wrong or missing `annotations`"
        );
    }
}

#[test]
fn no_tool_needs_codex_approval_in_auto_mode() {
    for tool in tool_definitions() {
        assert!(
            !codex_auto_needs_approval(&tool["annotations"]),
            "tool `{}` would need Codex approval in auto mode, which would break the Codex \"Accept edits\" preset (--ask-for-approval never)",
            tool_name(&tool)
        );
    }
}

#[test]
fn the_ctl_tool_keeps_its_non_destructive_closed_world_annotations() {
    let tools = tool_definitions();
    let ctl = tools.iter().find(|tool| tool_name(tool) == "ctl").unwrap();

    assert_eq!(ctl["annotations"]["destructiveHint"], false);
    assert_eq!(ctl["annotations"]["openWorldHint"], false);
}

#[test]
fn the_eighteen_browser_tools_are_all_classified() {
    let names: Vec<String> = tool_definitions()
        .iter()
        .map(|tool| tool_name(tool).to_string())
        .filter(|name| name.starts_with("browser_"))
        .collect();

    assert_eq!(names.len(), 18, "{names:?}");
    let read_only = READ_ONLY_LOCAL
        .iter()
        .filter(|n| n.starts_with("browser_"))
        .count();
    let changing = STATE_CHANGING
        .iter()
        .filter(|n| n.starts_with("browser_"))
        .count();
    assert_eq!((read_only, changing), (3, 15));
}

#[test]
fn no_tool_is_left_unclassified() {
    let tables: [&[&str]; 3] = [&READ_ONLY_LOCAL, &READ_ONLY_OPEN_WORLD, &STATE_CHANGING];

    for tool in tool_definitions() {
        let name = tool_name(&tool);
        let rows = tables.iter().filter(|table| table.contains(&name)).count();

        assert_eq!(rows, 1, "tool `{name}` must sit in exactly one row");
        assert!(
            tool["annotations"].is_object(),
            "tool `{name}` lacks annotations"
        );
    }
}

fn assert_runs_without_codex_approval(names: &[&str]) {
    let tools = tool_definitions();
    for name in names {
        let tool = tools
            .iter()
            .find(|tool| tool_name(tool) == *name)
            .unwrap_or_else(|| panic!("tool `{name}` is not registered"));

        assert!(
            !codex_auto_needs_approval(&tool["annotations"]),
            "tool `{name}` would raise `MCP tool call requires approval`"
        );
    }
}

#[test]
fn codex_in_the_auto_preset_calls_ctl() {
    assert_runs_without_codex_approval(&["ctl", "ctl_help"]);
}

#[test]
fn codex_runs_state_changing_tools_without_an_approval_prompt() {
    assert_runs_without_codex_approval(&[
        "send_to_session",
        "read_messages",
        "create_worktree_session",
        "cancel_worktree_request",
        "request_session_resume",
    ]);
}

#[test]
fn codex_runs_browser_tools_without_an_approval_prompt() {
    assert_runs_without_codex_approval(&[
        "browser_navigate",
        "browser_click",
        "browser_type",
        "browser_evaluate",
        "browser_upload",
    ]);
}
