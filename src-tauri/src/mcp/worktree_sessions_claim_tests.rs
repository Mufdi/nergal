use super::*;
use crate::agents::claude_code::plan::PlanWatcher;
use crate::config::AgentControlConfig;
use crate::ctl::fake_host::TestEnv;
use crate::mcp::delivery::NoopDelivery;
use std::sync::Mutex;

fn auto_request(id: &str) -> PendingWorktreeRequest {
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

#[test]
fn an_auto_request_can_be_claimed_only_once_and_keeps_reporting_pending() {
    let gate = WorktreeGateState::default();
    gate.insert_auto_inflight(auto_request("a1"));

    let first = gate.claim_auto_inflight("a1");
    let second = gate.claim_auto_inflight("a1");

    assert!(first.is_some());
    assert!(second.is_none());
    assert!(matches!(gate.status("a1"), WorktreeRequestState::Pending));
}

#[test]
fn resolving_an_auto_request_clears_its_claim() {
    let gate = WorktreeGateState::default();
    gate.insert_auto_inflight(auto_request("a1"));
    gate.claim_auto_inflight("a1");

    gate.resolve("a1", WorktreeRequestState::Cancelled);

    assert!(gate.claim_auto_inflight("a1").is_none());
    assert!(matches!(gate.status("a1"), WorktreeRequestState::Cancelled));
}

#[test]
fn approving_an_auto_request_that_is_already_claimed_builds_nothing() {
    let env = TestEnv::new(AgentControlConfig {
        enabled: true,
        free_mode: false,
    });
    env.ctx
        .worktree_gate
        .insert_auto_inflight(auto_request("a1"));
    env.ctx.worktree_gate.claim_auto_inflight("a1");
    let pty = crate::pty::PtyManager::new();
    let watcher = Arc::new(Mutex::new(PlanWatcher::for_tests().unwrap()));

    let result = approve_worktree_core(
        ApproveDeps {
            gate: &env.ctx.worktree_gate,
            db: &env.ctx.db,
            agents: &env.ctx.agents,
            plan_watcher: &watcher,
            pty: &pty,
            delivery: &NoopDelivery,
            agent_worktrees: Default::default(),
            cross_session: Default::default(),
            resolve_agent: config_agent_resolver(Default::default()),
        },
        "a1",
        ApproveEdits::default(),
        false,
    );

    assert_eq!(result.unwrap_err(), "request is no longer pending");
    assert!(matches!(
        env.ctx.worktree_gate.status("a1"),
        WorktreeRequestState::Pending
    ));
}
