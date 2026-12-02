use super::*;

#[test]
fn transport_declares_exactly_the_installed_events() {
    match CodexAdapter::new().transport() {
        Transport::FileHooks {
            settings_path,
            hook_event_names,
        } => {
            assert!(settings_path.ends_with("hooks.json"));
            assert_eq!(
                hook_event_names,
                vec![
                    "SessionStart",
                    "SessionEnd",
                    "PreToolUse",
                    "PostToolUse",
                    "UserPromptSubmit",
                    "Stop"
                ]
            );
        }
        other => panic!("expected FileHooks, got {other:?}"),
    }
}
