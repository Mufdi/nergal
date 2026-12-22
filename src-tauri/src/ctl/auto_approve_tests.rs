use super::*;
use crate::agents::claude_code::plan::PlanWatcher;
use crate::config::{AgentControlConfig, AgentWorktreesConfig};
use crate::ctl::CtlError;
use crate::ctl::fake_host::{TestEnv, session_row};
use crate::mcp::delivery::NoopDelivery;
use crate::mcp::worktree_sessions::{
    ApproveDeps, ApproveEdits, RequestKind, WorktreeRequestState, approve_worktree_core,
    config_agent_resolver,
};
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

fn request(id: &str, startup_command: Option<&str>) -> PendingWorktreeRequest {
    PendingWorktreeRequest {
        settings_cwd: None,
        id: id.into(),
        kind: RequestKind::Create,
        requesting_session: "R".into(),
        workspace_id: "W1".into(),
        repo_path: std::path::PathBuf::from("repo-w1"),
        branch_name: None,
        prompt: "do it".into(),
        agent: None,
        permission_preset: None,
        startup_command: startup_command.map(String::from),
        allow_skip_in_cycle: false,
        launch_options: None,
        created_at: 0,
        timeout_secs: 60,
    }
}

fn gated(env: &TestEnv, req: &PendingWorktreeRequest) {
    env.ctx.worktree_gate.insert_auto_inflight(req.clone());
    env.host.set_gate(env.ctx.worktree_gate.clone());
}

fn failed_reason(env: &TestEnv, id: &str) -> String {
    match env.ctx.worktree_gate.status(id) {
        WorktreeRequestState::Failed { reason } => reason,
        other => panic!("expected failed, got {other:?}"),
    }
}

#[tokio::test]
async fn auto_approval_failure_is_reported() {
    let env = TestEnv::new(ON);
    let plain = env.dir.path().join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    env.ctx
        .with_db(|db| db.create_workspace("W1", "w1", &plain.to_string_lossy()))
        .unwrap();
    let req = PendingWorktreeRequest {
        settings_cwd: None,
        repo_path: plain,
        ..request("a1", None)
    };
    gated(&env, &req);
    let pty = crate::pty::PtyManager::new();
    let watcher = Arc::new(Mutex::new(PlanWatcher::for_tests().unwrap()));
    let (gate, db, agents) = (
        env.ctx.worktree_gate.clone(),
        env.ctx.db.clone(),
        env.ctx.agents.clone(),
    );
    env.host.set_approve(move |id| {
        approve_worktree_core(
            ApproveDeps {
                gate: &gate,
                db: &db,
                agents: &agents,
                plan_watcher: &watcher,
                pty: &pty,
                delivery: &NoopDelivery,
                agent_worktrees: AgentWorktreesConfig {
                    enabled: true,
                    ..Default::default()
                },
                cross_session: Default::default(),
                resolve_agent: config_agent_resolver(Default::default()),
            },
            id,
            ApproveEdits::default(),
            false,
        )
    });

    run_auto_approve(&*env.host, &env.ctx.ctl.config, &req, None).await;

    assert_eq!(
        failed_reason(&env, "a1"),
        "workspace is not a git repository"
    );
    let rows = env.host.activities();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].command, "worktree.auto-approve");
    assert_eq!(rows[0].outcome, "error");
}

#[tokio::test(start_paused = true)]
async fn activation_is_retried_while_the_webview_stays_ready() {
    let env = TestEnv::new(ON);
    env.host.script_frontend(
        "session.activate-new",
        vec![
            Err(CtlError::new("frontend_timeout", "no answer")),
            Ok(json!({})),
        ],
    );
    let session = session_row("s1", "W1", "n");

    let outcome = activate_with_retry(&*env.host, &session, ActivationKind::Create).await;

    assert_eq!(outcome, Activation::Opened);
    assert_eq!(env.host.calls_to("session.activate-new").len(), 2);
    assert!(env.host.deferred().is_empty());
}

#[tokio::test(start_paused = true)]
async fn two_failed_activations_defer_the_session_once() {
    let env = TestEnv::new(ON);
    env.host.script_frontend(
        "session.activate-new",
        vec![
            Err(CtlError::new("frontend_timeout", "no answer")),
            Err(CtlError::new("frontend_timeout", "no answer")),
        ],
    );
    let session = session_row("s1", "W1", "n");

    let outcome = activate_with_retry(&*env.host, &session, ActivationKind::Create).await;

    assert_eq!(outcome, Activation::Deferred);
    let deferred = env.host.deferred();
    assert_eq!(deferred.len(), 1);
    assert_eq!(deferred[0].session.id, "s1");
    assert_eq!(deferred[0].kind, ActivationKind::Create);
}

#[tokio::test]
async fn switch_turned_off_before_the_build() {
    let env = TestEnv::new(ON);
    let req = request("a2", None);
    gated(&env, &req);
    env.set_control(AgentControlConfig::default());

    run_auto_approve(&*env.host, &env.ctx.ctl.config, &req, None).await;

    assert_eq!(
        failed_reason(&env, "a2"),
        "agent control disabled before build"
    );
    assert!(env.ctx.worktree_gate.get_auto_inflight("a2").is_none());
    assert!(env.host.build_calls().is_empty());
    assert!(env.host.approve_calls().is_empty());
    let rows = env.host.activities();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].outcome, "error");
}

#[tokio::test]
async fn free_mode_turned_off_before_the_build() {
    let env = TestEnv::new(FREE);
    let req = request("a3", Some("pnpm install"));
    gated(&env, &req);
    env.set_control(ON);

    run_auto_approve(&*env.host, &env.ctx.ctl.config, &req, None).await;

    assert_eq!(
        failed_reason(&env, "a3"),
        "auto-approval conditions changed before build"
    );
    assert!(env.host.approve_calls().is_empty());
    let rows = env.host.activities();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].outcome, "error");
}

#[tokio::test(start_paused = true)]
async fn free_mode_turned_off_still_builds_a_request_without_escalation_input() {
    let env = TestEnv::new(FREE);
    let req = request("a4", None);
    gated(&env, &req);
    env.host
        .set_approve(|_| Ok(session_row("built", "W1", "n")));
    env.set_control(ON);

    run_auto_approve(&*env.host, &env.ctx.ctl.config, &req, None).await;

    assert_eq!(env.host.approve_calls(), vec!["a4".to_string()]);
}
