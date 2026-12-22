use super::*;
use crate::config::AgentControlConfig;
use crate::ctl::fake_host::{TestEnv, session_row};
use crate::models::{LaunchOptions, PermissionPreset};

const ON: AgentControlConfig = AgentControlConfig {
    enabled: true,
    free_mode: false,
};

fn resume_request(id: &str) -> PendingWorktreeRequest {
    PendingWorktreeRequest {
        settings_cwd: None,
        id: id.into(),
        kind: RequestKind::Resume {
            target_session_id: "T".into(),
        },
        requesting_session: "R".into(),
        workspace_id: "W1".into(),
        repo_path: std::path::PathBuf::from("repo-w1"),
        branch_name: None,
        prompt: String::new(),
        agent: None,
        permission_preset: None,
        startup_command: None,
        allow_skip_in_cycle: false,
        launch_options: None,
        created_at: 0,
        timeout_secs: 60,
    }
}

fn setup(id: &str) -> TestEnv {
    let fx = TestEnv::new(ON);
    fx.ctx
        .worktree_gate
        .insert_auto_inflight(resume_request(id));
    fx.host.set_gate(fx.ctx.worktree_gate.clone());
    fx
}

#[tokio::test]
async fn an_unreadable_target_fails_closed_into_the_gate() {
    let fx = setup("c1");

    run_auto_approve_checked(
        &*fx.host,
        &fx.ctx.ctl.config,
        &fx.ctx.worktree_gate,
        "c1",
        &|_| Err(anyhow::anyhow!("unreadable")),
        None,
    )
    .await;

    assert!(fx.host.approve_calls().is_empty());
    assert!(fx.ctx.worktree_gate.get_auto_inflight("c1").is_none());
    assert_eq!(fx.ctx.worktree_gate.list_pending().len(), 1);
    assert_eq!(fx.host.emitted("worktree:request").len(), 1);
}

#[tokio::test]
async fn a_vanished_target_also_goes_to_the_gate() {
    let fx = setup("c2");

    run_auto_approve_checked(
        &*fx.host,
        &fx.ctx.ctl.config,
        &fx.ctx.worktree_gate,
        "c2",
        &|_| Ok(None),
        None,
    )
    .await;

    assert_eq!(fx.ctx.worktree_gate.list_pending().len(), 1);
}

#[tokio::test]
async fn a_target_whose_stored_options_escalate_fails_the_request_with_free_mode_off() {
    let fx = setup("c3");
    let mut target = session_row("T", "W1", "target");
    target.launch_options = Some(LaunchOptions {
        permission_preset: PermissionPreset::Bypass,
        ..Default::default()
    });

    run_auto_approve_checked(
        &*fx.host,
        &fx.ctx.ctl.config,
        &fx.ctx.worktree_gate,
        "c3",
        &|_| Ok(Some(target.clone())),
        None,
    )
    .await;

    assert!(fx.host.approve_calls().is_empty());
    assert!(matches!(
        fx.ctx.worktree_gate.status("c3"),
        WorktreeRequestState::Failed { .. }
    ));
}

#[tokio::test]
async fn a_benign_target_is_approved() {
    let fx = setup("c4");
    fx.host
        .set_approve(|_| Ok(session_row("T", "W1", "target")));

    run_auto_approve_checked(
        &*fx.host,
        &fx.ctx.ctl.config,
        &fx.ctx.worktree_gate,
        "c4",
        &|_| Ok(Some(session_row("T", "W1", "target"))),
        None,
    )
    .await;

    assert_eq!(fx.host.approve_calls(), vec!["c4".to_string()]);
}
