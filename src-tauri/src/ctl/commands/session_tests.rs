use super::*;
use crate::config::{AgentControlConfig, AgentWorktreesConfig, Config};
use crate::ctl::fake_host::{TestEnv, session_row};
use crate::ctl::host::{ActivationKind, DeferredActivation};
use serde_json::json;
use std::sync::{Arc, Mutex};

const ON: AgentControlConfig = AgentControlConfig {
    enabled: true,
    free_mode: false,
};

fn env_with(cfg: Config) -> TestEnv {
    let env = TestEnv::with_config(cfg);
    env.seed_workspace("W1");
    env.seed_workspace("W2");
    env.seed_session("S1", "W1", "caller");
    env.seed_session("T1", "W1", "target-one");
    env.seed_session("T2", "W2", "target-two");
    env
}

fn env() -> TestEnv {
    env_with(Config {
        agent_control: ON,
        ..Config::default()
    })
}

fn session_caller() -> CallerInfo {
    CallerInfo {
        session: Some("S1".into()),
        label: "caller".into(),
        peer_pid: None,
    }
}

fn external() -> CallerInfo {
    CallerInfo {
        session: None,
        label: "external: zsh (pid 4242)".into(),
        peer_pid: Some(4242),
    }
}

fn items(v: &Value) -> Vec<Value> {
    v.as_array()
        .or_else(|| v["sessions"].as_array())
        .cloned()
        .unwrap_or_default()
}

fn timeout() -> Result<Value, CtlError> {
    Err(CtlError::new("frontend_timeout", "no answer"))
}

fn tabs(ids: &[&str]) -> Result<Value, CtlError> {
    Ok(json!({"session_ids": ids}))
}

fn create_args(extra: Value) -> Value {
    let mut base = json!({"prompt": "do it", "workspace_id": "W1"});
    if let (Some(target), Some(source)) = (base.as_object_mut(), extra.as_object()) {
        target.extend(source.clone());
    }
    base
}

fn defer(env: &TestEnv, id: &str) {
    env.host.defer_activation(DeferredActivation {
        session: session_row(id, "W1", "deferred"),
        kind: ActivationKind::Create,
    });
}

#[tokio::test]
async fn list_filters_by_workspace() {
    let env = env();
    env.host
        .script_frontend("session.tabs", vec![tabs(&["T1"])]);

    let v = list(&env.ctx, &json!({"workspace_id": "W1"}))
        .await
        .unwrap();

    let ids: Vec<String> = items(&v)
        .iter()
        .map(|s| s["id"].as_str().unwrap_or_default().to_string())
        .collect();
    assert!(ids.contains(&"T1".to_string()));
    assert!(!ids.contains(&"T2".to_string()));
}

#[tokio::test]
async fn list_without_a_ready_webview_leaves_is_open_null_and_never_calls_it() {
    let env = env();
    env.host.set_ready(false);

    let v = list(&env.ctx, &json!({})).await.unwrap();

    assert!(!items(&v).is_empty());
    assert!(items(&v).iter().all(|s| s["is_open"].is_null()));
    assert!(env.host.frontend_calls().is_empty());
}

#[tokio::test]
async fn list_when_the_webview_does_not_answer_leaves_is_open_null() {
    for failure in [timeout(), Err(CtlError::new("frontend_error", "boom"))] {
        let env = env();
        env.host.script_frontend("session.tabs", vec![failure]);

        let v = list(&env.ctx, &json!({})).await.unwrap();

        assert!(!items(&v).is_empty());
        assert!(items(&v).iter().all(|s| s["is_open"].is_null()));
    }
}

#[tokio::test]
async fn create_rejects_a_blank_prompt() {
    let env = env();

    let err = create_worktree(
        &env.ctx,
        &session_caller(),
        &create_args(json!({"prompt": "  "})),
    )
    .await
    .unwrap_err();

    assert_eq!(err.reason, "invalid_args");
}

#[tokio::test]
async fn an_external_caller_must_name_a_workspace() {
    let env = env();

    let err = create_worktree(&env.ctx, &external(), &json!({"prompt": "do it"}))
        .await
        .unwrap_err();

    assert_eq!(err.reason, "invalid_args");
}

#[tokio::test]
async fn an_unknown_workspace_is_invalid() {
    let env = env();

    let err = create_worktree(
        &env.ctx,
        &external(),
        &create_args(json!({"workspace_id": "nope"})),
    )
    .await
    .unwrap_err();

    assert_eq!(err.reason, "invalid_workspace");
}

