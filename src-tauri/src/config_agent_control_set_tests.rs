use super::*;

fn state(enabled: bool, free_mode: bool) -> AgentControlConfig {
    AgentControlConfig { enabled, free_mode }
}

#[test]
fn turning_agent_control_off_also_stores_free_mode_off() {
    assert_eq!(
        state(true, true).after_set(Some(false), None),
        state(false, false)
    );
}

#[test]
fn turning_agent_control_back_on_never_revives_free_mode() {
    assert_eq!(
        state(false, true).after_set(Some(true), None),
        state(true, false)
    );
}

#[test]
fn turning_both_on_in_one_call_keeps_the_confirmed_free_mode() {
    assert_eq!(
        state(false, true).after_set(Some(true), Some(true)),
        state(true, true)
    );
}

#[test]
fn a_call_that_leaves_enabled_alone_keeps_free_mode() {
    assert_eq!(state(true, true).after_set(None, None), state(true, true));
    assert_eq!(
        state(true, true).after_set(Some(true), None),
        state(true, true)
    );
}
