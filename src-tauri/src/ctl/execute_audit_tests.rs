use super::*;
use crate::config::AgentControlConfig;
use crate::ctl::cancel;
use crate::ctl::fake_host::{ConfirmStep, TestEnv};
use crate::ctl::host::ConfirmOutcome;
use serde_json::json;

const ON: AgentControlConfig = AgentControlConfig {
    enabled: true,
    free_mode: false,
};

fn session_caller(label: &str, pid: Option<u32>) -> CallerInfo {
    CallerInfo {
        session: Some("S1".into()),
        label: label.into(),
        peer_pid: pid,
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

#[tokio::test]
async fn every_row_records_the_peer_process_for_session_and_external_callers() {
    let env = TestEnv::new(ON);
    let external = CallerInfo {
        session: None,
        label: "external".into(),
        peer_pid: Some(99),
    };

    run(
        &env,
        &session_caller("api-fix", Some(10)),
        "session.list",
        json!({}),
    )
    .await;
    run(&env, &external, "session.list", json!({})).await;

    let rows = env.rows();
    assert_eq!(rows.len(), 2);
    for row in rows {
        let peer = env
            .ctx
            .with_db(|db| db.agent_activity_peer(row.id))
            .unwrap();
        assert!(
            peer.as_deref().is_some_and(|p| p.starts_with("pid ")),
            "{peer:?}"
        );
    }
}

#[tokio::test]
async fn the_dialog_states_the_caller_kind_and_session_id_apart_from_its_label() {
    let env = TestEnv::new(ON);
    env.host
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Deny));

    run(
        &env,
        &session_caller("trusted\u{202E}-name", None),
        "settings.set",
        json!({"key": "claude_binary", "value": "/opt/x"}),
    )
    .await;

    let prompt = env.host.confirm_prompts().remove(0);
    assert_eq!(prompt.caller_label, "trusted-name");
    assert!(
        prompt.why.contains("Caller kind: session"),
        "{}",
        prompt.why
    );
    assert!(prompt.why.contains("Session id: S1"), "{}", prompt.why);
}

#[tokio::test]
async fn the_peer_captured_at_connect_time_is_what_the_row_records() {
    let env = TestEnv::new(ON);
    let caller = session_caller("api-fix", Some(10));

    execute_with_peer(
        &env.ctx,
        &caller,
        &json!({"command": "session.list", "args": {}}),
        cancel::CancelToken::never(),
        Some("pid 10, exe captured-at-connect".into()),
    )
    .await;

    let row = env.rows().remove(0);
    let peer = env
        .ctx
        .with_db(|db| db.agent_activity_peer(row.id))
        .unwrap();
    assert_eq!(peer.as_deref(), Some("pid 10, exe captured-at-connect"));
}
