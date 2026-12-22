use super::*;
use crate::models::PermissionPreset;

fn options(preset: PermissionPreset) -> LaunchOptions {
    LaunchOptions {
        permission_preset: preset,
        ..Default::default()
    }
}

#[test]
fn the_presets_that_run_without_approval_depend_on_the_agent() {
    let rows = [
        ("claude-code", PermissionPreset::Default, false),
        ("claude-code", PermissionPreset::Plan, false),
        ("claude-code", PermissionPreset::AcceptEdits, false),
        ("claude-code", PermissionPreset::Auto, true),
        ("claude-code", PermissionPreset::Bypass, true),
        ("codex", PermissionPreset::Default, false),
        ("codex", PermissionPreset::Plan, false),
        ("codex", PermissionPreset::AcceptEdits, true),
        ("codex", PermissionPreset::Auto, false),
        ("codex", PermissionPreset::Bypass, true),
    ];
    for (agent, preset, expected) in rows {
        assert_eq!(
            session_escalates(agent, Some(&options(preset)), None),
            expected,
            "{agent} with {preset:?}"
        );
    }
}

#[test]
fn skip_in_cycle_and_a_startup_command_escalate_for_every_agent() {
    for agent in ["claude-code", "codex"] {
        let skip = LaunchOptions {
            allow_skip_in_cycle: true,
            ..Default::default()
        };
        let startup = LaunchOptions {
            startup_command: Some("make dev".into()),
            ..Default::default()
        };
        let blank = LaunchOptions {
            startup_command: Some("   ".into()),
            ..Default::default()
        };

        assert!(session_escalates(agent, Some(&skip), None), "{agent} skip");
        assert!(
            session_escalates(agent, Some(&startup), None),
            "{agent} startup"
        );
        assert!(
            !session_escalates(agent, Some(&blank), None),
            "{agent} blank"
        );
    }
}

#[test]
fn a_live_mode_that_skips_approval_escalates_whatever_the_stored_options_say() {
    for mode in ["bypassPermissions", "auto"] {
        assert!(session_escalates("claude-code", None, Some(mode)), "{mode}");
        assert!(
            session_escalates(
                "claude-code",
                Some(&options(PermissionPreset::Default)),
                Some(mode)
            ),
            "{mode} over default"
        );
    }
}

#[test]
fn the_ordinary_live_modes_do_not_escalate() {
    for mode in ["default", "plan", "acceptEdits"] {
        assert!(
            !session_escalates(
                "claude-code",
                Some(&options(PermissionPreset::Default)),
                Some(mode)
            ),
            "{mode}"
        );
    }
    assert!(!session_escalates("claude-code", None, None));
}

#[test]
fn it_builds_on_launch_escalates_without_changing_it() {
    let stored = options(PermissionPreset::Bypass);

    assert!(launch_escalates(&stored));
    assert!(!launch_escalates(&LaunchOptions::default()));
    assert!(session_escalates("opencode", Some(&stored), None));
}