#[tokio::test]
async fn create_works_with_agent_spawned_worktrees_off() {
    let env = env_with(Config {
        agent_control: ON,
        agent_spawned_worktrees: AgentWorktreesConfig {
            enabled: false,
            ..Default::default()
        },
        ..Config::default()
    });
    env.host
        .script_frontend("session.activate-new", vec![Ok(json!({}))]);

    create_worktree(&env.ctx, &session_caller(), &create_args(json!({})))
        .await
        .unwrap();

    assert_eq!(env.host.build_calls().len(), 1);
}

#[tokio::test]
async fn an_identified_caller_without_a_workspace_uses_its_own() {
    let env = env();
    env.host
        .script_frontend("session.activate-new", vec![Ok(json!({}))]);

    create_worktree(&env.ctx, &session_caller(), &json!({"prompt": "do it"}))
        .await
        .unwrap();

    assert_eq!(env.host.build_calls()[0].workspace_id, "W1");
}

#[tokio::test]
async fn create_builds_queues_the_prompt_and_activates_once() {
    let env = env();
    env.host
        .script_frontend("session.activate-new", vec![Ok(json!({}))]);

    let v = create_worktree(&env.ctx, &session_caller(), &create_args(json!({})))
        .await
        .unwrap();

    assert_eq!(env.host.build_calls()[0].prompt, "do it");
    let activations = env.host.calls_to("session.activate-new");
    assert_eq!(activations.len(), 1);
    assert_eq!(activations[0].args["kind"], "create");
    assert_eq!(v["opened"], true);
    assert!(v["session_id"].is_string());
}

#[tokio::test]
async fn the_worktree_cap_returns_worktree_limit_without_building() {
    let env = env_with(Config {
        agent_control: ON,
        agent_spawned_worktrees: AgentWorktreesConfig {
            soft_worktree_cap: 3,
            ..Default::default()
        },
        ..Config::default()
    });
    env.host.set_worktree_count(Some(3));

    let err = create_worktree(&env.ctx, &session_caller(), &create_args(json!({})))
        .await
        .unwrap_err();

    assert_eq!(err.reason, "worktree_limit");
    assert!(env.host.build_calls().is_empty());
}

#[tokio::test]
async fn the_seventh_create_in_a_minute_is_rate_limited() {
    let env = env();
    env.host.script_frontend(
        "session.activate-new",
        (0..6).map(|_| Ok(json!({}))).collect(),
    );

    for _ in 0..6 {
        create_worktree(&env.ctx, &session_caller(), &create_args(json!({})))
            .await
            .unwrap();
    }
    let err = create_worktree(&env.ctx, &session_caller(), &create_args(json!({})))
        .await
        .unwrap_err();

    assert_eq!(err.reason, "rate_limited");
    assert_eq!(env.host.build_calls().len(), 6);
}

#[tokio::test]
async fn the_executor_never_asks_for_confirmation() {
    let env = env();
    env.host
        .script_frontend("session.activate-new", vec![Ok(json!({}))]);

    create_worktree(
        &env.ctx,
        &session_caller(),
        &create_args(json!({"permission_preset": "bypass"})),
    )
    .await
    .unwrap();

    assert!(env.host.confirm_prompts().is_empty());
}

#[tokio::test(start_paused = true)]
async fn two_failed_activations_report_a_deferred_session() {
    let env = env();
    env.host
        .script_frontend("session.activate-new", vec![timeout(), timeout()]);

    let v = create_worktree(&env.ctx, &session_caller(), &create_args(json!({})))
        .await
        .unwrap();

    assert_eq!(v["opened"], false);
    assert_eq!(v["activation"], "deferred");
    assert_eq!(env.host.deferred().len(), 1);
    assert_eq!(
        env.host.deferred()[0].session.id,
        v["session_id"].as_str().unwrap_or_default()
    );
}

#[tokio::test]
async fn the_spawn_ticket_is_held_during_the_build_and_released_after() {
    let env = env();
    env.host
        .script_frontend("session.activate-new", vec![Ok(json!({}))]);
    let seen = Arc::new(Mutex::new(None));
    let (guard, slot) = (env.ctx.ctl.spawn_guard.clone(), seen.clone());
    env.host.set_build(move |req| {
        *slot.lock().unwrap() = Some(guard.in_flight("S1"));
        Ok(session_row("built", &req.workspace_id, "n"))
    });

    create_worktree(&env.ctx, &session_caller(), &create_args(json!({})))
        .await
        .unwrap();

    assert_eq!(*seen.lock().unwrap(), Some(1));
    assert_eq!(env.ctx.ctl.spawn_guard.in_flight("S1"), 0);
}

