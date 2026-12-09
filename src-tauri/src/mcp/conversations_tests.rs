use super::*;
use crate::db::{CrossSessionMessage, CrossSessionThread, Database};
use std::collections::{BTreeMap, HashMap};

fn thread(id: &str, participants: &[&str], status: &str, created_at: u64) -> CrossSessionThread {
    CrossSessionThread {
        id: id.into(),
        originator_session: participants[0].into(),
        participants: participants.iter().map(|p| p.to_string()).collect(),
        status: status.into(),
        max_hops: 4,
        msg_count: 1,
        deadline_at: None,
        created_at,
        summary: None,
        summarized_at: None,
        opened_at: Some(created_at),
    }
}

fn message(id: &str, thread_id: &str, from: &str, body: &str, at: u64) -> CrossSessionMessage {
    CrossSessionMessage {
        id: id.into(),
        thread_id: thread_id.into(),
        from_session: from.into(),
        to_session: "other".into(),
        body: body.into(),
        depth: 1,
        dedup_key: format!("dedup-{id}"),
        agent_consumed_at: None,
        human_seen_at: None,
        created_at: at,
    }
}

fn last_of(msgs: Vec<CrossSessionMessage>) -> HashMap<String, CrossSessionMessage> {
    msgs.into_iter().map(|m| (m.thread_id.clone(), m)).collect()
}

fn group(
    threads: &[CrossSessionThread],
    last: &HashMap<String, CrossSessionMessage>,
) -> Vec<Conversation> {
    group_conversations(threads, last, &[])
}

fn seeded_db() -> Database {
    let db = Database::open_in_memory().unwrap();
    db.create_workspace("w", "ws", "/repo").unwrap();
    db
}

fn insert(db: &Database, t: &CrossSessionThread, msgs: &[CrossSessionMessage]) {
    db.insert_cross_session_thread(t).unwrap();
    for m in msgs {
        db.insert_cross_session_message(m).unwrap();
    }
}

fn pair(a: &str, b: &str) -> Vec<String> {
    vec![a.to_string(), b.to_string()]
}

#[test]
fn two_threads_of_one_pair_make_one_row() {
    let threads = [
        thread("t1", &["a", "b"], "closed", 100),
        thread("t2", &["b", "a"], "active", 200),
    ];
    let last = last_of(vec![
        message("m1", "t1", "a", "old", 110),
        message("m2", "t2", "b", "new", 210),
    ]);
    let rows = group(&threads, &last);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].key, "a|b");
    assert_eq!(rows[0].participants, vec!["a", "b"]);
    let mut ids = rows[0].thread_ids.clone();
    ids.sort();
    assert_eq!(ids, vec!["t1", "t2"]);
}

#[test]
fn a_different_participant_set_is_a_different_row() {
    let threads = [
        thread("t1", &["a", "b"], "active", 100),
        thread("t2", &["a", "c"], "active", 100),
    ];
    let rows = group(&threads, &HashMap::new());
    let mut keys: Vec<_> = rows.iter().map(|r| r.key.clone()).collect();
    keys.sort();
    assert_eq!(keys, vec!["a|b", "a|c"]);
}

#[test]
fn a_three_participant_thread_keys_on_the_sorted_set() {
    let threads = [thread("t1", &["c", "a", "b"], "active", 100)];
    let rows = group(&threads, &HashMap::new());
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].key, "a|b|c");
    assert_eq!(rows[0].participants, vec!["a", "b", "c"]);
}

#[test]
fn status_is_active_when_any_thread_is_active_else_closed() {
    let mixed = [
        thread("t1", &["a", "b"], "closed", 100),
        thread("t2", &["a", "b"], "active", 200),
    ];
    assert_eq!(group(&mixed, &HashMap::new())[0].status, "active");
    let closed = [
        thread("t1", &["a", "b"], "closed", 100),
        thread("t2", &["a", "b"], "closed", 200),
    ];
    assert_eq!(group(&closed, &HashMap::new())[0].status, "closed");
}

#[test]
fn rows_sort_by_last_message_desc_with_none_last() {
    let threads = [
        thread("t-none", &["a", "e"], "active", 900),
        thread("t-old", &["a", "b"], "active", 100),
        thread("t-new", &["a", "c"], "active", 100),
    ];
    let last = last_of(vec![
        message("m1", "t-old", "a", "x", 150),
        message("m2", "t-new", "a", "y", 500),
    ]);
    let rows = group(&threads, &last);
    let keys: Vec<_> = rows.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(keys, vec!["a|c", "a|b", "a|e"]);
    assert_eq!(rows[0].last_message_at, Some(500));
    assert_eq!(rows[2].last_message_at, None);
    assert_eq!(rows[2].last_message_preview, None);
    assert_eq!(rows[2].last_from, None);
}

