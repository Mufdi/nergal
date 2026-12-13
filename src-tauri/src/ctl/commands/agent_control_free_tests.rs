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
fn turning_on_with_a_stored_free_mode_does_not_revive_it() {
    let env = TestEnv::new(state(false, true));
    let authorized = AuthorizedOn {
        enabled: true,
        free_mode: false,
    };

    let result = set(&env.ctx, &caller(), &json!({"enabled": true}), authorized).unwrap();

    assert_eq!(result["free_mode"], false);
    assert_eq!(env.control(), state(true, false));
}

#[test]
fn the_switch_event_carries_the_state_before_the_change() {
    let env = TestEnv::new(state(true, false));

    set(
        &env.ctx,
        &caller(),
        &json!({"free_mode": true}),
        AuthorizedOn {
            enabled: false,
            free_mode: true,
        },
    )
    .unwrap();

    let events = env.host.emitted("ctl:switch-changed");
    assert_eq!(events[0]["was_enabled"], true);
    assert_eq!(events[0]["was_free_mode"], false);
    assert_eq!(events[0]["free_mode"], true);
}

#[test]
fn turning_off_also_stores_free_mode_off_so_ui_and_ctl_agree() {
    let env = TestEnv::new(state(true, true));

    set(
        &env.ctx,
        &caller(),
        &json!({"enabled": false}),
        AuthorizedOn::default(),
    )
    .unwrap();

    assert_eq!(env.control(), state(false, false));
}
