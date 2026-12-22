use super::*;

fn state(enabled: bool, free_mode: bool) -> AgentControlConfig {
    AgentControlConfig { enabled, free_mode }
}

#[test]
fn turning_agent_control_off_succeeds_whatever_free_mode_is() {
    for free in [false, true] {
        let next = next_agent_control(state(true, free), Some(false), None).unwrap();
        assert!(!next.enabled);
    }
}

#[test]
fn free_mode_on_while_off_is_still_refused() {
    assert!(next_agent_control(state(false, false), None, Some(true)).is_err());
}

#[test]
fn turning_agent_control_on_from_the_ui_does_not_restore_free_mode() {
    let next = next_agent_control(state(false, true), Some(true), None).unwrap();
    assert_eq!(next, state(true, false));
}

#[test]
fn turning_agent_control_off_from_the_ui_also_stores_free_mode_off() {
    let next = next_agent_control(state(true, true), Some(false), None).unwrap();
    assert_eq!(next, state(false, false));
}

#[test]
fn a_child_webview_cannot_flip_the_switches() {
    let refused = set_agent_control("browser-1", Some(true), Some(true));

    assert_eq!(
        refused.unwrap_err(),
        "only the main window may answer".to_string()
    );
}
