use crate::db::{CrossSessionMessage, Database, WorkspaceDeletion};
use crate::models::{Session, SessionStatus};

fn db() -> Database {
    let db = Database::open_in_memory().unwrap();
    db.create_workspace("w", "ws", "/repo").unwrap();
    db
}

fn seed_session(db: &Database, id: &str) {
    db.create_session(&Session {
        id: id.to_string(),
        name: id.to_string(),
        workspace_id: "w".to_string(),
        worktree_path: None,
        worktree_branch: None,
        merge_target: None,
        status: SessionStatus::Idle,
        created_at: 100,
        updated_at: 100,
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
    })
    .unwrap();
}

fn seed_thread(db: &Database, id: &str, participants: &[&str]) {
    let json = serde_json::to_string(participants).unwrap();
    db.conn
        .execute(
            "INSERT INTO cross_session_threads
               (id, originator_session, participants, status, max_hops, msg_count, deadline_at, created_at)
             VALUES (?1, ?2, ?3, 'active', 4, 1, NULL, 100)",
            rusqlite::params![id, participants[0], json],
        )
        .unwrap();
}

fn seed_message(db: &Database, id: &str, thread_id: &str) {
    db.insert_cross_session_message(&CrossSessionMessage {
        id: id.to_string(),
        thread_id: thread_id.to_string(),
        from_session: "x".into(),
        to_session: "y".into(),
        body: format!("body-{id}"),
        depth: 1,
        dedup_key: format!("dedup-{id}"),
        agent_consumed_at: None,
        human_seen_at: None,
        created_at: 120,
    })
    .unwrap();
}

fn message_count(db: &Database, thread_id: &str) -> i64 {
    db.conn
        .query_row(
            "SELECT COUNT(*) FROM cross_session_messages WHERE thread_id = ?1",
            [thread_id],
            |r| r.get(0),
        )
        .unwrap()
}

#[test]
fn a_failed_sweep_rolls_back_every_orphan_thread() {
    let db = db();
    seed_thread(&db, "t-orphan-1", &["gone-1", "gone-2"]);
    seed_thread(&db, "t-orphan-2", &["gone-3", "gone-4"]);
    seed_message(&db, "m1", "t-orphan-1");
    seed_message(&db, "m2", "t-orphan-2");
    db.conn
        .execute_batch(
            "CREATE TRIGGER block_second_orphan BEFORE DELETE ON cross_session_threads
             WHEN OLD.id = 't-orphan-2'
             BEGIN SELECT RAISE(ABORT, 'x'); END;",
        )
        .unwrap();

    let result = db.sweep_orphan_cross_session_threads();

    assert!(result.is_err());
    assert!(db.get_cross_session_thread("t-orphan-1").unwrap().is_some());
    assert!(db.get_cross_session_thread("t-orphan-2").unwrap().is_some());
    assert_eq!(message_count(&db, "t-orphan-1"), 1);
    assert_eq!(message_count(&db, "t-orphan-2"), 1);
}

#[test]
fn deleting_a_workspace_reports_its_session_ids_with_the_thread_ids() {
    let db = db();
    seed_session(&db, "a");
    seed_session(&db, "b");
    seed_thread(&db, "t-ac", &["a", "c"]);

    let WorkspaceDeletion {
        mut thread_ids,
        mut session_ids,
    } = db.delete_workspace("w").unwrap();

    thread_ids.sort();
    session_ids.sort();
    assert_eq!(thread_ids, vec!["t-ac".to_string()]);
    assert_eq!(session_ids, vec!["a".to_string(), "b".to_string()]);
}
