use super::*;
use crate::agents::state::AgentRuntimeState;
use crate::db::Database;
use crate::mcp::summary::runner::was_triggered;
use crate::models::{Session, SessionStatus};
use std::sync::{Arc, Mutex};

fn dirty_ctx(id: &str) -> DaemonContext {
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
        agent_id: "claude-code".into(),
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
        g.set_session_transcript(id, "/t/x.jsonl", now_secs())
            .unwrap();
    }
    DaemonContext {
        ctl: crate::ctl::CtlRuntime::headless(),
        db,
        agents,
        delivery: Arc::new(crate::mcp::delivery::NoopDelivery),
        worktree_gate: Default::default(),
    }
}

#[test]
fn whoami_on_a_dirty_session_does_not_trigger_summary_generation() {
    let id = "whoami-dirty-no-trigger";
    let ctx = dirty_ctx(id);
    let out = whoami(&ctx, Some(id));
    assert_eq!(out["identified"], true);
    assert_eq!(out["session"]["session_id"], id);
    assert!(out["session"]["summary"].is_null());
    assert!(
        !was_triggered(id),
        "whoami must not spawn summary generation"
    );
}

#[test]
fn get_session_on_a_dirty_session_triggers_summary_generation() {
    let id = "get-session-dirty-trigger";
    let ctx = dirty_ctx(id);
    assert!(get_session(&ctx, id).unwrap().is_some());
    assert!(was_triggered(id));
}
