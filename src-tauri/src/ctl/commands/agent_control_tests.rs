use super::*;
use crate::config::AgentControlConfig;
use crate::ctl::fake_host::TestEnv;
use serde_json::json;

fn caller() -> CallerInfo {
    CallerInfo {
        session: Some("S1".into()),
        label: "api-fix".into(),
        peer_pid: None,
    }
}

fn state(enabled: bool, free_mode: bool) -> AgentControlConfig {
    AgentControlConfig { enabled, free_mode }
}

#[test]
fn status_reports_both_switches_while_off() {
    let env = TestEnv::new(state(false, true));

    let v = status(&env.ctx);

    assert_eq!(v["enabled"], false);
    assert_eq!(v["free_mode"], true);
}

#[test]
fn turning_on_writes_and_emits_the_caller_label() {
    let env = TestEnv::new(state(false, false));
    let authorized = AuthorizedOn {
        enabled: true,
        free_mode: false,
    };

    set(&env.ctx, &caller(), &json!({"enabled": true}), authorized).unwrap();

    assert_eq!(env.control(), state(true, false));
    let events = env.host.emitted("ctl:switch-changed");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["caller_label"], "api-fix");
}

#[test]
fn turning_off_writes_without_any_authorization() {
    let env = TestEnv::new(state(true, true));

    set(
        &env.ctx,
        &caller(),
        &json!({"enabled": false}),
        AuthorizedOn::default(),
    )
    .unwrap();

    assert!(!env.control().enabled);
}

#[test]
fn setting_a_switch_to_its_current_value_writes_and_emits_nothing() {
    let env = TestEnv::new(state(true, false));

    set(
        &env.ctx,
        &caller(),
        &json!({"enabled": true}),
        AuthorizedOn::default(),
    )
    .unwrap();

    assert!(env.host.emitted("ctl:switch-changed").is_empty());
    assert!(env.notified.lock().unwrap().is_empty());
}

#[test]
fn a_turn_on_the_user_never_confirmed_is_refused_at_write_time() {
    let env = TestEnv::new(state(false, false));

    let err = set(
        &env.ctx,
        &caller(),
        &json!({"enabled": true}),
        AuthorizedOn::default(),
    )
    .unwrap_err();

    assert_eq!(err.reason, "invalid_state");
    assert!(!env.control().enabled);
}
