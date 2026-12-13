use super::*;
use crate::config::AgentControlConfig;
use crate::ctl::cancel;
use crate::ctl::fake_host::{ConfirmStep, TestEnv, session_row};
use crate::ctl::host::ConfirmOutcome;
use crate::models::{LaunchOptions, PermissionPreset};
use serde_json::json;

const ON: AgentControlConfig = AgentControlConfig {
    enabled: true,
    free_mode: false,
};
const FREE: AgentControlConfig = AgentControlConfig {
    enabled: true,
    free_mode: true,
};

fn caller() -> CallerInfo {
    CallerInfo {
        session: Some("S1".into()),
        label: "api-fix".into(),
        peer_pid: None,
    }
}

fn test_env(control: AgentControlConfig, stored: Option<LaunchOptions>) -> TestEnv {
    let env = TestEnv::new(control);
    env.seed_workspace("W1");
    let mut target = session_row("T", "W1", "target");
    target.launch_options = stored;
    env.ctx.with_db(|db| db.create_session(&target)).unwrap();
    env.host
        .script_frontend("session.open", vec![Ok(json!({}))]);
    env
}

fn bypass() -> Option<LaunchOptions> {
    Some(LaunchOptions {
        permission_preset: PermissionPreset::Bypass,
        ..Default::default()
    })
}

async fn open(env: &TestEnv) -> Value {
    execute(
        &env.ctx,
        &caller(),
        &json!({"command": "session.open", "args": {"session_id": "T"}}),
        cancel::CancelToken::never(),
    )
    .await
}

#[tokio::test]
async fn opening_a_stored_bypass_session_asks_the_user() {
    let env = test_env(ON, bypass());
    env.host
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Deny));

    let out = open(&env).await;

    assert_eq!(out["error"]["reason"], "confirmation_denied");
    assert!(env.host.calls_to("session.open").is_empty());
    assert_eq!(env.host.confirm_prompts().len(), 1);
}

#[tokio::test]
async fn an_allowed_open_of_an_escalating_session_runs() {
    let env = test_env(ON, bypass());
    env.host
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Allow));

    let out = open(&env).await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(env.host.calls_to("session.open").len(), 1);
}

#[tokio::test]
async fn free_mode_opens_it_without_a_dialog_and_logs_free_mode() {
    let env = test_env(FREE, bypass());

    let out = open(&env).await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(env.host.confirm_prompts().is_empty());
    let row = env.rows().remove(0);
    assert_eq!(row.confirmation, "free_mode");
    assert!(row.destructive);
}

#[tokio::test]
async fn a_session_with_benign_options_opens_without_a_dialog() {
    let env = test_env(
        ON,
        Some(LaunchOptions {
            permission_preset: PermissionPreset::Plan,
            ..Default::default()
        }),
    );

    let out = open(&env).await;

    assert_eq!(out["ok"], true, "{out}");
    assert!(env.host.confirm_prompts().is_empty());
}

#[test]
fn an_unreadable_session_row_fails_closed() {
    assert!(open_escalates(Err(anyhow::anyhow!("unreadable")), false));
    assert!(!open_escalates(Ok(None), false));
}

#[test]
fn a_live_session_is_not_relaunched_so_it_never_escalates() {
    let mut row = session_row("T", "W1", "target");
    row.launch_options = bypass();

    assert!(!open_escalates(Ok(Some(row.clone())), true));
    assert!(open_escalates(Ok(Some(row)), false));
}
