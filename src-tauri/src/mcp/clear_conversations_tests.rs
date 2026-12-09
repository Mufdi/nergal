use super::{clear_conversations, clear_conversations_and_emit};
use crate::db::{CrossSessionMessage, CrossSessionThread, Database};
use crate::mcp::delivery::{EmitHandle, SessionDelivery, SettleCallback};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

#[derive(Default, Clone)]
struct Recorder {
    events: Arc<Mutex<Vec<(String, Value)>>>,
}

impl SessionDelivery for Recorder {
    fn wake_idle(
        &self,
        _session_id: &str,
        _note: &str,
        _on_settled: SettleCallback,
    ) -> anyhow::Result<()> {
        Err(anyhow::anyhow!("recorder never pastes"))
    }

    fn ready_for_wake(&self, _session_id: &str) -> Option<crate::agents::state::OwnerKey> {
        None
    }

    fn emit(&self, event: &str, payload: Value) {
        self.events
            .lock()
            .unwrap()
            .push((event.to_string(), payload));
    }

    fn emit_handle(&self) -> EmitHandle {
        let events = self.events.clone();
        Box::new(move |event, payload| {
            events.lock().unwrap().push((event.to_string(), payload));
        })
    }
}

fn set(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|s| s.to_string()).collect()
}

fn seed_thread(db: &Database, id: &str, participants: &[&str]) {
    db.insert_cross_session_thread(&CrossSessionThread {
        id: id.into(),
        originator_session: participants[0].into(),
        participants: set(participants),
        status: "active".into(),
        max_hops: 4,
        msg_count: 1,
        deadline_at: None,
        created_at: 1,
        summary: None,
        summarized_at: None,
        opened_at: Some(1),
    })
    .unwrap();
    db.insert_cross_session_message(&CrossSessionMessage {
        id: format!("m-{id}"),
        thread_id: id.into(),
        from_session: participants[0].into(),
        to_session: participants[1].into(),
        body: "hi".into(),
        depth: 1,
        dedup_key: format!("dedup-{id}"),
        agent_consumed_at: None,
        human_seen_at: None,
        created_at: 1,
    })
    .unwrap();
}

fn remaining_thread_ids(db: &Database) -> Vec<String> {
    let mut ids: Vec<String> = db
        .cross_session_all_threads()
        .unwrap()
        .into_iter()
        .map(|t| t.id)
        .collect();
    ids.sort();
    ids
}

fn message_count(db: &Database, thread_id: &str) -> usize {
    db.cross_session_messages_for_thread(thread_id)
        .unwrap()
        .len()
}

#[test]
fn deletes_every_thread_of_the_participant_set_with_its_messages() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "t1", &["A", "B"]);
    seed_thread(&db, "t2", &["B", "A"]);
    seed_thread(&db, "t3", &["A", "C"]);

    let mut deleted = clear_conversations(&db, &[set(&["A", "B"])]).unwrap();
    deleted.sort();

    assert_eq!(deleted, vec!["t1", "t2"]);
    assert_eq!(remaining_thread_ids(&db), vec!["t3"]);
    assert_eq!(message_count(&db, "t1"), 0);
    assert_eq!(message_count(&db, "t2"), 0);
    assert_eq!(message_count(&db, "t3"), 1);
}

#[test]
fn a_thread_created_after_the_ui_rendered_is_also_deleted() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "rendered", &["A", "B"]);
    seed_thread(&db, "late", &["A", "B"]);

    let deleted = clear_conversations(&db, &[set(&["A", "B"])]).unwrap();

    assert_eq!(deleted.len(), 2);
    assert!(deleted.contains(&"late".to_string()));
    assert!(remaining_thread_ids(&db).is_empty());
}

#[test]
fn several_participant_sets_delete_only_their_threads() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "ab", &["A", "B"]);
    seed_thread(&db, "ac", &["A", "C"]);
    seed_thread(&db, "bc", &["B", "C"]);

    let mut deleted = clear_conversations(&db, &[set(&["A", "B"]), set(&["A", "C"])]).unwrap();
    deleted.sort();

    assert_eq!(deleted, vec!["ab", "ac"]);
    assert_eq!(remaining_thread_ids(&db), vec!["bc"]);
}

#[test]
fn a_subset_of_a_larger_group_is_not_the_same_conversation() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "group", &["A", "B", "C"]);

    let deleted = clear_conversations(&db, &[set(&["A", "B"])]).unwrap();

    assert!(deleted.is_empty());
    assert_eq!(remaining_thread_ids(&db), vec!["group"]);
}

#[test]
fn an_unknown_set_deletes_nothing() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "t1", &["A", "B"]);

    let deleted = clear_conversations(&db, &[set(&["X", "Y"])]).unwrap();

    assert!(deleted.is_empty());
    assert_eq!(remaining_thread_ids(&db), vec!["t1"]);
    assert_eq!(message_count(&db, "t1"), 1);
}

#[test]
fn non_empty_result_emits_one_threads_deleted_event() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "t1", &["A", "B"]);
    let rec = Recorder::default();

    let deleted = clear_conversations_and_emit(&db, &rec, &[set(&["A", "B"])]).unwrap();

    assert_eq!(deleted, vec!["t1"]);
    let events = rec.events.lock().unwrap().clone();
    assert_eq!(
        events,
        vec![(
            "crossmsg:threads-deleted".to_string(),
            json!({ "thread_ids": ["t1"] })
        )]
    );
}

#[test]
fn empty_result_emits_nothing() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "t1", &["A", "B"]);
    let rec = Recorder::default();

    let deleted = clear_conversations_and_emit(&db, &rec, &[set(&["X", "Y"])]).unwrap();

    assert!(deleted.is_empty());
    assert!(rec.events.lock().unwrap().is_empty());
}
