use super::*;
use crate::config::AgentControlConfig;
use crate::ctl::authorize::{Decision, decide};
use crate::ctl::fake_host::TestEnv;
use crate::ctl::registry;
use serde_json::json;

fn caller() -> CallerInfo {
    CallerInfo {
        session: Some("S1".into()),
        label: "api-fix".into(),
        peer_pid: None,
    }
}

const LEGACY: AgentControlConfig = AgentControlConfig {
    enabled: false,
    free_mode: true,
};

#[test]
fn an_old_config_with_free_mode_stored_while_off_still_counts_free_mode_as_off() {
    let spec = registry::find("agent-control.set").unwrap();

    let decision = decide(spec, &json!({"free_mode": true, "enabled": true}), LEGACY);

    let Decision::Run {
        destructive,
        confirm,
        ..
    } = decision
    else {
        panic!("the call must run through a dialog");
    };
    assert!(destructive && confirm);
}

#[test]
fn a_write_that_turns_free_mode_on_over_a_legacy_state_needs_its_own_authorization() {
    let fx = TestEnv::new(LEGACY);

    let err = set(
        &fx.ctx,
        &caller(),
        &json!({"enabled": true, "free_mode": true}),
        AuthorizedOn {
            enabled: true,
            free_mode: false,
        },
    )
    .unwrap_err();

    assert_eq!(err.reason, "invalid_state");
    assert_eq!(fx.control(), LEGACY);
}

#[test]
fn a_confirmed_call_over_a_legacy_state_writes_both_switches() {
    let fx = TestEnv::new(LEGACY);

    set(
        &fx.ctx,
        &caller(),
        &json!({"enabled": true, "free_mode": true}),
        AuthorizedOn {
            enabled: true,
            free_mode: true,
        },
    )
    .unwrap();

    assert_eq!(
        fx.control(),
        AgentControlConfig {
            enabled: true,
            free_mode: true
        }
    );
}
