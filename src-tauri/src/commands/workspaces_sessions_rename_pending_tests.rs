use super::*;
use crate::agents::state::AgentRuntimeState;
use crate::mcp::delivery::test_support::MockDelivery;
use crate::mcp::delivery::{clear_in_flight, drain_launch_rename};
use crate::models::{Session, SessionStatus};
use std::sync::Arc;

fn session(id: &str, agent: &str) -> Session {
    Session {
        id: id.to_string(),
        name: "old name".into(),
        workspace_id: "ws1".into(),
        worktree_path: None,
        worktree_branch: None,
        merge_target: None,
        status: SessionStatus::Idle,
        created_at: 0,
        updated_at: 0,
        agent_id: agent.into(),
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
    }
}

fn agents() -> AgentRuntimeState {
    AgentRuntimeState::bootstrap().unwrap()
}

fn db_with_session(sid: &str, agent_id: &str) -> SharedDb {
    let db = crate::db::Database::open_in_memory().unwrap();
    db.create_workspace("ws1", "ws", "repo").unwrap();
    db.create_session(&session(sid, agent_id)).unwrap();
    Arc::new(std::sync::Mutex::new(db))
}

fn flag(db: &SharedDb, sid: &str) -> bool {
    db.lock().unwrap().codex_rename_pending(sid).unwrap()
}

#[test]
fn renaming_a_codex_session_that_is_not_live_marks_the_rename_pending() {
    let (db, agents, mock) = (
        db_with_session("rp-dead", "codex"),
        agents(),
        MockDelivery::new(false),
    );

    rename_session_inner(&db, &mock, &agents, "rp-dead", "new name").unwrap();

    assert!(flag(&db, "rp-dead"));
    assert_eq!(mock.wake_calls(), 0);
}

#[test]
fn claude_code_sessions_never_set_the_flag() {
    let (db, agents, mock) = (
        db_with_session("rp-cc", "claude-code"),
        agents(),
        MockDelivery::new(false),
    );

    rename_session_inner(&db, &mock, &agents, "rp-cc", "new name").unwrap();

    assert!(!flag(&db, "rp-cc"));
}

#[test]
fn a_later_manual_rename_while_pending_keeps_it_pending_with_the_latest_name() {
    let (db, agents, mock) = (
        db_with_session("rp-twice", "codex"),
        agents(),
        MockDelivery::new(false),
    );

    rename_session_inner(&db, &mock, &agents, "rp-twice", "first").unwrap();
    rename_session_inner(&db, &mock, &agents, "rp-twice", "second").unwrap();

    assert!(flag(&db, "rp-twice"));
    agents.mark_live("rp-twice", "pty-9");
    agents.arm_launch_rename("rp-twice", "pty-9");
    agents.note_launch_stop("rp-twice");
    assert_eq!(drain_launch_rename(&db, &mock, &agents, "rp-twice"), 1);
    assert_eq!(mock.last_note(), Some("/rename second".to_string()));
    mock.settle(true);
    clear_in_flight("rp-twice");
}

#[test]
fn a_blocked_rename_of_a_live_codex_session_is_also_pending_in_the_database() {
    let (db, agents, mock) = (
        db_with_session("rp-blocked", "codex"),
        agents(),
        MockDelivery::new(false),
    );
    agents.mark_live("rp-blocked", "pty-1");
    mock.set_draft_clean(false);

    rename_session_inner(&db, &mock, &agents, "rp-blocked", "later").unwrap();

    assert!(flag(&db, "rp-blocked"));
    assert_eq!(mock.wake_calls(), 0);
}

#[test]
fn a_delivered_rename_of_a_live_codex_session_leaves_nothing_pending() {
    let (db, agents, mock) = (
        db_with_session("rp-live", "codex"),
        agents(),
        MockDelivery::new(false),
    );
    agents.mark_live("rp-live", "pty-1");

    rename_session_inner(&db, &mock, &agents, "rp-live", "now").unwrap();
    assert_eq!(mock.wake_calls(), 1);
    mock.settle(true);

    assert!(!flag(&db, "rp-live"));
    clear_in_flight("rp-live");
}

#[test]
fn a_manual_rename_removes_the_pending_rename() {
    let (db, agents, mock) = (
        db_with_session("rp-clears", "codex"),
        agents(),
        MockDelivery::new(false),
    );
    db.lock()
        .unwrap()
        .set_codex_rename_pending("rp-clears", true)
        .unwrap();
    agents.mark_live("rp-clears", "pty-1");
    agents.arm_launch_rename("rp-clears", "pty-1");

    rename_session_inner(&db, &mock, &agents, "rp-clears", "now").unwrap();
    mock.settle(true);

    assert!(!flag(&db, "rp-clears"));
    assert!(!agents.launch_renames.contains_key("rp-clears"));
    clear_in_flight("rp-clears");
}
