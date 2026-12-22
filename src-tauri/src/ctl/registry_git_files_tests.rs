use super::*;
use serde_json::json;
use std::collections::HashSet;
use std::time::Duration;

use crate::ctl::commands::git_files_support::GIT_FILES_NAMES;

const ALWAYS: [&str; 20] = [
    "git.push",
    "ship.run",
    "pr.create",
    "pr.merge",
    "pr.auto-merge",
    "git.merge",
    "git.complete-merge",
    "git.stash.drop",
    "branch.delete",
    "session.cleanup-merged",
    "file.write",
    "openspec.write",
    "conflict.resolve",
    "plan.save",
    "plan.approve",
    "task.clear-completed",
    "task.delete",
    "task.delete-all",
    "annotation.clear",
    "spec-annotation.clear",
];

const READ_ONLY: [&str; 37] = [
    "git.status",
    "git.info",
    "git.changed-files",
    "git.diff",
    "git.commits",
    "git.commit-files",
    "git.commit-diff",
    "git.branches",
    "git.pending-merge",
    "git.stash.list",
    "git.stash.show",
    "branch.list",
    "branch.commits",
    "ship.preview",
    "pr.status",
    "pr.list",
    "pr.diff",
    "pr.checks",
    "conflict.list",
    "conflict.versions",
    "conflict.prompt",
    "plan.get",
    "plan.list",
    "plan.diff",
    "annotation.list",
    "spec-annotation.list",
    "spec-annotation.counts",
    "task.list",
    "openspec.list",
    "openspec.read",
    "openspec.dirs",
    "file.list",
    "file.search",
    "file.read",
    "file.editors",
    "search.global",
    "session.transcript",
];

fn spec(name: &str) -> &'static CommandSpec {
    find(name).unwrap_or_else(|| panic!("{name} is registered"))
}

#[test]
fn every_command_of_this_change_is_registered_unique_and_public() {
    let pattern = regex::Regex::new(r"^[a-z][a-z0-9-]*(\.[a-z][a-z0-9-]*)*$").unwrap();
    let listed: Vec<String> = help_json(Some(AgentControlConfig::default()), true)["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["name"].as_str().unwrap().to_string())
        .collect();

    let unique: HashSet<_> = GIT_FILES_NAMES.iter().collect();
    assert_eq!(unique.len(), 74);
    for name in GIT_FILES_NAMES {
        assert!(pattern.is_match(name), "{name}");
        assert_eq!(
            registry().iter().filter(|spec| spec.name == name).count(),
            1,
            "{name} must be registered exactly once"
        );
        assert!(spec(name).public, "{name}");
        assert!(listed.iter().any(|n| n == name), "{name} missing from help");
    }
}

#[test]
fn the_always_set_is_exactly_the_decided_list() {
    let always: HashSet<&str> = GIT_FILES_NAMES
        .iter()
        .copied()
        .filter(|name| matches!(spec(name).destructive, DestructiveRule::Always))
        .collect();

    let expected: HashSet<&str> = ALWAYS.iter().copied().collect();
    assert_eq!(always, expected);
}

#[test]
fn plan_reject_and_git_commit_are_never_destructive() {
    for name in ["plan.reject", "git.commit"] {
        assert!(
            matches!(spec(name).destructive, DestructiveRule::Never),
            "{name}"
        );
    }
}

#[test]
fn read_only_commands_are_never_destructive_and_flagged_read_only() {
    for name in READ_ONLY {
        let row = spec(name);
        assert!(row.read_only, "{name}");
        assert!(matches!(row.destructive, DestructiveRule::Never), "{name}");
    }
    for name in GIT_FILES_NAMES.iter().filter(|n| !READ_ONLY.contains(n)) {
        assert!(!spec(name).read_only, "{name} is an effect command");
    }
}

#[test]
fn plan_load_is_not_read_only() {
    assert!(!spec("plan.load").read_only);
}

#[test]
fn cleanup_requires_an_explicit_session_id() {
    let schema = (spec("session.cleanup-merged").args_schema)();

    assert_eq!(schema["required"], json!(["session_id"]));
}

#[test]
fn session_removed_is_internal_and_unknown_through_execute() {
    let row = spec("session.removed");
    assert!(!row.public);
    assert_eq!(row.executor, Executor::Frontend);
    let listed = help_json(None, false)["commands"].to_string();
    assert!(!listed.contains("session.removed"));
}

#[test]
fn every_effect_command_has_an_execution_allowance() {
    for name in GIT_FILES_NAMES.iter().filter(|n| !READ_ONLY.contains(n)) {
        assert!(
            execution_allowance(name) >= Duration::from_secs(20),
            "{name} has the default allowance of {:?}",
            execution_allowance(name)
        );
    }
}
