use crate::db::{CrossSessionMessage, Database};
use crate::models::{Session, SessionStatus};

fn db() -> Database {
    let db = Database::open_in_memory().unwrap();
    db.create_workspace("w", "ws", "/repo").unwrap();
    db
}

fn seed_session(db: &Database, workspace: &str, id: &str) {
    db.create_session(&Session {
        id: id.to_string(),
        name: id.to_string(),
        workspace_id: workspace.to_string(),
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

fn seed_thread_raw(db: &Database, id: &str, originator: &str, participants_json: &str) {
    db.conn
        .execute(
            "INSERT INTO cross_session_threads
               (id, originator_session, participants, status, max_hops, msg_count, deadline_at, created_at)
             VALUES (?1, ?2, ?3, 'active', 4, 1, NULL, 100)",
            rusqlite::params![id, originator, participants_json],
        )
        .unwrap();
}

fn seed_thread(db: &Database, id: &str, participants: &[&str]) {
    let json = serde_json::to_string(participants).unwrap();
    seed_thread_raw(db, id, participants[0], &json);
}

fn seed_message(db: &Database, id: &str, thread_id: &str, from: &str, to: &str, consumed: bool) {
    db.insert_cross_session_message(&CrossSessionMessage {
        id: id.to_string(),
        thread_id: thread_id.to_string(),
        from_session: from.into(),
        to_session: to.into(),
        body: format!("body-{id}"),
        depth: 1,
        dedup_key: format!("dedup-{id}"),
        agent_consumed_at: consumed.then_some(150),
        human_seen_at: None,
        created_at: 120,
    })
    .unwrap();
}

fn thread_exists(db: &Database, id: &str) -> bool {
    db.get_cross_session_thread(id).unwrap().is_some()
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

fn sorted(mut ids: Vec<String>) -> Vec<String> {
    ids.sort();
    ids
}

#[test]
fn deleting_a_session_deletes_its_threads_for_both_sides() {
    let db = db();
    seed_session(&db, "w", "a");
    seed_session(&db, "w", "b");
    seed_session(&db, "w", "c");
    seed_thread(&db, "t-ab", &["a", "b"]);
    seed_thread(&db, "t-ba", &["b", "a"]);
    seed_thread(&db, "t-bc", &["b", "c"]);
    seed_message(&db, "m1", "t-ab", "a", "b", false);
    seed_message(&db, "m2", "t-ba", "b", "a", false);
    seed_message(&db, "m3", "t-bc", "b", "c", false);

    let deleted = db.delete_session("a").unwrap();

    assert_eq!(
        sorted(deleted),
        vec!["t-ab".to_string(), "t-ba".to_string()]
    );
    assert!(!thread_exists(&db, "t-ab"));
    assert!(!thread_exists(&db, "t-ba"));
    assert_eq!(message_count(&db, "t-ab"), 0);
    assert_eq!(message_count(&db, "t-ba"), 0);
    assert!(thread_exists(&db, "t-bc"));
    assert_eq!(message_count(&db, "t-bc"), 1);
}

#[test]
fn deleting_a_session_removes_a_thread_where_it_is_only_a_participant() {
    let db = db();
    seed_session(&db, "w", "a");
    seed_session(&db, "w", "b");
    seed_session(&db, "w", "c");
    seed_thread(&db, "t-group", &["b", "c", "a"]);

    let deleted = db.delete_session("a").unwrap();

    assert_eq!(deleted, vec!["t-group".to_string()]);
    assert!(!thread_exists(&db, "t-group"));
}

#[test]
fn deleting_a_session_without_threads_returns_empty() {
    let db = db();
    seed_session(&db, "w", "a");

    assert!(db.delete_session("a").unwrap().is_empty());
}

#[test]
fn deleting_a_session_does_not_match_a_longer_id_that_contains_it() {
    let db = db();
    seed_session(&db, "w", "a");
    seed_session(&db, "w", "ab");
    seed_thread(&db, "t-ab", &["ab", "x"]);

    let deleted = db.delete_session("a").unwrap();

    assert!(deleted.is_empty());
    assert!(thread_exists(&db, "t-ab"));
}

#[test]
fn deleting_a_workspace_deletes_threads_of_its_sessions_and_the_sessions() {
    let db = db();
    db.create_workspace("w2", "other", "/repo2").unwrap();
    seed_session(&db, "w", "a");
    seed_session(&db, "w", "b");
    seed_session(&db, "w2", "z");
    seed_thread(&db, "t-ab", &["a", "b"]);
    seed_thread(&db, "t-az", &["a", "z"]);
    seed_thread(&db, "t-zq", &["z", "q"]);
    seed_message(&db, "m1", "t-ab", "a", "b", false);
    seed_message(&db, "m2", "t-az", "a", "z", false);

    let deleted = db.delete_workspace("w").unwrap().thread_ids;

    assert_eq!(
        sorted(deleted),
        vec!["t-ab".to_string(), "t-az".to_string()]
    );
    assert!(!thread_exists(&db, "t-ab"));
    assert!(!thread_exists(&db, "t-az"));
    assert_eq!(message_count(&db, "t-az"), 0);
    assert!(thread_exists(&db, "t-zq"));
    let remaining: i64 = db
        .conn
        .query_row(
            "SELECT COUNT(*) FROM sessions WHERE workspace_id = 'w'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(remaining, 0);
}

#[test]
fn a_failed_session_deletion_keeps_the_thread_and_its_messages() {
    let db = db();
    seed_session(&db, "w", "a");
    seed_session(&db, "w", "b");
    seed_thread(&db, "t-ab", &["a", "b"]);
    seed_message(&db, "m1", "t-ab", "a", "b", false);
    db.conn
        .execute_batch(
            "CREATE TRIGGER block_session_delete BEFORE DELETE ON sessions
             BEGIN SELECT RAISE(ABORT, 'x'); END;",
        )
        .unwrap();

    let result = db.delete_session("a");

    assert!(result.is_err());
    assert!(thread_exists(&db, "t-ab"));
    assert_eq!(message_count(&db, "t-ab"), 1);
}

#[test]
fn a_failed_workspace_deletion_keeps_the_threads_and_their_messages() {
    let db = db();
    seed_session(&db, "w", "a");
    seed_thread(&db, "t-ab", &["a", "b"]);
    seed_message(&db, "m1", "t-ab", "a", "b", false);
    db.conn
        .execute_batch(
            "CREATE TRIGGER block_session_delete BEFORE DELETE ON sessions
             BEGIN SELECT RAISE(ABORT, 'x'); END;",
        )
        .unwrap();

    let result = db.delete_workspace("w");

    assert!(result.is_err());
    assert!(thread_exists(&db, "t-ab"));
    assert_eq!(message_count(&db, "t-ab"), 1);
}

#[test]
fn closing_a_session_keeps_its_threads() {
    let db = db();
    seed_session(&db, "w", "a");
    seed_session(&db, "w", "b");
    seed_thread(&db, "t-ab", &["a", "b"]);
    seed_message(&db, "m1", "t-ab", "a", "b", false);

    db.update_session_status("a", "completed").unwrap();

    assert!(thread_exists(&db, "t-ab"));
    assert_eq!(message_count(&db, "t-ab"), 1);
}

#[test]
fn requeue_of_deleted_message_ids_updates_nothing() {
    let db = db();
    seed_session(&db, "w", "a");
    seed_session(&db, "w", "b");
    seed_thread(&db, "t-ab", &["a", "b"]);
    seed_message(&db, "m1", "t-ab", "a", "b", true);
    db.delete_session("a").unwrap();

    let n = db
        .requeue_cross_session_messages(&["m1".to_string()])
        .unwrap();

    assert_eq!(n, 0);
}

#[test]
fn startup_sweep_removes_a_thread_whose_participant_has_no_session() {
    let db = db();
    seed_session(&db, "w", "a");
    seed_session(&db, "w", "b");
    seed_thread(&db, "t-healthy", &["a", "b"]);
    seed_thread(&db, "t-orphan", &["a", "gone"]);
    seed_message(&db, "m1", "t-healthy", "a", "b", false);
    seed_message(&db, "m2", "t-orphan", "a", "gone", false);

    let swept = db.sweep_orphan_cross_session_threads().unwrap();

    assert_eq!(swept, vec!["t-orphan".to_string()]);
    assert!(!thread_exists(&db, "t-orphan"));
    assert_eq!(message_count(&db, "t-orphan"), 0);
    assert!(thread_exists(&db, "t-healthy"));
    assert_eq!(message_count(&db, "t-healthy"), 1);
}

#[test]
fn a_second_sweep_deletes_nothing() {
    let db = db();
    seed_session(&db, "w", "a");
    seed_thread(&db, "t-orphan", &["a", "gone"]);

    assert_eq!(db.sweep_orphan_cross_session_threads().unwrap().len(), 1);

    assert!(db.sweep_orphan_cross_session_threads().unwrap().is_empty());
}

#[test]
fn a_thread_with_no_readable_participants_is_swept() {
    let db = db();
    seed_session(&db, "w", "a");
    seed_thread_raw(&db, "t-empty", "a", "[]");
    seed_thread_raw(&db, "t-garbage", "a", "not json");

    let swept = db.sweep_orphan_cross_session_threads().unwrap();

    assert_eq!(
        sorted(swept),
        vec!["t-empty".to_string(), "t-garbage".to_string()]
    );
    assert!(!thread_exists(&db, "t-empty"));
    assert!(!thread_exists(&db, "t-garbage"));
}
