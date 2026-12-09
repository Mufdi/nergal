use super::{conversation_key, group_conversations, mark_pending_delivery};
use crate::db::{CrossSessionMessage, CrossSessionThread, Database};
use std::collections::{HashMap, HashSet};

fn thread(id: &str, participants: &[&str]) -> CrossSessionThread {
    CrossSessionThread {
        id: id.into(),
        originator_session: participants[0].into(),
        participants: participants.iter().map(|s| s.to_string()).collect(),
        status: "active".into(),
        max_hops: 4,
        msg_count: 1,
        deadline_at: None,
        created_at: 1,
        summary: None,
        summarized_at: None,
        opened_at: Some(1),
    }
}

fn message(id: &str, thread_id: &str, consumed: Option<u64>) -> CrossSessionMessage {
    CrossSessionMessage {
        id: id.into(),
        thread_id: thread_id.into(),
        from_session: "A".into(),
        to_session: "B".into(),
        body: "hi".into(),
        depth: 1,
        dedup_key: format!("d-{id}"),
        agent_consumed_at: consumed,
        human_seen_at: None,
        created_at: 1,
    }
}

#[test]
fn pending_flag_follows_unconsumed_messages_per_conversation() {
    let db = Database::open_in_memory().unwrap();
    for (t, m, consumed) in [("t1", "m1", None), ("t2", "m2", Some(5))] {
        let participants: &[&str] = if t == "t1" { &["A", "B"] } else { &["A", "C"] };
        db.insert_cross_session_thread(&thread(t, participants))
            .unwrap();
        db.insert_cross_session_message(&message(m, t, consumed))
            .unwrap();
    }
    let threads = db.cross_session_all_threads().unwrap();
    let mut rows = group_conversations(&threads, &HashMap::new(), &[]);
    let pending = db.cross_session_pending_thread_ids().unwrap();

    mark_pending_delivery(&mut rows, &pending);

    let flag = |key: &str| rows.iter().find(|r| r.key == key).unwrap().pending_delivery;
    assert!(flag(&conversation_key(&["A".into(), "B".into()])));
    assert!(!flag(&conversation_key(&["A".into(), "C".into()])));
}

#[test]
fn no_pending_threads_leaves_every_flag_false() {
    let threads = [thread("t1", &["A", "B"])];
    let mut rows = group_conversations(&threads, &HashMap::new(), &[]);

    mark_pending_delivery(&mut rows, &HashSet::new());

    assert!(rows.iter().all(|r| !r.pending_delivery));
}
