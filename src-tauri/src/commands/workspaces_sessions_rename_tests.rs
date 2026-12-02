use super::*;
use crate::agents::state::AgentRuntimeState;
use crate::mcp::delivery::test_support::MockDelivery;
use crate::mcp::delivery::{clear_in_flight, drain_launch_rename};
use crate::models::{Session, SessionStatus};
use std::sync::Arc;

fn agents() -> AgentRuntimeState {
    AgentRuntimeState::bootstrap().unwrap()
}

fn db_with_session(sid: &str, agent_id: &str) -> SharedDb {
    let db = crate::db::Database::open_in_memory().unwrap();
    db.create_workspace("ws1", "ws", "repo").unwrap();
    db.create_session(&Session {
        id: sid.to_string(),
        name: "old name".into(),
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
    })
    .unwrap();
    Arc::new(std::sync::Mutex::new(db))
}

fn stored_name(db: &SharedDb, sid: &str) -> String {
    db.lock().unwrap().find_session(sid).unwrap().unwrap().name
}

#[test]
fn renaming_a_claude_session_stores_the_name_disarms_the_entry_and_sends_nothing() {
    let (db, agents, mock) = (
        db_with_session("rn-cc", "claude-code"),
        agents(),
        MockDelivery::new(false),
    );
    agents.mark_live("rn-cc", "pty-1");
    agents.arm_launch_rename("rn-cc", "pty-1");
    assert!(agents.launch_renames.contains_key("rn-cc"));

    rename_session_inner(&db, &mock, &agents, "rn-cc", "new name").unwrap();

    assert_eq!(stored_name(&db, "rn-cc"), "new name");
    assert!(!agents.launch_renames.contains_key("rn-cc"));
    assert_eq!(mock.wake_calls(), 0);
}

#[test]
fn renaming_a_live_idle_codex_session_pastes_the_rename_through_the_delivery_path() {
    let (db, agents, mock) = (
        db_with_session("rn-codex", "codex"),
        agents(),
        MockDelivery::new(false),
    );
    agents.mark_live("rn-codex", "pty-1");

    rename_session_inner(&db, &mock, &agents, "rn-codex", "new name").unwrap();

    assert_eq!(stored_name(&db, "rn-codex"), "new name");
    assert_eq!(mock.wake_calls(), 1);
    assert_eq!(mock.last_note(), Some("/rename new name".to_string()));
    assert!(!agents.launch_renames.contains_key("rn-codex"));
    mock.settle(true);
}

#[test]
fn a_blocked_codex_rename_rearms_one_completed_entry_that_replaces_the_launch_one() {
    let (db, agents, mock) = (
        db_with_session("rn-blocked", "codex"),
        agents(),
        MockDelivery::new(false),
    );
    agents.mark_live("rn-blocked", "pty-1");
    agents.arm_launch_rename("rn-blocked", "pty-1");
    mock.set_draft_clean(false);

    rename_session_inner(&db, &mock, &agents, "rn-blocked", "new name").unwrap();

    assert_eq!(stored_name(&db, "rn-blocked"), "new name");
    assert_eq!(mock.wake_calls(), 0);
    assert!(
        agents.launch_rename_eligible("rn-blocked"),
        "re-armed as already completed"
    );

    mock.set_draft_clean(true);
    agents.note_launch_stop("rn-blocked");
    assert_eq!(drain_launch_rename(&db, &mock, &agents, "rn-blocked"), 1);
    assert_eq!(mock.last_note(), Some("/rename new name".to_string()));
    mock.settle(true);
    clear_in_flight("rn-blocked");
}
