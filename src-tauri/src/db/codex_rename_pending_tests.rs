use crate::db::Database;
use crate::models::{Session, SessionStatus};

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

fn db_with(sid: &str) -> Database {
    let db = Database::open_in_memory().unwrap();
    db.create_workspace("ws1", "ws", "repo").unwrap();
    db.create_session(&session(sid, "codex")).unwrap();
    db
}

#[test]
fn the_migration_adds_the_pending_rename_column_to_sessions() {
    let db = Database::open_in_memory().unwrap();
    let mut stmt = db.conn.prepare("PRAGMA table_info(sessions)").unwrap();
    let columns: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .unwrap()
        .map(|c| c.unwrap())
        .collect();
    assert!(
        columns.iter().any(|c| c == "codex_rename_pending"),
        "{columns:?}"
    );
}

#[test]
fn a_new_session_has_no_pending_rename() {
    let db = db_with("crp-new");
    assert!(!db.codex_rename_pending("crp-new").unwrap());
}

#[test]
fn marking_the_rename_pending_survives_a_reopen_of_the_row() {
    let db = db_with("crp-set");
    db.set_codex_rename_pending("crp-set", true).unwrap();
    assert!(db.codex_rename_pending("crp-set").unwrap());
    assert!(db.find_session("crp-set").unwrap().is_some());
}

#[test]
fn clearing_the_pending_rename_resets_the_flag() {
    let db = db_with("crp-clear");
    db.set_codex_rename_pending("crp-clear", true).unwrap();
    db.set_codex_rename_pending("crp-clear", false).unwrap();
    assert!(!db.codex_rename_pending("crp-clear").unwrap());
}

#[test]
fn the_flag_of_one_session_does_not_touch_another() {
    let db = db_with("crp-a");
    db.create_session(&session("crp-b", "codex")).unwrap();
    db.set_codex_rename_pending("crp-a", true).unwrap();
    assert!(!db.codex_rename_pending("crp-b").unwrap());
}

#[test]
fn a_plain_rename_leaves_the_flag_untouched() {
    let db = db_with("crp-keep");
    db.set_codex_rename_pending("crp-keep", true).unwrap();
    db.rename_session("crp-keep", "other").unwrap();
    assert!(db.codex_rename_pending("crp-keep").unwrap());
}