#[test]
fn last_message_fields_come_from_the_newest_message_across_threads() {
    let threads = [
        thread("t1", &["a", "b"], "closed", 100),
        thread("t2", &["a", "b"], "active", 200),
    ];
    let last = last_of(vec![
        message("m1", "t1", "a", "older", 300),
        message("m2", "t2", "b", "newer", 400),
    ]);
    let row = &group(&threads, &last)[0];
    assert_eq!(row.last_message_at, Some(400));
    assert_eq!(row.last_from.as_deref(), Some("b"));
    assert_eq!(row.last_message_preview.as_deref(), Some("newer"));
}

#[test]
fn preview_truncates_at_120_unicode_scalars_not_bytes() {
    let body = "ñ".repeat(150);
    let threads = [thread("t1", &["a", "b"], "active", 100)];
    let last = last_of(vec![message("m1", "t1", "a", &body, 110)]);
    let preview = group(&threads, &last)[0]
        .last_message_preview
        .clone()
        .unwrap();
    assert_eq!(preview.chars().count(), 120);
    assert_eq!(preview, "ñ".repeat(120));
}

#[test]
fn preview_keeps_a_body_of_exactly_120_scalars_whole() {
    let body = "é".repeat(120);
    let threads = [thread("t1", &["a", "b"], "active", 100)];
    let last = last_of(vec![message("m1", "t1", "a", &body, 110)]);
    let preview = group(&threads, &last)[0]
        .last_message_preview
        .clone()
        .unwrap();
    assert_eq!(preview, body);
}

#[test]
fn preview_collapses_newlines_and_whitespace_runs_to_one_space() {
    let threads = [thread("t1", &["a", "b"], "active", 100)];
    let last = last_of(vec![message(
        "m1",
        "t1",
        "a",
        "line one\n\nline   two\r\n\tline three",
        110,
    )]);
    let preview = group(&threads, &last)[0]
        .last_message_preview
        .clone()
        .unwrap();
    assert_eq!(preview, "line one line two line three");
}

#[test]
fn summary_is_the_newest_non_empty_thread_summary() {
    let mut old = thread("t1", &["a", "b"], "closed", 100);
    old.summary = Some("old summary".into());
    old.summarized_at = Some(150);
    let mut newer = thread("t2", &["a", "b"], "closed", 200);
    newer.summary = Some("newer summary".into());
    newer.summarized_at = Some(250);
    let mut blank = thread("t3", &["a", "b"], "closed", 300);
    blank.summary = Some(String::new());
    blank.summarized_at = Some(350);
    let none = thread("t4", &["a", "b"], "closed", 400);
    let rows = group(&[old, newer, blank, none], &HashMap::new());
    assert_eq!(rows[0].summary.as_deref(), Some("newer summary"));
}

#[test]
fn summary_is_none_when_no_thread_has_one() {
    let threads = [thread("t1", &["a", "b"], "active", 100)];
    assert_eq!(group(&threads, &HashMap::new())[0].summary, None);
}

fn unseen(id: &str, thread_id: &str, to: &str) -> CrossSessionMessage {
    let mut m = message(id, thread_id, "sender", "body", 120);
    m.to_session = to.into();
    m
}

#[test]
fn unread_is_true_when_any_message_of_the_conversation_is_unseen() {
    let threads = [
        thread("t1", &["a", "b"], "closed", 100),
        thread("t2", &["a", "b"], "active", 200),
        thread("t3", &["a", "c"], "active", 200),
    ];
    let unseen = [unseen("m1", "t1", "a")];
    let rows = group_conversations(&threads, &HashMap::new(), &unseen);
    let by_key: HashMap<_, _> = rows.iter().map(|r| (r.key.as_str(), r.unread)).collect();
    assert!(by_key["a|b"]);
    assert!(!by_key["a|c"]);
}

#[test]
fn unread_by_counts_unseen_messages_per_recipient() {
    let threads = [
        thread("t1", &["a", "b"], "closed", 100),
        thread("t2", &["a", "b"], "active", 200),
    ];
    let unseen = [
        unseen("m1", "t1", "a"),
        unseen("m2", "t2", "a"),
        unseen("m3", "t2", "b"),
    ];
    let row = &group_conversations(&threads, &HashMap::new(), &unseen)[0];
    let expected: BTreeMap<String, u32> = [("a".to_string(), 2), ("b".to_string(), 1)].into();
    assert_eq!(row.unread_by, expected);
    assert!(row.unread);
}

