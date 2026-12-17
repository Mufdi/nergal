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
