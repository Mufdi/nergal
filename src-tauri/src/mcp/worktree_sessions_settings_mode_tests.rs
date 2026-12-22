use super::*;
use crate::agents::claude_code::default_mode::ConfiguredMode;
use crate::models::PermissionPreset;

fn options(preset: PermissionPreset) -> LaunchOptions {
    LaunchOptions {
        permission_preset: preset,
        ..Default::default()
    }
}

fn settings(mode: &str) -> impl FnOnce() -> ConfiguredMode {
    let mode = mode.to_string();
    move || ConfiguredMode::Set(mode)
}

fn never_read() -> ConfiguredMode {
    panic!("the settings must not be read once the mode is known");
}

#[test]
fn a_default_preset_session_escalates_when_its_settings_start_it_without_prompts() {
    let default = options(PermissionPreset::Default);
    for mode in ["auto", "bypassPermissions"] {
        assert!(
            session_escalates_at("claude-code", Some(&default), None, settings(mode)),
            "{mode}"
        );
        assert!(
            session_escalates_at("claude-code", None, None, settings(mode)),
            "{mode} without stored options"
        );
    }
}

#[test]
fn ordinary_settings_modes_do_not_escalate() {
    let default = options(PermissionPreset::Default);
    for mode in ["default", "plan", "acceptEdits"] {
        assert!(
            !session_escalates_at("claude-code", Some(&default), None, settings(mode)),
            "{mode}"
        );
    }
    assert!(!session_escalates_at(
        "claude-code",
        Some(&default),
        None,
        || ConfiguredMode::Unset
    ));
}

#[test]
fn settings_that_cannot_be_read_count_as_escalating_until_a_hook_reports() {
    assert!(session_escalates_at(
        "claude-code",
        Some(&options(PermissionPreset::Default)),
        None,
        || ConfiguredMode::Unreadable
    ));
}

#[test]
fn a_reported_mode_wins_over_the_settings() {
    let default = options(PermissionPreset::Default);

    assert!(!session_escalates_at(
        "claude-code",
        Some(&default),
        Some("default"),
        never_read
    ));
    assert!(session_escalates_at(
        "claude-code",
        Some(&default),
        Some("auto"),
        never_read
    ));
}

#[test]
fn an_explicit_preset_overrides_the_settings_mode() {
    for preset in [PermissionPreset::Plan, PermissionPreset::AcceptEdits] {
        assert!(
            !session_escalates_at("claude-code", Some(&options(preset)), None, never_read),
            "{preset:?}"
        );
    }
}

#[test]
fn other_agents_never_read_the_claude_settings() {
    assert!(!session_escalates_at(
        "codex",
        Some(&options(PermissionPreset::Default)),
        None,
        never_read
    ));
}

fn write_settings(dir: &std::path::Path, file: &str, mode: &str) {
    let claude = dir.join(".claude");
    std::fs::create_dir_all(&claude).unwrap();
    std::fs::write(
        claude.join(file),
        format!(r#"{{"permissions":{{"defaultMode":"{mode}"}}}}"#),
    )
    .unwrap();
}

#[test]
fn new_worktree_session_ignores_the_local_layer_that_git_does_not_copy() {
    let repo = tempfile::tempdir().unwrap();
    write_settings(repo.path(), "settings.json", "auto");
    write_settings(repo.path(), "settings.local.json", "default");

    assert!(settings_mode_new_worktree(repo.path()).skips_approval());
}

#[test]
fn local_layer_of_the_repository_still_counts_for_a_new_worktree() {
    let repo = tempfile::tempdir().unwrap();
    write_settings(repo.path(), "settings.local.json", "bypassPermissions");

    assert!(settings_mode_new_worktree(repo.path()).skips_approval());
}

fn resume_request(repo: &std::path::Path, settings_cwd: Option<PathBuf>) -> PendingWorktreeRequest {
    PendingWorktreeRequest {
        id: "r".into(),
        kind: RequestKind::Resume {
            target_session_id: "S7".into(),
        },
        requesting_session: "R".into(),
        workspace_id: "W1".into(),
        repo_path: repo.to_path_buf(),
        branch_name: None,
        prompt: "p".into(),
        agent: Some("claude-code".into()),
        permission_preset: None,
        startup_command: None,
        allow_skip_in_cycle: false,
        launch_options: None,
        created_at: 0,
        timeout_secs: 60,
        settings_cwd,
    }
}

#[test]
fn refreshing_a_resume_request_remembers_the_target_worktree() {
    let repo = tempfile::tempdir().unwrap();
    let worktree = repo.path().join("T");
    let mut req = resume_request(repo.path(), None);

    refresh_resume_escalation(&mut req, None, Some(&worktree));

    assert_eq!(req.settings_cwd, Some(worktree));
}

#[test]
fn resume_request_reads_the_target_worktree() {
    let repo = tempfile::tempdir().unwrap();
    let worktree = tempfile::tempdir().unwrap();
    write_settings(worktree.path(), "settings.local.json", "auto");
    let req = resume_request(repo.path(), Some(worktree.path().to_path_buf()));

    assert!(request_escalates(&req, &crate::config::Config::default()));
}