#[tokio::test]
async fn opening_an_unknown_session_fails_without_a_frontend_call() {
    let env = env();

    let err = open(&env.ctx, &json!({"session_id": "nope"}))
        .await
        .unwrap_err();

    assert_eq!(err.reason, "unknown_session");
    assert!(env.host.frontend_calls().is_empty());
}

#[tokio::test]
async fn opening_an_inactive_session_calls_session_open_once() {
    let env = env();
    env.host
        .script_frontend("session.open", vec![Ok(json!({}))]);

    open(&env.ctx, &json!({"session_id": "T1"})).await.unwrap();

    let calls = env.host.calls_to("session.open");
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].args["session_id"], "T1");
}

#[tokio::test]
async fn opening_a_deferred_session_activates_it_as_new() {
    let env = env();
    env.seed_session("D1", "W1", "deferred");
    defer(&env, "D1");
    env.host
        .script_frontend("session.activate-new", vec![Ok(json!({}))]);

    open(&env.ctx, &json!({"session_id": "D1"})).await.unwrap();

    assert!(env.host.calls_to("session.open").is_empty());
    let calls = env.host.calls_to("session.activate-new");
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].args["kind"], "create");
    assert!(env.host.deferred().is_empty());
}

#[tokio::test]
async fn a_deferred_session_stays_queued_while_the_webview_is_not_ready() {
    let env = env();
    env.seed_session("D1", "W1", "deferred");
    defer(&env, "D1");
    env.host.set_ready(false);

    let err = open(&env.ctx, &json!({"session_id": "D1"}))
        .await
        .unwrap_err();

    assert_eq!(err.reason, "frontend_unavailable");
    assert_eq!(env.host.deferred().len(), 1);
}

#[tokio::test]
async fn a_failing_deferred_activation_is_requeued() {
    let env = env();
    env.seed_session("D1", "W1", "deferred");
    defer(&env, "D1");
    env.host
        .script_frontend("session.activate-new", vec![timeout()]);

    let _ = open(&env.ctx, &json!({"session_id": "D1"})).await;

    assert_eq!(env.host.deferred().len(), 1);
}

#[tokio::test]
async fn replay_activates_every_deferred_entry_once() {
    let env = env();
    for id in ["D1", "D2"] {
        env.seed_session(id, "W1", id);
        defer(&env, id);
    }
    env.host
        .script_frontend("session.activate-new", vec![Ok(json!({})), Ok(json!({}))]);

    replay_deferred(&*env.host, &env.ctx.db).await;

    assert_eq!(env.host.calls_to("session.activate-new").len(), 2);
    assert!(env.host.deferred().is_empty());
}

#[tokio::test]
async fn a_failing_replay_is_requeued_and_tried_once_per_trigger() {
    let env = env();
    env.seed_session("D1", "W1", "D1");
    defer(&env, "D1");
    env.host.script_frontend(
        "session.activate-new",
        vec![timeout(), timeout(), timeout()],
    );

    replay_deferred(&*env.host, &env.ctx.db).await;

    let calls = env.host.calls_to("session.activate-new");
    assert_eq!(calls.len(), 1);
    assert!(calls[0].replay, "replay replies start no further replay");
    assert_eq!(env.host.deferred().len(), 1);
}

#[tokio::test]
async fn an_entry_whose_session_is_gone_is_dropped() {
    let env = env();
    defer(&env, "gone");

    replay_deferred(&*env.host, &env.ctx.db).await;

    assert!(env.host.deferred().is_empty());
    assert!(env.host.calls_to("session.activate-new").is_empty());
}

#[tokio::test]
async fn a_not_ready_webview_takes_nothing_from_the_queue() {
    let env = env();
    env.seed_session("D1", "W1", "D1");
    defer(&env, "D1");
    env.host.set_ready(false);

    replay_deferred(&*env.host, &env.ctx.db).await;

    assert_eq!(env.host.deferred().len(), 1);
}

#[tokio::test]
async fn closing_a_session_without_a_tab_is_not_open() {
    let env = env();
    env.host.script_frontend("session.tabs", vec![tabs(&[])]);

    let err = close(&env.ctx, &json!({"session_id": "T1"}))
        .await
        .unwrap_err();

    assert_eq!(err.reason, "not_open");
    assert!(env.host.calls_to("session.close").is_empty());
}

#[tokio::test]
async fn closing_an_open_session_calls_the_frontend_once() {
    let env = env();
    env.host
        .script_frontend("session.tabs", vec![tabs(&["T1"])]);
    env.host
        .script_frontend("session.close", vec![Ok(json!({}))]);

    close(&env.ctx, &json!({"session_id": "T1"})).await.unwrap();

    assert_eq!(env.host.calls_to("session.close").len(), 1);
}
