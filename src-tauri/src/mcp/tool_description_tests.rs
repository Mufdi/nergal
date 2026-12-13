use super::*;

fn description(name: &str) -> String {
    tool_definitions()
        .into_iter()
        .find(|tool| tool["name"] == name)
        .and_then(|tool| tool["description"].as_str().map(str::to_string))
        .unwrap_or_default()
}

#[test]
fn the_request_tools_say_that_agent_control_can_skip_the_gate() {
    assert!(description("create_worktree_session").contains("auto_approve"));
    assert!(description("request_session_resume").contains("auto_approve"));
    assert!(!description("create_worktree_session").contains("mandatory human gate"));
}

#[test]
fn cancel_says_it_does_not_apply_to_auto_approved_requests() {
    assert!(description("cancel_worktree_request").contains("auto-approved"));
}
