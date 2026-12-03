use super::*;

fn layout(panes: &[&str], focused_index: usize, tabs: &[&str]) -> SessionLayout {
    SessionLayout {
        version: 1,
        panes: panes.iter().map(|s| s.to_string()).collect(),
        focused_index,
        tabs: tabs.iter().map(|s| s.to_string()).collect(),
    }
}

fn row_count(db: &Database) -> i64 {
    db.conn
        .query_row("SELECT COUNT(*) FROM session_layout", [], |r| r.get(0))
        .unwrap_or(-1)
}

#[test]
fn migration_034_is_registered_and_applied() {
    let db = Database::open_in_memory().unwrap();
    let version: i64 = db
        .conn
        .query_row("SELECT MAX(version) FROM schema_version", [], |r| r.get(0))
        .unwrap();
    assert!(version >= 34, "{version}");
    let table: i64 = db
        .conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='session_layout'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(table, 1);
}

#[test]
fn first_start_has_no_saved_layout() {
    let db = Database::open_in_memory().unwrap();
    assert_eq!(db.get_session_layout().unwrap(), None);
}

#[test]
fn a_save_round_trips() {
    let db = Database::open_in_memory().unwrap();
    let saved = layout(&["s1", "s2"], 1, &["s1", "s2", "s3"]);
    db.set_session_layout(&saved).unwrap();
    assert_eq!(db.get_session_layout().unwrap(), Some(saved));
}

#[test]
fn a_save_replaces_the_row() {
    let db = Database::open_in_memory().unwrap();
    db.set_session_layout(&layout(&[], 0, &["s1"])).unwrap();
    db.set_session_layout(&layout(&[], 0, &["s2", "s3"]))
        .unwrap();
    assert_eq!(row_count(&db), 1);
    let read = db.get_session_layout().unwrap();
    assert_eq!(
        read.map(|l| l.tabs),
        Some(vec!["s2".to_string(), "s3".to_string()])
    );
}

#[test]
fn a_corrupt_row_reads_as_no_layout() {
    let db = Database::open_in_memory().unwrap();
    db.set_session_layout(&layout(&[], 0, &["s1"])).unwrap();
    let changed = db
        .conn
        .execute(
            "UPDATE session_layout SET layout = '{not json' WHERE id = 1",
            [],
        )
        .unwrap_or(0);
    assert_eq!(changed, 1);
    assert_eq!(db.get_session_layout().unwrap(), None);
}

#[test]
fn an_invalid_layout_is_rejected_and_the_row_kept() {
    let db = Database::open_in_memory().unwrap();
    let original = layout(&[], 0, &["s1"]);
    db.set_session_layout(&original).unwrap();

    let mut wrong_version = layout(&[], 0, &["s9"]);
    wrong_version.version = 2;
    assert!(db.set_session_layout(&wrong_version).is_err());

    let many: Vec<String> = (0..17).map(|i| format!("p{i}")).collect();
    let too_many = SessionLayout {
        version: 1,
        panes: many,
        focused_index: 0,
        tabs: vec!["s9".to_string()],
    };
    assert!(db.set_session_layout(&too_many).is_err());

    assert_eq!(db.get_session_layout().unwrap(), Some(original));
}

#[test]
fn a_duplicate_pane_session_is_rejected_and_the_row_kept() {
    let db = Database::open_in_memory().unwrap();
    let original = layout(&[], 0, &["s1"]);
    db.set_session_layout(&original).unwrap();
    assert!(
        db.set_session_layout(&layout(&["s2", "s2"], 0, &["s9"]))
            .is_err()
    );
    assert_eq!(db.get_session_layout().unwrap(), Some(original));
}

#[test]
fn validate_enforces_every_shape_rule() {
    assert!(layout(&["s1", "s2"], 1, &["s1"]).validate().is_ok());
    assert!(layout(&[], 0, &[]).validate().is_ok());

    assert!(layout(&["s1"], 1, &[]).validate().is_err());
    assert!(layout(&[], 1, &[]).validate().is_err());
    assert!(layout(&["s1", "s1"], 0, &[]).validate().is_err());

    let mut v2 = layout(&[], 0, &[]);
    v2.version = 2;
    assert!(v2.validate().is_err());

    let tabs: Vec<String> = (0..501).map(|i| format!("t{i}")).collect();
    let big_tabs = SessionLayout {
        version: 1,
        panes: vec![],
        focused_index: 0,
        tabs,
    };
    assert!(big_tabs.validate().is_err());
}
