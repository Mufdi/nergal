use std::sync::{Arc, Mutex};

use super::live_identifiers;
use crate::db::Database;

fn insert_issue(db: &Database, id: &str, identifier: Option<&str>, stale: i64) {
    db.conn()
        .execute(
            "INSERT INTO linear_issues (id, identifier, team_id, title, stale) VALUES (?1, ?2, 't1', 'x', ?3)",
            rusqlite::params![id, identifier, stale],
        )
        .unwrap();
}

#[test]
fn stale_rows_are_excluded_and_live_rows_included() {
    let db = Database::open_in_memory().unwrap();
    db.conn()
        .execute(
            "INSERT INTO linear_teams (id, name, key, synced_at) VALUES ('t1', 'Team', 'FRI', 0)",
            [],
        )
        .unwrap();
    insert_issue(&db, "a", Some("FRI-1"), 0);
    insert_issue(&db, "b", Some("FRI-2"), 1);
    insert_issue(&db, "c", None, 0);
    let shared = Arc::new(Mutex::new(db));

    let live = live_identifiers(&shared).unwrap();

    assert!(live.contains("FRI-1"));
    assert!(!live.contains("FRI-2"));
    assert_eq!(live.len(), 1);
}
