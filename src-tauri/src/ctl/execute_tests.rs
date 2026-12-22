use super::*;
use crate::config::AgentControlConfig;
use crate::ctl::cancel;
use crate::ctl::fake_host::{ConfirmStep, TestEnv, read_config};
use crate::ctl::host::ConfirmOutcome;
use crate::db::ActivityEntry;
use serde_json::json;
use std::sync::{Arc, Mutex};

const ON: AgentControlConfig = AgentControlConfig {
    enabled: true,
    free_mode: false,
};
const FREE: AgentControlConfig = AgentControlConfig {
    enabled: true,
    free_mode: true,
};
const OFF: AgentControlConfig = AgentControlConfig {
    enabled: false,
    free_mode: false,
};

fn external() -> CallerInfo {
    CallerInfo {
        session: None,
        label: "external: zsh (pid 4242)".into(),
        peer_pid: Some(4242),
    }
}

fn session_caller() -> CallerInfo {
    CallerInfo {
        session: Some("S1".into()),
        label: "api-fix".into(),
        peer_pid: None,
    }
}

async fn run(env: &TestEnv, caller: &CallerInfo, command: &str, args: Value) -> Value {
    execute(
        &env.ctx,
        caller,
        &json!({"command": command, "args": args}),
        cancel::CancelToken::never(),
    )
    .await
}

fn reason(envelope: &Value) -> &str {
    envelope["error"]["reason"].as_str().unwrap_or_default()
}

fn last_row(env: &TestEnv) -> ActivityEntry {
    env.rows().into_iter().next().expect("one activity row")
}

fn confirm_script(env: &TestEnv, outcome: ConfirmOutcome) {
    env.host.script_confirm(ConfirmStep::Outcome(outcome));
}

fn set_binary(value: &str) -> Value {
    json!({"key": "claude_binary", "value": value})
}

#[tokio::test]
async fn a_user_who_allows_runs_the_destructive_setting_once() {
    let env = TestEnv::new(ON);
    confirm_script(&env, ConfirmOutcome::Allow);
    let before = read_config(&env.config_path).claude_binary;

    let out = run(&env, &external(), "settings.set", set_binary("/opt/x")).await;

    assert_eq!(out["ok"], true, "{out}");
    let prompts = env.host.confirm_prompts();
    assert_eq!(prompts.len(), 1);
    assert_eq!(prompts[0].command, "settings.set");
    assert!(prompts[0].args_pretty.contains("claude_binary"));
    assert_ne!(read_config(&env.config_path).claude_binary, before);
    let row = last_row(&env);
    assert_eq!(
        (row.confirmation.as_str(), row.outcome.as_str()),
        ("confirmed", "ok")
    );
}

#[tokio::test]
async fn the_config_is_unchanged_until_the_user_allows() {
    let env = TestEnv::new(ON);
    let path = env.config_path.clone();
    let seen = Arc::new(Mutex::new(String::new()));
    let slot = seen.clone();
    env.host.script_confirm(ConfirmStep::Do(
        Box::new(move || *slot.lock().unwrap() = read_config(&path).claude_binary),
        ConfirmOutcome::Allow,
    ));
    let before = read_config(&env.config_path).claude_binary;

    run(&env, &external(), "settings.set", set_binary("/opt/x")).await;

    assert_eq!(*seen.lock().unwrap(), before);
}

#[tokio::test]
async fn user_denies_a_destructive_call() {
    let env = TestEnv::new(ON);
    confirm_script(&env, ConfirmOutcome::Deny);
    let before = read_config(&env.config_path).claude_binary;

    let out = run(&env, &external(), "settings.set", set_binary("/opt/x")).await;

    assert_eq!(reason(&out), "confirmation_denied");
    assert_eq!(read_config(&env.config_path).claude_binary, before);
    let row = last_row(&env);
    assert_eq!(
        (row.confirmation.as_str(), row.outcome.as_str()),
        ("denied", "refused")
    );
}

#[tokio::test]
async fn timeout_refuses_and_closes_the_dialog() {
    let env = TestEnv::new(ON);
    confirm_script(&env, ConfirmOutcome::TimedOut);

    let out = run(&env, &external(), "settings.set", set_binary("/opt/x")).await;

    assert_eq!(reason(&out), "confirmation_timeout");
    assert_eq!(env.host.emitted("ctl:confirm-cancel").len(), 1);
    assert_eq!(last_row(&env).confirmation, "timed_out");
}

