use super::*;
use crate::ctl::commands::git_files_support::GIT_FILES_NAMES;

fn covered_by(command: &str) -> Vec<&'static str> {
    TAURI_COMMANDS
        .iter()
        .chain(SHORTCUT_ACTIONS.iter())
        .filter(|(_, coverage)| matches!(coverage, Coverage::Covered(name) if *name == command))
        .map(|(name, _)| *name)
        .collect()
}

fn coverage_of(name: &str) -> &'static Coverage {
    &TAURI_COMMANDS
        .iter()
        .find(|(n, _)| *n == name)
        .unwrap_or_else(|| panic!("{name} has a ledger row"))
        .1
}

#[test]
fn no_entry_keeps_fri_689() {
    let stale: Vec<&str> = TAURI_COMMANDS
        .iter()
        .chain(SHORTCUT_ACTIONS.iter())
        .filter(|(_, coverage)| matches!(coverage, Coverage::Pending("FRI-689")))
        .map(|(name, _)| *name)
        .collect();

    assert!(stale.is_empty(), "still pending for FRI-689: {stale:?}");
}

#[test]
fn every_command_of_this_change_backs_a_ledger_row() {
    let unbacked: Vec<&str> = GIT_FILES_NAMES
        .iter()
        .copied()
        .filter(|command| covered_by(command).is_empty())
        .collect();

    assert!(unbacked.is_empty(), "no Covered row names: {unbacked:?}");
}

#[test]
fn covered_names_exist() {
    for (name, coverage) in TAURI_COMMANDS.iter().chain(SHORTCUT_ACTIONS.iter()) {
        if let Coverage::Covered(command) = coverage {
            assert!(
                crate::ctl::registry::find(command).is_some(),
                "{name} is Covered by `{command}`, which is not a registered command"
            );
        }
    }
}

#[test]
fn plan_commands_are_covered_by_their_ctl_names() {
    for (tauri, ctl) in [
        ("submit_plan_decision", "plan.approve"),
        ("get_plan", "plan.get"),
        ("save_plan", "plan.save"),
        ("diff_plan", "plan.diff"),
        ("search", "search.global"),
        ("get_workspace_openspec_dir", "openspec.dirs"),
        ("get_workspace_plans_dir", "openspec.dirs"),
    ] {
        assert_eq!(coverage_of(tauri), &Coverage::Covered(ctl), "{tauri}");
    }
}

#[test]
fn legacy_plan_commands_stay_classified() {
    for name in ["approve_plan", "reject_plan"] {
        assert!(
            matches!(coverage_of(name), Coverage::NotAgentFacing(_)),
            "{name}"
        );
    }
}

#[test]
fn the_commands_left_to_fri_688_are_not_taken_over() {
    for (name, ctl) in [
        ("init_git_repo", "workspace.init-git"),
        ("set_workspace_openspec_dir", "workspace.set-openspec-dir"),
        ("set_workspace_plans_dir", "workspace.set-plans-dir"),
    ] {
        assert_eq!(coverage_of(name), &Coverage::Covered(ctl), "{name}");
    }
}
