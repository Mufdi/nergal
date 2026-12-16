use super::*;

fn tauri(name: &str) -> Option<Coverage> {
    TAURI_COMMANDS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, c)| *c)
}

fn pending_issue(c: &Coverage) -> Option<&'static str> {
    match c {
        Coverage::Pending(issue) => Some(issue),
        _ => None,
    }
}

#[test]
fn no_ledger_entry_is_pending_for_this_sub_issue() {
    for (name, c) in TAURI_COMMANDS.iter().chain(SHORTCUT_ACTIONS.iter()) {
        assert_ne!(
            pending_issue(c),
            Some("FRI-688"),
            "`{name}` is still pending for FRI-688. Fix: map it to its ctl command, mark it not_agent_facing with a reason, or re-tag it to FRI-689 or FRI-690 in ctl/coverage.rs"
        );
    }
}

#[test]
fn session_and_workspace_commands_map_to_their_ctl_commands() {
    let expected = [
        ("create_workspace", "workspace.create"),
        ("delete_session", "session.delete"),
        ("rename_session", "session.rename"),
        ("deliver_prompt_to_session", "session.send"),
        ("terminal_search", "session.search-output"),
        ("create_session", "session.create"),
        ("approve_worktree_request", "worktree.approve"),
        ("deny_worktree_request", "worktree.deny"),
        ("list_worktree_requests", "worktree.list"),
        ("init_git_repo", "workspace.init-git"),
    ];
    for (tauri_name, command) in expected {
        assert_eq!(
            tauri(tauri_name),
            Some(Coverage::Covered(command)),
            "{tauri_name}"
        );
    }
}

#[test]
fn the_workspace_directory_setters_and_getters_are_covered() {
    assert!(matches!(
        tauri("set_workspace_openspec_dir"),
        Some(Coverage::Covered(_))
    ));
    assert!(matches!(
        tauri("set_workspace_plans_dir"),
        Some(Coverage::Covered(_))
    ));
    for getter in [
        "get_workspace_openspec_dir",
        "get_workspace_plans_dir",
        "search",
    ] {
        assert!(
            matches!(tauri(getter), Some(Coverage::Covered(_))),
            "{getter}"
        );
    }
}

#[test]
fn the_cross_session_commands_are_resolved() {
    let rows: Vec<_> = TAURI_COMMANDS
        .iter()
        .filter(|(n, _)| n.starts_with("cross_session_"))
        .collect();

    assert!(rows.len() >= 9, "{}", rows.len());
    for (name, c) in rows {
        assert_eq!(pending_issue(c), None, "{name} is still pending");
        if *name != "cross_session_set_enabled" {
            assert!(
                matches!(c, Coverage::Covered(command) if command.starts_with("crosssession.")),
                "{name}: {c:?}"
            );
        }
    }
    assert_eq!(
        tauri("cross_session_set_enabled"),
        Some(Coverage::Covered("settings.set"))
    );
}

#[test]
fn every_pending_entry_names_another_sub_issue() {
    for (name, c) in TAURI_COMMANDS.iter().chain(SHORTCUT_ACTIONS.iter()) {
        if let Some(issue) = pending_issue(c) {
            assert!(
                matches!(issue, "FRI-689" | "FRI-690"),
                "`{name}` is pending for `{issue}`. Fix: tag it with the sub-issue of its domain (FRI-689 or FRI-690) in ctl/coverage.rs"
            );
        }
    }
}

#[test]
fn shortcut_actions_are_covered_by_ui_action_or_named_or_excluded_or_frozen() {
    for (id, c) in SHORTCUT_ACTIONS {
        if *id == "open-clickup" {
            assert_eq!(*c, Coverage::Frozen, "{id}");
        }
        assert_ne!(pending_issue(c), Some("FRI-688"), "{id}");
    }
    assert!(
        SHORTCUT_ACTIONS
            .iter()
            .any(|(_, c)| matches!(c, Coverage::Covered("ui.action"))),
        "no shortcut is covered by ui.action"
    );
}