#[tokio::test]
async fn webview_unavailable_fails_closed() {
    let env = TestEnv::new(ON);
    env.host.set_ready(false);
    let before = read_config(&env.config_path).claude_binary;

    let out = run(&env, &external(), "settings.set", set_binary("/opt/x")).await;

    assert_eq!(reason(&out), "frontend_unavailable");
    assert_eq!(read_config(&env.config_path).claude_binary, before);
    assert_eq!(last_row(&env).confirmation, "unavailable");
}

#[tokio::test]
async fn cancel_closes_the_dialog() {
    let env = TestEnv::new(ON);
    env.host.script_confirm(ConfirmStep::Block);
    let (source, token) = cancel::channel();
    let before = read_config(&env.config_path).claude_binary;

    let caller = external();
    let params = json!({"command": "settings.set", "args": set_binary("/opt/x")});
    let call = execute(&env.ctx, &caller, &params, token);
    let (out, ()) = tokio::join!(call, async {
        env.host.wait_for_confirm().await;
        source.cancel();
    });
    env.host.release_confirm(ConfirmOutcome::Allow);

    assert_eq!(out["ok"], false);
    assert_eq!(read_config(&env.config_path).claude_binary, before);
    assert_eq!(env.host.emitted("ctl:confirm-cancel").len(), 1);
    assert_eq!(last_row(&env).outcome, "cancelled");
}

#[tokio::test]
async fn caller_gives_up_while_the_dialog_is_open() {
    let env = TestEnv::new(ON);
    env.host.script_confirm(ConfirmStep::Block);
    let (source, token) = cancel::channel();
    let before = read_config(&env.config_path).claude_binary;

    let caller = external();
    let params = json!({"command": "settings.set", "args": set_binary("/opt/x")});
    let call = execute(&env.ctx, &caller, &params, token);
    let (out, ()) = tokio::join!(call, async {
        env.host.wait_for_confirm().await;
        source.cancel();
    });
    env.host.release_confirm(ConfirmOutcome::Allow);

    assert_eq!(out["ok"], false);
    assert_eq!(env.host.emitted("ctl:confirm-cancel").len(), 1);
    assert_eq!(read_config(&env.config_path).claude_binary, before);
    let row = last_row(&env);
    assert_eq!(
        (row.confirmation.as_str(), row.outcome.as_str()),
        ("cancelled", "cancelled")
    );
}

#[tokio::test]
async fn free_mode_runs_without_a_dialog() {
    let env = TestEnv::new(FREE);

    let out = run(&env, &external(), "settings.set", set_binary("/opt/x")).await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(env.host.confirm_prompts().is_empty());
    assert_eq!(last_row(&env).confirmation, "free_mode");
}

#[tokio::test]
async fn a_non_destructive_setting_runs_at_once() {
    let env = TestEnv::new(ON);

    let out = run(
        &env,
        &external(),
        "settings.set",
        json!({"key": "panel_glow", "value": true}),
    )
    .await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(env.host.confirm_prompts().is_empty());
    assert_eq!(last_row(&env).confirmation, "not_needed");
}

#[tokio::test]
async fn the_agent_turns_agent_control_on_after_the_user_allows() {
    let env = TestEnv::new(OFF);
    confirm_script(&env, ConfirmOutcome::Allow);

    let out = run(
        &env,
        &session_caller(),
        "agent-control.set",
        json!({"enabled": true}),
    )
    .await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(env.control().enabled);
    assert_eq!(env.host.emitted("ctl:switch-changed").len(), 1);
    let row = last_row(&env);
    assert_eq!(
        (row.confirmation.as_str(), row.outcome.as_str()),
        ("confirmed", "ok")
    );
}

#[tokio::test]
async fn a_denied_switch_dialog_leaves_the_switch_off() {
    let env = TestEnv::new(OFF);
    confirm_script(&env, ConfirmOutcome::Deny);

    let out = run(
        &env,
        &session_caller(),
        "agent-control.set",
        json!({"enabled": true}),
    )
    .await;

    assert_eq!(reason(&out), "confirmation_denied");
    assert!(!env.control().enabled);
}

#[tokio::test]
async fn turning_off_needs_no_dialog() {
    let env = TestEnv::new(ON);

    let out = run(
        &env,
        &session_caller(),
        "agent-control.set",
        json!({"enabled": false}),
    )
    .await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(env.host.confirm_prompts().is_empty());
    assert!(!env.control().enabled);
    assert!(!env.control().free_mode);
}

#[tokio::test]
async fn free_mode_alone_while_off_is_an_invalid_state() {
    let env = TestEnv::new(OFF);

    let out = run(
        &env,
        &session_caller(),
        "agent-control.set",
        json!({"free_mode": true}),
    )
    .await;

    assert_eq!(reason(&out), "invalid_state");
    assert!(env.host.confirm_prompts().is_empty());
}

