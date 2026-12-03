use crate::db::{CrossSessionMessage, CrossSessionThread, Database};

const FALLBACK: u64 = 7 * 24 * 3600;
const WINDOW: u64 = 1800;

fn thread(id: &str, created_at: u64, deadline_at: u64) -> CrossSessionThread {
    CrossSessionThread {
        id: id.to_string(),
        originator_session: "R".into(),
        participants: vec!["R".into(), "S".into()],
        status: "active".into(),
        max_hops: 4,
        msg_count: 1,
        summary: None,
        summarized_at: None,
        opened_at: None,
        deadline_at: Some(deadline_at),
        created_at,
    }
}

fn message(id: &str, thread_id: &str, created_at: u64) -> CrossSessionMessage {
    CrossSessionMessage {
        id: id.to_string(),
        thread_id: thread_id.to_string(),
        from_session: "R".into(),
        to_session: "S".into(),
        body: "revisa el PR".into(),
        depth: 1,
        dedup_key: format!("k-{id}"),
        agent_consumed_at: None,
        human_seen_at: None,
        created_at,
    }
}

fn seed(db: &Database, thread_id: &str, created_at: u64, deadline_at: u64) -> String {
    let msg_id = format!("m-{thread_id}");
    db.insert_cross_session_thread(&thread(thread_id, created_at, deadline_at))
        .unwrap();
    db.insert_cross_session_message(&message(&msg_id, thread_id, created_at))
        .unwrap();
    msg_id
}

fn deadline(db: &Database, thread_id: &str) -> Option<u64> {
    db.get_cross_session_thread(thread_id)
        .unwrap()
        .unwrap()
        .deadline_at
}

#[test]
fn consuming_a_relay_message_starts_the_normal_window_from_the_consume_time() {
    let db = Database::open_in_memory().unwrap();
    let relay_msg = seed(&db, "relay", 1000, 1000 + FALLBACK);

    db.mark_cross_session_agent_consumed(&[relay_msg], 1000 + 3600, WINDOW)
        .unwrap();

    assert_eq!(deadline(&db, "relay"), Some(1000 + 3600 + WINDOW));
}

#[test]
fn consuming_a_message_of_a_normal_thread_leaves_its_deadline() {
    let db = Database::open_in_memory().unwrap();
    let normal_msg = seed(&db, "normal", 3000, 3000 + WINDOW);

    db.mark_cross_session_agent_consumed(&[normal_msg], 3600, WINDOW)
        .unwrap();

    assert_eq!(deadline(&db, "normal"), Some(3000 + WINDOW));
}

#[test]
fn the_message_is_marked_consumed_alongside_the_deadline() {
    let db = Database::open_in_memory().unwrap();
    let relay_msg = seed(&db, "relay", 1000, 1000 + FALLBACK);

    db.mark_cross_session_agent_consumed(std::slice::from_ref(&relay_msg), 5000, WINDOW)
        .unwrap();

    assert!(db.cross_session_undelivered_for("S").unwrap().is_empty());
    let all = db.cross_session_messages_for_thread("relay").unwrap();
    assert_eq!(all[0].agent_consumed_at, Some(5000));
}

#[test]
fn the_sweeper_leaves_an_unconsumed_relay_thread_until_the_fallback_expires() {
    let db = Database::open_in_memory().unwrap();
    seed(&db, "relay", 1000, 1000 + FALLBACK);

    assert!(
        db.cross_session_threads_past_deadline(1000 + WINDOW)
            .unwrap()
            .is_empty(),
        "the normal window must not close a relay thread nobody consumed yet"
    );
    assert!(
        db.cross_session_threads_past_deadline(1000 + FALLBACK - 1)
            .unwrap()
            .is_empty()
    );
    let past = db
        .cross_session_threads_past_deadline(1000 + FALLBACK)
        .unwrap();
    assert_eq!(past.len(), 1);
    assert_eq!(past[0].id, "relay");
}

#[test]
fn the_sweeper_closes_a_relay_thread_one_window_after_its_consumption() {
    let db = Database::open_in_memory().unwrap();
    let relay_msg = seed(&db, "relay", 1000, 1000 + FALLBACK);
    db.mark_cross_session_agent_consumed(&[relay_msg], 4600, WINDOW)
        .unwrap();

    assert!(
        db.cross_session_threads_past_deadline(4600 + WINDOW - 1)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        db.cross_session_threads_past_deadline(4600 + WINDOW)
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn deleting_a_thread_removes_it_and_its_messages_only() {
    let db = Database::open_in_memory().unwrap();
    seed(&db, "doomed", 1000, 1000 + FALLBACK);
    seed(&db, "kept", 1000, 1000 + WINDOW);

    db.delete_cross_session_thread("doomed").unwrap();

    assert!(db.get_cross_session_thread("doomed").unwrap().is_none());
    assert!(
        db.cross_session_messages_for_thread("doomed")
            .unwrap()
            .is_empty()
    );
    assert!(db.get_cross_session_thread("kept").unwrap().is_some());
    assert_eq!(db.cross_session_undelivered_for("S").unwrap().len(), 1);
}
