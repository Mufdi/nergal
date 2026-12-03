use super::test_support::MockDelivery;
use super::*;
use crate::agents::state::AgentRuntimeState;
use crate::models::{Session, SessionStatus};
use std::sync::Arc;

fn db_pending(sid: &str, name: &str) -> SharedDb {
    let db = crate::db::Database::open_in_memory().unwrap();
    db.create_workspace("ws1", "ws", "repo").unwrap();
    let s = Session {
        id: sid.to_string(),
        name: name.to_string(),
        workspace_id: "ws1".into(),
        worktree_path: None,
        worktree_branch: None,
        merge_target: None,
        status: SessionStatus::Idle,
        created_at: 0,
        updated_at: 0,
        agent_id: "codex".into(),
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
    db.create_session(&s).unwrap();
    db.set_codex_rename_pending(sid, true).unwrap();
    Arc::new(std::sync::Mutex::new(db))
}

#[test]
fn a_name_that_cleans_to_nothing_clears_the_pending_flag() {
    let agents = AgentRuntimeState::bootstrap().unwrap();
    let mock = MockDelivery::new(false);
    let db = db_pending("rr-default", crate::agents::DEFAULT_SESSION_NAME);
    agents.mark_live("rr-default", "pty-1");
    agents.arm_launch_rename("rr-default", "pty-1");
    agents.note_launch_stop("rr-default");

    assert_eq!(drain_launch_rename(&db, &mock, &agents, "rr-default"), 0);

    assert!(
        !db.lock()
            .unwrap()
            .codex_rename_pending("rr-default")
            .unwrap()
    );
}
