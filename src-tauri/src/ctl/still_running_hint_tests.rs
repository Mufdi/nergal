use super::still_running_hint;

#[test]
fn a_creating_command_points_to_session_list() {
    for command in [
        "session.create",
        "session.create-worktree",
        "session.resume",
        "worktree.approve",
    ] {
        assert!(
            still_running_hint(command).contains("session.list"),
            "{command}"
        );
    }
}

#[test]
fn any_other_command_points_to_the_activity_log() {
    for command in ["session.send", "ui.action", "settings.set"] {
        let hint = still_running_hint(command);
        assert!(hint.contains("activity.list"), "{command}: {hint}");
        assert!(!hint.contains("session.list"), "{command}: {hint}");
    }
}