#[test]
fn a_seen_message_counts_nothing() {
    let threads = [thread("t1", &["a", "b"], "active", 100)];
    let mut seen = unseen("m1", "t1", "a");
    seen.human_seen_at = Some(130);
    let row = &group_conversations(&threads, &HashMap::new(), &[seen])[0];
    assert!(row.unread_by.is_empty());
    assert!(!row.unread);
}

#[test]
fn last_messages_query_returns_the_newest_message_per_thread() {
    let db = seeded_db();
    insert(
        &db,
        &thread("t1", &["a", "b"], "active", 100),
        &[
            message("m1", "t1", "a", "first", 110),
            message("m2", "t1", "b", "second", 130),
            message("m3", "t1", "a", "mid", 120),
        ],
    );
    insert(
        &db,
        &thread("t2", &["a", "c"], "active", 100),
        &[message("m4", "t2", "c", "only", 140)],
    );
    insert(&db, &thread("t3", &["a", "d"], "active", 100), &[]);
    let last = db.cross_session_last_messages().unwrap();
    assert_eq!(last.len(), 2);
    assert_eq!(last["t1"].id, "m2");
    assert_eq!(last["t2"].id, "m4");
    assert!(!last.contains_key("t3"));
}

#[test]
fn conversation_messages_orders_threads_by_last_message_so_a_reopened_old_thread_is_last() {
    let db = seeded_db();
    insert(
        &db,
        &thread("t-old", &["a", "b"], "active", 100),
        &[
            message("m1", "t-old", "a", "start", 110),
            message("m4", "t-old", "b", "reopened", 900),
        ],
    );
    insert(
        &db,
        &thread("t-new", &["b", "a"], "closed", 500),
        &[message("m2", "t-new", "a", "mid", 510)],
    );
    insert(
        &db,
        &thread("t-other", &["a", "c"], "active", 600),
        &[message("m3", "t-other", "a", "elsewhere", 610)],
    );
    let out = conversation_messages(&db, &pair("b", "a")).unwrap();
    let ids: Vec<_> = out.iter().map(|(t, _)| t.id.as_str()).collect();
    assert_eq!(ids, vec!["t-new", "t-old"]);
    let old_msgs: Vec<_> = out[1].1.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(old_msgs, vec!["m1", "m4"]);
}

#[test]
fn conversation_messages_matches_the_exact_participant_set_only() {
    let db = seeded_db();
    insert(
        &db,
        &thread("t-pair", &["a", "b"], "active", 100),
        &[message("m1", "t-pair", "a", "x", 110)],
    );
    insert(
        &db,
        &thread("t-trio", &["a", "b", "c"], "active", 100),
        &[message("m2", "t-trio", "a", "y", 120)],
    );
    let pair_only = conversation_messages(&db, &pair("a", "b")).unwrap();
    assert_eq!(pair_only.len(), 1);
    assert_eq!(pair_only[0].0.id, "t-pair");
    let trio: Vec<String> = ["c", "a", "b"].iter().map(|s| s.to_string()).collect();
    let trio_out = conversation_messages(&db, &trio).unwrap();
    assert_eq!(trio_out.len(), 1);
    assert_eq!(trio_out[0].0.id, "t-trio");
}

#[test]
fn mark_conversation_seen_clears_every_thread_of_the_conversation_only() {
    let db = seeded_db();
    insert(
        &db,
        &thread("t1", &["a", "b"], "closed", 100),
        &[message("m1", "t1", "a", "x", 110)],
    );
    insert(
        &db,
        &thread("t2", &["b", "a"], "active", 200),
        &[message("m2", "t2", "b", "y", 210)],
    );
    insert(
        &db,
        &thread("t3", &["a", "c"], "active", 200),
        &[message("m3", "t3", "a", "z", 210)],
    );
    let mut ids = mark_conversation_seen(&db, &pair("a", "b"), 999).unwrap();
    ids.sort();
    assert_eq!(ids, vec!["t1", "t2"]);
    for t in ["t1", "t2"] {
        let msgs = db.cross_session_messages_for_thread(t).unwrap();
        assert!(msgs.iter().all(|m| m.human_seen_at == Some(999)));
    }
    let untouched = db.cross_session_messages_for_thread("t3").unwrap();
    assert!(untouched.iter().all(|m| m.human_seen_at.is_none()));
}

#[test]
fn crossmsg_new_payload_carries_participants_alongside_the_routing_fields() {
    let t = thread("t1", &["a", "b", "c"], "active", 100);
    let payload = crossmsg_new_payload(&t, "a", "b");
    assert_eq!(
        payload,
        serde_json::json!({
            "thread_id": "t1",
            "from": "a",
            "to": "b",
            "participants": ["a", "b", "c"],
        })
    );
}
