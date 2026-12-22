use super::*;
use crate::agents::state::AgentRuntimeState;
use crate::db::Database;
use crate::mcp::summary::runner::was_triggered;
use crate::models::{Session, SessionStatus};
use std::sync::{Arc, Mutex};

fn ctx_with(id: &str, agent_id: &str, marker_path: &str) -> DaemonContext {
    ctx_with_marker(id, agent_id, Some(marker_path))
}

fn ctx_with_marker(id: &str, agent_id: &str, marker_path: Option<&str>) -> DaemonContext {
    let db = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
    let agents = AgentRuntimeState::bootstrap().unwrap();
    let s = Session {
        id: id.to_string(),
        name: id.to_string(),
        workspace_id: "ws1".into(),
        worktree_path: None,
        worktree_branch: None,
        merge_target: None,
        status: SessionStatus::Idle,
        created_at: 0,
        updated_at: 0,
        agent_id: agent_id.into(),
        agent_internal_session_id: None,
        agent_capabilities: Vec::new(),
        worktree_pending_delete: false,
        pinned_note_paths: Vec::new(),
        launch_options: None,
        env_shells: Vec::new(),
        active_clickup_task_id: None,
        pinned_clickup_task_ids: Vec::new(),
        active_linear_issue_id: None,
        pinned_linear_issue_ids: Vec::new(),
    };
    {
        let g = db.lock().unwrap();
        g.create_workspace("ws1", "ws", "/tmp/repo").unwrap();
        g.create_session(&s).unwrap();
        if let Some(path) = marker_path {
            g.set_session_transcript(id, path, now_secs()).unwrap();
        }
    }
    DaemonContext {
        ctl: crate::ctl::CtlRuntime::headless(),
        db,
        agents,
        delivery: Arc::new(crate::mcp::delivery::NoopDelivery),
        worktree_gate: Default::default(),
    }
}

const ROLLOUT: &str = "/t/rollout-2026-12-01T10-00-00-abc.jsonl";

#[test]
fn a_closed_codex_session_with_a_recent_marker_is_listed_as_not_live() {
    let ctx = ctx_with("codex-closed-listed", "codex", ROLLOUT);

    let listed = list_sessions(&ctx, None).unwrap();
    let found = listed
        .iter()
        .find(|d| d.session_id == "codex-closed-listed")
        .expect("closed codex session is listed");

    assert!(!found.is_live);
}

#[test]
fn a_closed_codex_session_is_returned_by_get_session() {
    let ctx = ctx_with("codex-closed-get", "codex", ROLLOUT);

    let d = get_session(&ctx, "codex-closed-get")
        .unwrap()
        .expect("descriptor returned");

    assert!(!d.is_live);
    assert!(d.summary.is_none());
}

#[test]
fn get_session_on_a_dirty_codex_session_starts_summary_generation() {
    let id = "codex-dirty-summary-trigger";
    let ctx = ctx_with(id, "codex", ROLLOUT);

    get_session(&ctx, id).unwrap();

    assert!(was_triggered(id));
}

#[test]
fn get_session_on_a_live_codex_session_without_a_marker_starts_no_generation() {
    let id = "codex-live-markerless-no-trigger";
    let ctx = ctx_with_marker(id, "codex", None);
    ctx.agents.mark_live(id, "pty-test-codex-markerless");

    let d = get_session(&ctx, id)
        .unwrap()
        .expect("live session resolves");

    assert!(d.is_live);
    assert!(!was_triggered(id));
}

#[test]
fn get_session_on_a_claude_code_session_still_spawns_summary_generation() {
    let id = "claude-summary-trigger-kept";
    let ctx = ctx_with(id, "claude-code", "/t/x.jsonl");

    get_session(&ctx, id).unwrap();

    assert!(was_triggered(id));
}
