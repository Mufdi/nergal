use std::sync::{Arc, Mutex};

use super::*;
use crate::agents::claude_code::plan::PlanWatcher;
use crate::ctl::fake_host::{init_git_repo, session_row};
use crate::db::Database;

fn ctx() -> DaemonContext {
    DaemonContext {
        ctl: crate::ctl::CtlRuntime::headless(),
        db: Arc::new(Mutex::new(Database::open_in_memory().unwrap())),
        agents: AgentRuntimeState::bootstrap().unwrap(),
        delivery: Arc::new(crate::mcp::delivery::NoopDelivery),
        worktree_gate: Default::default(),
    }
}

fn seeded() -> (tempfile::TempDir, DaemonContext) {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().join("w1");
    init_git_repo(&repo);
    let ctx = ctx();
    {
        let db = ctx.db.lock().unwrap();
        db.create_workspace("w1", "w1", &repo.to_string_lossy())
            .unwrap();
        db.create_session(&session_row("s1", "w1", "s1")).unwrap();
    }
    (dir, ctx)
}

fn archive(ctx: &DaemonContext) {
    ctx.db
        .lock()
        .unwrap()
        .set_workspace_archived("w1", true)
        .unwrap();
}

fn enabled() -> AgentWorktreesConfig {
    AgentWorktreesConfig {
        enabled: true,
        ..Default::default()
    }
}

fn resume(ctx: &DaemonContext, session: &str) -> Value {
    request_session_resume(
        ctx,
        &enabled(),
        &AgentControlConfig::default(),
        "requester",
        session,
        None,
        false,
    )
}

fn create(ctx: &DaemonContext) -> Value {
    create_worktree_session(
        ctx,
        &enabled(),
        &AgentControlConfig::default(),
        "requester",
        "w1",
        "do the thing",
        Some("feature"),
        None,
        None,
    )
}

#[test]
fn a_resume_request_for_an_archived_session_is_refused() {
    let (_dir, ctx) = seeded();
    archive(&ctx);

    let answer = resume(&ctx, "s1");

    assert_eq!(answer["status"], "unknown_session", "{answer}");
    assert_eq!(answer, resume(&ctx, "nope"));
    assert!(ctx.worktree_gate.list_pending().is_empty());
}

#[test]
fn a_worktree_request_for_an_archived_workspace_is_refused() {
    let (_dir, ctx) = seeded();
    archive(&ctx);

    let answer = create(&ctx);

    assert_eq!(answer["status"], "invalid_workspace", "{answer}");
    assert_eq!(answer["message"], "no active workspace with that id");
    assert!(ctx.worktree_gate.list_pending().is_empty());
}

#[test]
fn a_request_made_before_the_archive_cannot_be_approved() {
    let (dir, ctx) = seeded();
    assert_eq!(create(&ctx)["status"], "pending");
    assert_eq!(resume(&ctx, "s1")["status"], "pending");
    let pending = ctx.worktree_gate.list_pending();
    let creating = pending
        .iter()
        .find(|r| matches!(r.kind, RequestKind::Create))
        .unwrap();
    let resuming = pending
        .iter()
        .find(|r| matches!(r.kind, RequestKind::Resume { .. }))
        .unwrap();
    archive(&ctx);
    let watcher = Arc::new(Mutex::new(PlanWatcher::for_tests().unwrap()));

    let created = build_worktree_session(
        creating,
        None,
        None,
        None,
        None,
        &ctx.db,
        &ctx.agents,
        &watcher,
        BuildStamp::next(),
        &|_| crate::agents::AgentId::claude_code(),
    )
    .map(|(session, _)| session.id);
    let resumed = resume_session_core(
        resuming,
        "s1",
        None,
        &crate::config::CrossSessionConfig::default(),
        &ctx.db,
        &ctx.agents,
        &watcher,
    )
    .map(|(session, _)| session.id);

    assert_eq!(created, Err("workspace not found".to_string()));
    assert!(!dir.path().join("w1/.worktrees").exists());
    assert_eq!(resumed, Err("session no longer exists".to_string()));
}