#[tokio::test]
async fn a_second_switch_dialog_is_refused_while_one_is_pending() {
    let env = TestEnv::new(OFF);
    env.host.script_confirm(ConfirmStep::Block);

    let first_caller = session_caller();
    let first = run(
        &env,
        &first_caller,
        "agent-control.set",
        json!({"enabled": true}),
    );
    let second = async {
        env.host.wait_for_confirm().await;
        let out = run(
            &env,
            &external(),
            "agent-control.set",
            json!({"enabled": true}),
        )
        .await;
        env.host.release_confirm(ConfirmOutcome::Deny);
        out
    };
    let (_, refused) = tokio::join!(first, second);

    assert_eq!(reason(&refused), "confirmation_pending");
}

#[tokio::test]
async fn a_refused_call_is_logged_with_the_external_label() {
    let env = TestEnv::new(OFF);

    let out = run(&env, &external(), "session.list", json!({})).await;

    assert_eq!(reason(&out), "agent_control_disabled");
    let rows = env.rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].command, "session.list");
    assert_eq!(rows[0].outcome, "refused");
    assert_eq!(
        rows[0].error_reason.as_deref(),
        Some("agent_control_disabled")
    );
    assert_eq!(rows[0].caller_label, "external: zsh (pid 4242)");
}

#[tokio::test]
async fn the_default_config_refuses_commands() {
    let env = TestEnv::with_config(crate::config::Config::default());

    let out = run(&env, &external(), "settings.get", json!({})).await;

    assert_eq!(reason(&out), "agent_control_disabled");
}

#[tokio::test]
async fn cooldown_after_the_caller_gives_up() {
    let env = TestEnv::new(OFF);
    confirm_script(&env, ConfirmOutcome::Cancelled);

    run(
        &env,
        &session_caller(),
        "agent-control.set",
        json!({"enabled": true}),
    )
    .await;
    let again = run(
        &env,
        &session_caller(),
        "agent-control.set",
        json!({"enabled": true}),
    )
    .await;

    assert_eq!(reason(&again), "confirmation_cooldown");
    assert_eq!(env.host.confirm_prompts().len(), 1);
}

#[tokio::test]
async fn one_dialog_for_an_escalation_input() {
    let env = TestEnv::new(ON);
    env.seed_workspace("W1");
    env.host
        .script_frontend("session.activate-new", vec![Ok(json!({}))]);
    confirm_script(&env, ConfirmOutcome::Allow);

    let out = run(
        &env,
        &external(),
        "session.create-worktree",
        json!({"prompt": "do it", "workspace_id": "W1", "permission_preset": "bypass"}),
    )
    .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(env.host.confirm_prompts().len(), 1);
    assert_eq!(env.host.build_calls().len(), 1);
}

#[tokio::test]
async fn limit_is_checked_before_the_dialog() {
    let env = TestEnv::with_config(crate::config::Config {
        agent_control: ON,
        agent_spawned_worktrees: crate::config::AgentWorktreesConfig {
            soft_worktree_cap: 2,
            ..Default::default()
        },
        ..crate::config::Config::default()
    });
    env.seed_workspace("W1");
    env.host.set_worktree_count(Some(2));

    let out = run(
        &env,
        &external(),
        "session.create-worktree",
        json!({"prompt": "do it", "workspace_id": "W1", "permission_preset": "bypass"}),
    )
    .await;

    assert_eq!(reason(&out), "worktree_limit");
    assert!(env.host.confirm_prompts().is_empty());
}

#[tokio::test]
async fn dialog_confirmed_free_mode_only() {
    let env = TestEnv::new(ON);
    let flipped = env.config_path.clone();
    env.host.script_confirm(ConfirmStep::Do(
        Box::new(move || {
            let mut cfg = read_config(&flipped);
            cfg.agent_control = OFF;
            crate::ctl::fake_host::write_config(&flipped, &cfg);
        }),
        ConfirmOutcome::Allow,
    ));

    let out = run(
        &env,
        &session_caller(),
        "agent-control.set",
        json!({"enabled": true, "free_mode": true}),
    )
    .await;

    assert_eq!(reason(&out), "invalid_state");
    assert_eq!(env.control(), OFF);
}

#[tokio::test]
async fn a_switch_turned_off_while_a_destructive_dialog_is_open_blocks_the_write() {
    let env = TestEnv::new(ON);
    let flipped = env.config_path.clone();
    env.host.script_confirm(ConfirmStep::Do(
        Box::new(move || {
            let mut cfg = read_config(&flipped);
            cfg.agent_control = OFF;
            crate::ctl::fake_host::write_config(&flipped, &cfg);
        }),
        ConfirmOutcome::Allow,
    ));
    let before = read_config(&env.config_path).claude_binary;

    let out = run(&env, &external(), "settings.set", set_binary("/opt/x")).await;

    assert_eq!(reason(&out), "agent_control_disabled");
    assert_eq!(read_config(&env.config_path).claude_binary, before);
}

