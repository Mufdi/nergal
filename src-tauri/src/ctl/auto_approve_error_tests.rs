use super::*;
use crate::config::AgentControlConfig;
use crate::ctl::fake_host::TestEnv;

const ON: AgentControlConfig = AgentControlConfig {
    enabled: true,
    free_mode: false,
};

fn request(id: &str) -> PendingWorktreeRequest {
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
        startup_command: None,
        allow_skip_in_cycle: false,
        launch_options: None,
        created_at: 0,
        timeout_secs: 60,
    }
}

#[tokio::test]
async fn an_approval_error_that_resolved_nothing_still_ends_the_request() {
    let env = TestEnv::new(ON);
    let req = request("e1");
    env.ctx.worktree_gate.insert_auto_inflight(req.clone());
    env.host.set_gate(env.ctx.worktree_gate.clone());
    env.host
        .set_approve(|_| Err("approval task failed: boom".into()));

    run_auto_approve(&*env.host, &env.ctx.ctl.config, &req, None).await;

    let WorktreeRequestState::Failed { reason } = env.ctx.worktree_gate.status("e1") else {
        panic!("the request must end failed");
    };
    assert_eq!(reason, "approval task failed: boom");
}

#[tokio::test]
async fn the_activity_label_is_the_session_name_not_its_id() {
    let env = TestEnv::new(ON);
    let req = request("e2");
    env.ctx.worktree_gate.insert_auto_inflight(req.clone());
    env.host.set_gate(env.ctx.worktree_gate.clone());
    env.host.set_approve(|_| Err("nope".into()));
    run_auto_approve(&*env.host, &env.ctx.ctl.config, &req, None).await;
    let entry = env.host.activities().remove(0);

    let named = name_caller(entry, &|id| (id == "R").then(|| "api-fix".to_string()));

    assert_eq!(named.caller_label, "api-fix");
    assert_eq!(named.caller_session_id.as_deref(), Some("R"));
}

#[tokio::test]
async fn losing_the_claim_resolves_nothing_and_leaves_the_winner_to_report() {
    let env = TestEnv::new(ON);
    let req = request("e3");
    env.ctx.worktree_gate.insert_auto_inflight(req.clone());
    env.host.set_gate(env.ctx.worktree_gate.clone());
    env.host
        .set_approve(|_| Err(crate::mcp::worktree_sessions::NO_LONGER_PENDING.into()));

    run_auto_approve(&*env.host, &env.ctx.ctl.config, &req, None).await;

    assert!(matches!(
        env.ctx.worktree_gate.status("e3"),
        WorktreeRequestState::Pending
    ));
}
