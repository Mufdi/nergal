use super::*;
use crate::ctl::registry;
use serde_json::json;

const OFF: AgentControlConfig = AgentControlConfig {
    enabled: false,
    free_mode: false,
};
const ON: AgentControlConfig = AgentControlConfig {
    enabled: true,
    free_mode: false,
};
const FREE: AgentControlConfig = AgentControlConfig {
    enabled: true,
    free_mode: true,
};
const OFF_WITH_STORED_FREE: AgentControlConfig = AgentControlConfig {
    enabled: false,
    free_mode: true,
};

fn decide_for(command: &str, args: Value, cfg: AgentControlConfig) -> Decision {
    let spec = registry::find(command).unwrap_or_else(|| panic!("{command} is registered"));
    decide(spec, &args, cfg)
}

fn refused_with(decision: Decision) -> &'static str {
    match decision {
        Decision::Refuse(err) => err.reason,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn runs(decision: Decision) -> (bool, bool, Confirmation) {
    match decision {
        Decision::Run {
            destructive,
            confirm,
            confirmation_if_run,
        } => (destructive, confirm, confirmation_if_run),
        other => panic!("expected a run, got {other:?}"),
    }
}

#[test]
fn off_refuses_everything_except_help_status_and_set() {
    assert_eq!(
        refused_with(decide_for("settings.get", json!({}), OFF)),
        "agent_control_disabled"
    );
    assert_eq!(
        refused_with(decide_for("session.list", json!({}), OFF)),
        "agent_control_disabled"
    );
    assert_eq!(
        runs(decide_for("agent-control.status", json!({}), OFF)),
        (false, false, Confirmation::NotNeeded)
    );
    assert_eq!(
        runs(decide_for("help", json!({}), OFF)),
        (false, false, Confirmation::NotNeeded)
    );
}

#[test]
fn off_turning_agent_control_on_needs_a_dialog() {
    let decision = decide_for("agent-control.set", json!({"enabled": true}), OFF);

    assert_eq!(runs(decision), (true, true, Confirmation::Confirmed));
}

#[test]
fn free_mode_alone_while_off_is_an_invalid_state() {
    assert_eq!(
        refused_with(decide_for(
            "agent-control.set",
            json!({"free_mode": true}),
            OFF
        )),
        "invalid_state"
    );
}

#[test]
fn setting_a_switch_to_its_current_value_needs_no_dialog() {
    let decision = decide_for("agent-control.set", json!({"enabled": true}), ON);

    assert_eq!(runs(decision), (false, false, Confirmation::NotNeeded));
}

#[test]
fn turning_free_mode_on_while_it_is_off_needs_a_dialog() {
    let decision = decide_for("agent-control.set", json!({"free_mode": true}), ON);

    assert_eq!(runs(decision), (true, true, Confirmation::Confirmed));
}

#[test]
fn free_mode_does_not_skip_the_switch_dialog() {
    let decision = decide_for(
        "agent-control.set",
        json!({"enabled": true}),
        OFF_WITH_STORED_FREE,
    );

    assert_eq!(runs(decision), (true, true, Confirmation::Confirmed));
}

#[test]
fn free_mode_on_still_asks_to_turn_a_switch_on() {
    let decision = decide_for(
        "agent-control.set",
        json!({"enabled": true, "free_mode": true}),
        AgentControlConfig {
            enabled: true,
            free_mode: false,
        },
    );

    assert_eq!(runs(decision), (true, true, Confirmation::Confirmed));
}

#[test]
fn turning_a_switch_off_needs_no_dialog() {
    let decision = decide_for("agent-control.set", json!({"enabled": false}), ON);

    assert_eq!(runs(decision), (false, false, Confirmation::NotNeeded));
}

#[test]
fn a_destructive_setting_asks_while_free_mode_is_off() {
    let decision = decide_for(
        "settings.set",
        json!({"key": "claude_binary", "value": "/opt/x"}),
        ON,
    );

    assert_eq!(runs(decision), (true, true, Confirmation::Confirmed));
}

#[test]
fn the_soft_worktree_cap_is_destructive() {
    let decision = decide_for(
        "settings.set",
        json!({"key": "agent_spawned_worktrees.soft_worktree_cap", "value": 20}),
        ON,
    );

    assert_eq!(runs(decision), (true, true, Confirmation::Confirmed));
}

#[test]
fn capability_switches_are_destructive_only_when_turned_on() {
    for key in [
        "mcp_server_enabled",
        "cross_session.enabled",
        "agent_spawned_worktrees.enabled",
    ] {
        let on = decide_for("settings.set", json!({"key": key, "value": true}), ON);
        let off = decide_for("settings.set", json!({"key": key, "value": false}), ON);

        assert_eq!(runs(on), (true, true, Confirmation::Confirmed), "{key} on");
        assert_eq!(
            runs(off),
            (false, false, Confirmation::NotNeeded),
            "{key} off"
        );
    }
}

#[test]
fn a_non_destructive_setting_runs_with_no_dialog() {
    let decision = decide_for(
        "settings.set",
        json!({"key": "panel_glow", "value": true}),
        ON,
    );

    assert_eq!(runs(decision), (false, false, Confirmation::NotNeeded));
}

#[test]
fn free_mode_runs_a_destructive_setting_without_a_dialog() {
    let decision = decide_for(
        "settings.set",
        json!({"key": "claude_binary", "value": "/opt/x"}),
        FREE,
    );

    assert_eq!(runs(decision), (true, false, Confirmation::FreeMode));
}

#[test]
fn escalation_inputs_make_a_worktree_session_destructive() {
    let cases = [
        json!({"prompt": "x", "launch_options": {"permission_preset": "bypass"}}),
        json!({"prompt": "x", "launch_options": {"startup_command": "pnpm install"}}),
        json!({"prompt": "x", "launch_options": {"allow_skip_in_cycle": true}}),
    ];

    for args in cases {
        let decision = decide_for("session.create-worktree", args.clone(), ON);
        assert_eq!(
            runs(decision),
            (true, true, Confirmation::Confirmed),
            "{args}"
        );
    }
}

#[test]
fn a_plain_worktree_session_and_a_blank_startup_command_are_not_destructive() {
    let cases = [
        json!({"prompt": "x"}),
        json!({"prompt": "x", "launch_options": {"permission_preset": "auto", "startup_command": "   "}}),
        json!({"prompt": "x", "launch_options": {"allow_skip_in_cycle": false}}),
    ];

    for args in cases {
        let decision = decide_for("session.create-worktree", args.clone(), ON);
        assert_eq!(
            runs(decision),
            (false, false, Confirmation::NotNeeded),
            "{args}"
        );
    }
}

#[test]
fn free_mode_skips_the_dialog_for_a_worktree_escalation_input() {
    let args = json!({"prompt": "x", "launch_options": {"permission_preset": "bypass"}});

    assert_eq!(
        runs(decide_for("session.create-worktree", args, FREE)),
        (true, false, Confirmation::FreeMode)
    );
}

#[test]
fn browser_access_set_is_reachable_while_agent_control_is_off() {
    assert!(RUNS_WHILE_OFF.contains(&"browser.access-set"));
    let decision = decide_for("browser.access-set", json!({"enabled": true}), OFF);

    assert!(
        matches!(decision, Decision::Run { .. }),
        "refused while off: {decision:?}"
    );
    assert_eq!(
        refused_with(decide_for("settings.get", json!({}), OFF)),
        "agent_control_disabled"
    );
}
