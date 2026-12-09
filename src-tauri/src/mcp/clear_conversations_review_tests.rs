use super::{clear_conversations, conversations_with_pending};
use crate::db::{CrossSessionMessage, CrossSessionThread, Database};

fn seed(db: &Database, id: &str, participants: &[&str], consumed_at: Option<u64>) {
    db.insert_cross_session_thread(&CrossSessionThread {
        id: id.into(),
        originator_session: participants[0].into(),
        participants: participants.iter().map(|p| p.to_string()).collect(),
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
        agent_consumed_at: consumed_at,
        human_seen_at: None,
        created_at: 1,
    })
    .unwrap();
}

#[test]
fn pending_delivery_is_true_only_with_an_unconsumed_message() {
    let db = Database::open_in_memory().unwrap();
    seed(&db, "waiting", &["A", "B"], None);
    seed(&db, "done", &["A", "C"], Some(5));

    let rows = conversations_with_pending(&db).unwrap();

    let flag = |key: &str| rows.iter().find(|r| r.key == key).unwrap().pending_delivery;
    assert!(flag("A|B"));
    assert!(!flag("A|C"));
}

#[test]
fn clearing_no_conversations_returns_empty_without_error() {
    let db = Database::open_in_memory().unwrap();
    seed(&db, "t1", &["A", "B"], None);

    let deleted = clear_conversations(&db, &[]).unwrap();

    assert!(deleted.is_empty());
    assert_eq!(db.cross_session_all_threads().unwrap().len(), 1);
}
