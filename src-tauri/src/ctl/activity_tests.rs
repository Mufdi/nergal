use super::*;
use crate::ctl::fake_host::FakeHost;
use crate::db::Database;
use serde_json::json;
use std::sync::{Arc, Mutex};

fn entry(command: &str) -> ActivityEntry {
    ActivityEntry {
        id: 0,
        ts_ms: 1_700_000_000_000,
        transport: "cli".into(),
        caller_kind: "external".into(),
        caller_session_id: None,
        caller_label: "external: zsh (pid 4242)".into(),
        command: command.into(),
        args_summary: "{}".into(),
        destructive: false,
        confirmation: "not_needed".into(),
        outcome: "ok".into(),
        error_reason: None,
        duration_ms: 4,
    }
}

fn db() -> SharedDb {
    Arc::new(Mutex::new(Database::open_in_memory().unwrap()))
}

#[test]
fn recording_inserts_one_row_and_emits_one_event_with_the_same_id() {
    let db = db();
    let host = FakeHost::new();

    let id = record(&db, &*host, entry("session.list")).expect("the row is inserted");

    let rows = db.lock().unwrap().list_agent_activity(10, None).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, id);
    let events = host.emitted("ctl:activity");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["id"], json!(id));
    assert_eq!(events[0]["command"], json!("session.list"));
}

#[test]
fn the_event_carries_read_only_from_the_registry() {
    for (command, read_only) in [
        ("session.list", true),
        ("theme.set", false),
        ("worktree.auto-approve", false),
    ] {
        let db = db();
        let host = FakeHost::new();

        record(&db, &*host, entry(command));

        let events = host.emitted("ctl:activity");
        assert_eq!(events[0]["read_only"], json!(read_only), "{command}");
    }
}

#[test]
fn a_database_error_still_returns_and_emits_nothing() {
    let db = db();
    let poisoner = db.clone();
    let _ = std::thread::spawn(move || {
        let _guard = poisoner.lock().unwrap();
        panic!("poison the database lock");
    })
    .join();
    let host = FakeHost::new();

    let id = record(&db, &*host, entry("session.list"));

    assert_eq!(id, None);
    assert!(host.emitted("ctl:activity").is_empty());
}
