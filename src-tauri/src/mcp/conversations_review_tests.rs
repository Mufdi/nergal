use super::*;
use crate::db::{CrossSessionMessage, CrossSessionThread, Database};
use std::collections::HashMap;

fn thread(id: &str, participants: &[&str], created_at: u64) -> CrossSessionThread {
    CrossSessionThread {
        id: id.into(),
        originator_session: participants[0].into(),
        participants: participants.iter().map(|p| p.to_string()).collect(),
        status: "active".into(),
        max_hops: 4,
        msg_count: 1,
        deadline_at: None,
        created_at,
        summary: None,
        summarized_at: None,
        opened_at: Some(created_at),
    }
}

fn message(id: &str, thread_id: &str, from: &str, at: u64) -> CrossSessionMessage {
    CrossSessionMessage {
        id: id.into(),
        thread_id: thread_id.into(),
        from_session: from.into(),
        to_session: "other".into(),
        body: format!("body-{id}"),
        depth: 1,
        dedup_key: format!("dedup-{id}"),
        agent_consumed_at: None,
        human_seen_at: None,
        created_at: at,
    }
}

fn pair() -> Vec<String> {
    vec!["a".to_string(), "b".to_string()]
}

fn seeded_two_threads() -> Database {
    let db = Database::open_in_memory().unwrap();
    db.create_workspace("w", "ws", "/repo").unwrap();
    db.insert_cross_session_thread(&thread("t1", &["a", "b"], 100))
        .unwrap();
    db.insert_cross_session_thread(&thread("t2", &["a", "b"], 200))
        .unwrap();
    db.insert_cross_session_message(&message("m1", "t1", "a", 110))
        .unwrap();
    db.insert_cross_session_message(&message("m2", "t2", "b", 210))
        .unwrap();
    db
}

#[test]
fn mark_conversation_seen_returns_only_threads_whose_rows_changed() {
    let db = seeded_two_threads();
    db.mark_cross_session_human_seen("t1", 500).unwrap();
    let ids = mark_conversation_seen(&db, &pair(), 999).unwrap();
    assert_eq!(ids, vec!["t2"]);
}

#[test]
fn mark_conversation_seen_on_a_fully_seen_conversation_returns_empty() {
    let db = seeded_two_threads();
    mark_conversation_seen(&db, &pair(), 500).unwrap();
    assert!(
        mark_conversation_seen(&db, &pair(), 999)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn mark_conversation_seen_is_atomic_when_a_later_thread_fails() {
    let db = seeded_two_threads();
    db.conn()
        .execute_batch(
            "CREATE TRIGGER fail_second BEFORE UPDATE ON cross_session_messages
             WHEN NEW.thread_id = 't2'
             BEGIN SELECT RAISE(ABORT, 'x'); END;",
        )
        .unwrap();
    assert!(mark_conversation_seen(&db, &pair(), 999).is_err());
    let first = db.cross_session_messages_for_thread("t1").unwrap();
    assert!(first.iter().all(|m| m.human_seen_at.is_none()));
}

#[test]
fn equal_last_message_times_resolve_to_the_message_of_the_later_created_thread() {
    let threads_fwd = [
        thread("t-early", &["a", "b"], 100),
        thread("t-late", &["a", "b"], 200),
    ];
    let threads_rev = [threads_fwd[1].clone(), threads_fwd[0].clone()];
    let last: HashMap<String, CrossSessionMessage> = [
        ("t-early".to_string(), message("m1", "t-early", "a", 300)),
        ("t-late".to_string(), message("m2", "t-late", "b", 300)),
    ]
    .into();
    for threads in [&threads_fwd, &threads_rev] {
        let row = &group_conversations(threads, &last, &[])[0];
        assert_eq!(row.last_from.as_deref(), Some("b"));
        assert_eq!(row.last_message_preview.as_deref(), Some("body-m2"));
    }
}

#[test]
fn payload_fallback_without_a_thread_sorts_from_and_to() {
    let payload = crossmsg_new_payload_or_fallback(None, "t1", "z", "a");
    assert_eq!(
        payload,
        serde_json::json!({
            "thread_id": "t1",
            "from": "z",
            "to": "a",
            "participants": ["a", "z"],
        })
    );
}

#[test]
fn payload_fallback_with_a_thread_uses_its_participants() {
    let t = thread("t1", &["a", "b", "c"], 100);
    let payload = crossmsg_new_payload_or_fallback(Some(&t), "t1", "a", "b");
    assert_eq!(payload["participants"], serde_json::json!(["a", "b", "c"]));
    assert_eq!(payload["thread_id"], "t1");
}
