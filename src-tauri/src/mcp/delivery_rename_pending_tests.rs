use super::test_support::MockDelivery;
use super::*;
use crate::agents::state::AgentRuntimeState;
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

fn db_pending(sid: &str, name: &str, pending: bool) -> SharedDb {
    let db = crate::db::Database::open_in_memory().unwrap();
    db.create_workspace("ws1", "ws", "repo").unwrap();
    let mut s = session(sid, "codex");
    s.name = name.to_string();
    db.create_session(&s).unwrap();
    db.rename_session(sid, name).unwrap();
    db.set_codex_rename_pending(sid, pending).unwrap();
    Arc::new(std::sync::Mutex::new(db))
}

fn flag(db: &SharedDb, sid: &str) -> bool {
    db.lock().unwrap().codex_rename_pending(sid).unwrap()
}

fn armed_after_first_stop(agents: &AgentRuntimeState, sid: &str) {
    agents.mark_live(sid, "pty-1");
    agents.arm_launch_rename(sid, "pty-1");
    agents.note_launch_stop(sid);
}

#[test]
fn a_confirmed_delivery_clears_the_pending_flag() {
    let (db, agents, mock) = (
        db_pending("rp-ok", "later", true),
        agents(),
        MockDelivery::new(false),
    );
    armed_after_first_stop(&agents, "rp-ok");

    assert_eq!(drain_launch_rename(&db, &mock, &agents, "rp-ok"), 1);
    assert_eq!(mock.last_note(), Some("/rename later".to_string()));
    assert!(flag(&db, "rp-ok"), "still pending until the submit settles");
    mock.settle(true);

    assert!(!flag(&db, "rp-ok"));
}

#[test]
fn a_failed_submit_keeps_the_pending_flag() {
    let (db, agents, mock) = (
        db_pending("rp-fail", "later", true),
        agents(),
        MockDelivery::new(false),
    );
    armed_after_first_stop(&agents, "rp-fail");

    assert_eq!(drain_launch_rename(&db, &mock, &agents, "rp-fail"), 1);
    mock.settle(false);

    assert!(flag(&db, "rp-fail"));
}

#[test]
fn a_blocked_delivery_keeps_the_pending_flag() {
    let (db, agents, mock) = (
        db_pending("rp-blocked", "later", true),
        agents(),
        MockDelivery::new(false),
    );
    armed_after_first_stop(&agents, "rp-blocked");
    mock.set_draft_clean(false);

    assert_eq!(drain_launch_rename(&db, &mock, &agents, "rp-blocked"), 0);

    assert!(flag(&db, "rp-blocked"));
}

#[test]
fn tearing_down_the_launch_entry_keeps_the_pending_flag() {
    let (db, agents) = (db_pending("rp-kill", "later", true), agents());
    armed_after_first_stop(&agents, "rp-kill");

    agents.disarm_launch_rename("rp-kill");

    assert!(flag(&db, "rp-kill"));
}

#[test]
fn a_manual_rename_armed_during_the_settle_keeps_the_flag() {
    let (db, agents, mock) = (
        db_pending("rp-newer", "first", true),
        agents(),
        MockDelivery::new(false),
    );
    armed_after_first_stop(&agents, "rp-newer");
    assert_eq!(drain_launch_rename(&db, &mock, &agents, "rp-newer"), 1);

    agents.arm_launch_rename("rp-newer", "pty-1");
    mock.settle(true);

    assert!(agents.launch_renames.contains_key("rp-newer"));
    assert!(flag(&db, "rp-newer"), "the newer rename is still pending");
}

#[test]
fn the_delivered_name_is_the_latest_stored_one() {
    let (db, agents, mock) = (
        db_pending("rp-latest", "first", true),
        agents(),
        MockDelivery::new(false),
    );
    db.lock()
        .unwrap()
        .rename_session("rp-latest", "second")
        .unwrap();
    armed_after_first_stop(&agents, "rp-latest");

    assert_eq!(drain_launch_rename(&db, &mock, &agents, "rp-latest"), 1);

    assert_eq!(mock.last_note(), Some("/rename second".to_string()));
    mock.settle(true);
    assert!(!flag(&db, "rp-latest"));
}

#[test]
fn a_failed_submit_a_blocked_drain_or_a_teardown_keeps_the_pending_flag() {
    let agents = agents();

    let (db, mock) = (
        db_pending("rp-all-fail", "later", true),
        MockDelivery::new(false),
    );
    armed_after_first_stop(&agents, "rp-all-fail");
    assert_eq!(drain_launch_rename(&db, &mock, &agents, "rp-all-fail"), 1);
    mock.settle(false);
    assert!(flag(&db, "rp-all-fail"), "failed submit");

    let (db, mock) = (
        db_pending("rp-all-block", "later", true),
        MockDelivery::new(false),
    );
    armed_after_first_stop(&agents, "rp-all-block");
    mock.set_draft_clean(false);
    assert_eq!(drain_launch_rename(&db, &mock, &agents, "rp-all-block"), 0);
    assert!(flag(&db, "rp-all-block"), "blocked drain");

    let db = db_pending("rp-all-kill", "later", true);
    armed_after_first_stop(&agents, "rp-all-kill");
    agents.disarm_launch_rename("rp-all-kill");
    assert!(flag(&db, "rp-all-kill"), "teardown");
}