#[tokio::test]
async fn switch_turned_off_while_the_dialog_is_open() {
    let env = TestEnv::new(ON);
    env.seed_workspace("W1");
    let flipped = env.config_path.clone();
    env.host.script_confirm(ConfirmStep::Do(
        Box::new(move || {
            let mut cfg = read_config(&flipped);
            cfg.agent_control = OFF;
            crate::ctl::fake_host::write_config(&flipped, &cfg);
        }),
        ConfirmOutcome::Allow,
    ));

    let out = run(
        &env,
        &external(),
        "session.create-worktree",
        json!({"prompt": "do it", "workspace_id": "W1", "permission_preset": "bypass"}),
    )
    .await;

    assert_eq!(reason(&out), "agent_control_disabled");
    assert!(env.host.build_calls().is_empty());
}

#[tokio::test]
async fn help_returns_the_registry_with_agent_control_off_and_logs_one_read_only_row() {
    let env = TestEnv::new(OFF);

    let out = run(&env, &external(), "help", json!({})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(out["result"]["commands"].as_array().is_some_and(|c| {
        c.len()
            == super::registry::registry()
                .iter()
                .filter(|s| s.public)
                .count()
    }));
    assert_eq!(out["result"]["agent_control"]["enabled"], false);
    let rows = env.rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].command, "help");
}

#[tokio::test]
async fn create_without_a_ready_webview_fails_before_any_build() {
    let env = TestEnv::new(ON);
    env.seed_workspace("W1");
    env.host.set_ready(false);

    let out = run(
        &env,
        &external(),
        "session.create-worktree",
        json!({"prompt": "do it", "workspace_id": "W1"}),
    )
    .await;

    assert_eq!(reason(&out), "frontend_unavailable");
    assert!(env.host.build_calls().is_empty());
}

#[tokio::test]
async fn internal_command_is_not_callable() {
    let env = TestEnv::new(ON);

    for command in ["session.activate-new", "session.tabs"] {
        let out = run(&env, &external(), command, json!({})).await;
        assert_eq!(reason(&out), "unknown_command", "{command}");
    }

    assert!(env.host.frontend_calls().is_empty());
    let help = run(&env, &external(), "help", json!({})).await;
    let text = help.to_string();
    assert!(!text.contains("session.activate-new") && !text.contains("session.tabs"));
}

#[tokio::test]
async fn permits_are_released_after_every_outcome() {
    let env = TestEnv::new(OFF);
    confirm_script(&env, ConfirmOutcome::Deny);

    run(
        &env,
        &session_caller(),
        "agent-control.set",
        json!({"enabled": true}),
    )
    .await;
    let started = std::time::Instant::now();
    let probe = env.ctx.ctl.confirm_gate.admit(
        crate::ctl::confirm_gate::ConfirmKind::Destructive,
        "other-caller",
        started,
    );

    assert!(probe.is_ok(), "the denied call must not leak its slot");
}

#[tokio::test]
async fn status_works_while_off() {
    let env = TestEnv::new(OFF);

    let out = run(&env, &external(), "agent-control.status", json!({})).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"], json!({"enabled": false, "free_mode": false}));
}

#[tokio::test]
async fn escalation_input_asks_first() {
    let env = TestEnv::new(ON);
    env.seed_workspace("W1");
    env.host
        .script_frontend("session.activate-new", vec![Ok(json!({}))]);
    let host = env.host.clone();
    let builds_before_allow = Arc::new(Mutex::new(usize::MAX));
    let slot = builds_before_allow.clone();
    env.host.script_confirm(ConfirmStep::Do(
        Box::new(move || *slot.lock().unwrap() = host.build_calls().len()),
        ConfirmOutcome::Allow,
    ));

    let out = run(
        &env,
        &external(),
        "session.create-worktree",
        json!({
            "workspace_id": "W1",
            "prompt": "go",
            "launch_options": {"permission_preset": "bypass"}
        }),
    )
    .await;

    assert_eq!(out["ok"], true, "{out}");
    let prompts = env.host.confirm_prompts();
    assert_eq!(prompts.len(), 1);
    assert!(
        serde_json::to_string(&prompts[0])
            .unwrap()
            .contains("bypass")
    );
    assert_eq!(*builds_before_allow.lock().unwrap(), 0);
    assert_eq!(env.host.build_calls().len(), 1);
}
