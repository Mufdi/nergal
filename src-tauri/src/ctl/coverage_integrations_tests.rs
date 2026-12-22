use super::*;

const MIN_REASON_CHARS: usize = 10;

fn ledger() -> Vec<(&'static str, Coverage)> {
    TAURI_COMMANDS
        .iter()
        .chain(SHORTCUT_ACTIONS.iter())
        .copied()
        .collect()
}

fn pending_names(rows: &[(&'static str, Coverage)]) -> Vec<&'static str> {
    rows.iter()
        .filter(|(_, coverage)| matches!(coverage, Coverage::Pending(_)))
        .map(|(name, _)| *name)
        .collect()
}

fn thin_reasons(rows: &[(&'static str, Coverage)]) -> Vec<&'static str> {
    rows.iter()
        .filter(|(_, coverage)| {
            matches!(coverage, Coverage::NotAgentFacing(reason) if reason.trim().chars().count() < MIN_REASON_CHARS)
        })
        .map(|(name, _)| *name)
        .collect()
}

fn tauri(name: &str) -> Option<Coverage> {
    TAURI_COMMANDS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, coverage)| *coverage)
}

#[test]
fn ledger_has_no_pending_entries() {
    let pending = pending_names(&ledger());

    assert!(
        pending.is_empty(),
        "{} entries are still pending: {pending:?}. Fix: map each one to its ctl command (Covered), or mark it NotAgentFacing with a reason, in ctl/coverage.rs",
        pending.len()
    );
}

#[test]
fn the_closed_ledger_passes() {
    for (name, coverage) in ledger() {
        assert!(
            matches!(
                coverage,
                Coverage::Covered(_) | Coverage::NotAgentFacing(_) | Coverage::Frozen
            ),
            "`{name}` is {coverage:?}; the closed ledger holds only covered, not_agent_facing and frozen entries"
        );
    }
}

#[test]
fn no_entry_is_pending_the_check_names_the_entry_it_refuses() {
    let rows = [
        ("covered_one", Coverage::Covered("settings.get")),
        ("waiting_one", Coverage::Pending("FRI-999")),
    ];

    assert_eq!(pending_names(&rows), vec!["waiting_one"]);
}

#[test]
fn not_agent_facing_reasons_are_meaningful() {
    let thin = thin_reasons(&ledger());

    assert!(
        thin.is_empty(),
        "reasons under {MIN_REASON_CHARS} characters: {thin:?}. Fix: say why an agent never needs the command"
    );
}

#[test]
fn a_reason_is_required() {
    let rows = [
        ("short_reason", Coverage::NotAgentFacing("n/a")),
        ("blank_reason", Coverage::NotAgentFacing("          ")),
        (
            "good_reason",
            Coverage::NotAgentFacing("startup housekeeping of orphan files"),
        ),
    ];

    assert_eq!(thin_reasons(&rows), vec!["short_reason", "blank_reason"]);
}

#[test]
fn the_linear_rows_resolve_to_their_commands() {
    for (name, command) in [
        ("linear_vault_note_path", "linear.vault-read"),
        ("linear_request_comment_token", "linear.comment"),
        ("linear_request_closure_token", "linear.close-out"),
        ("linear_execute_gated_write", "linear.close-out"),
        ("linear_verify_comment_landed", "linear.verify-comment"),
        ("linear_spawn_worktree_with_issue", "linear.spawn-worktree"),
    ] {
        assert_eq!(tauri(name), Some(Coverage::Covered(command)), "{name}");
    }
}

#[test]
fn the_legacy_and_image_rows_are_not_agent_facing_with_a_reason() {
    for name in [
        "linear_set_key",
        "linear_clear_key",
        "linear_fetch_image",
        "scratchpad_cleanup_tmps",
    ] {
        assert!(
            matches!(tauri(name), Some(Coverage::NotAgentFacing(reason)) if reason.chars().count() >= 16),
            "{name}: {:?}",
            tauri(name)
        );
    }
}

#[test]
fn the_pending_rows_of_this_change_resolve_to_the_commands_of_section_5() {
    for (name, command) in [
        ("cross_session_set_enabled", "settings.set"),
        ("list_pinned_notes", "obsidian.pins"),
        ("list_workspace_default_pins", "obsidian.pins"),
        ("cross_session_mark_seen", "crosssession.mark-seen"),
        (
            "cross_session_mark_conversation_seen",
            "crosssession.mark-seen",
        ),
        ("has_summary_api_key", "summary.get"),
        ("setup_hooks", "hooks.setup"),
        ("kill_port", "browser.kill-port"),
    ] {
        assert_eq!(tauri(name), Some(Coverage::Covered(command)), "{name}");
    }
}
