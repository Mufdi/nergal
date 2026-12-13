use super::*;

#[test]
fn the_create_worktree_schema_lists_exactly_the_documented_arguments() {
    let schema = create_worktree_args();
    let mut names: Vec<&str> = schema["properties"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    names.sort_unstable();

    assert_eq!(
        names,
        [
            "agent",
            "allow_skip_in_cycle",
            "branch_name",
            "launch_options",
            "permission_preset",
            "placement",
            "prompt",
            "session_id",
            "startup_command",
            "workspace_id",
        ]
    );
}

#[test]
fn a_flat_escalation_spelling_counts_like_its_launch_options_field() {
    assert!(has_escalation_input(
        &json!({"permission_preset": "bypass"})
    ));
    assert!(has_escalation_input(&json!({"startup_command": "make"})));
    assert!(has_escalation_input(&json!({"allow_skip_in_cycle": true})));
    assert!(!has_escalation_input(&json!({"permission_preset": "plan"})));
}
