use super::*;
use crate::db::{CrossSessionMessage, Database, SharedDb};
use std::sync::mpsc;
use std::time::{Duration, Instant};

fn db_with_consumed_message() -> SharedDb {
    let db = Database::open_in_memory().unwrap();
    db.conn()
        .execute(
            "INSERT INTO cross_session_threads
               (id, originator_session, participants, status, max_hops, msg_count, deadline_at, created_at)
             VALUES ('t1', 'sender', '[\"sender\",\"rq\"]', 'active', 4, 1, 4000000000, 0)",
            [],
        )
        .unwrap();
    db.insert_cross_session_message(&CrossSessionMessage {
        id: "m1".into(),
        thread_id: "t1".into(),
        from_session: "sender".into(),
        to_session: "rq".into(),
        body: "hello".into(),
        depth: 1,
        dedup_key: "k-m1".into(),
        agent_consumed_at: Some(100),
        human_seen_at: None,
        created_at: 1,
    })
    .unwrap();
    Arc::new(Mutex::new(db))
}

#[test]
fn the_reader_thread_never_waits_for_the_db_lock_when_notes_are_requeued() {
    let db = db_with_consumed_message();
    let held = db.lock().unwrap();
    let events = Arc::new(Mutex::new(Vec::<String>::new()));
    let sink = Arc::clone(&events);
    let emit: crate::mcp::delivery::EmitHandle = Box::new(move |name, _| {
        sink.lock().unwrap().push(name.to_string());
    });

    let (tx, rx) = mpsc::channel();
    let reader_db = Arc::clone(&db);
    std::thread::spawn(move || {
        requeue_off_reader(reader_db, emit, "rq", vec!["m1".to_string()]);
        let _ = tx.send(());
    });
    let returned = rx.recv_timeout(Duration::from_secs(5));
    drop(held);

    returned.expect("the reader path blocked on the db lock");
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut pending = 0;
    while Instant::now() < deadline {
        pending = db
            .lock()
            .unwrap()
            .cross_session_undelivered_for("rq")
            .unwrap()
            .len();
        if pending == 1 {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(pending, 1, "the spawned requeue never ran");
    assert_eq!(
        events.lock().unwrap().clone(),
        vec!["crossmsg:agent-consumed".to_string()]
    );
}
