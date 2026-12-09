// Contract (task 7.8): `requeue_off_reader_then(db, emit, agents, session, ids, schedule_poll)` is
// `requeue_off_reader` plus, once the requeue is written and the session still has a live PTY,
// a single call to `schedule_poll`, so the requeued message is redelivered without waiting for an
// unrelated event. A session whose PTY is gone gets no poll: nothing could deliver to it.
use super::*;
use crate::agents::state::AgentRuntimeState;
use crate::db::{CrossSessionMessage, Database, SharedDb};
use std::sync::mpsc;
use std::time::Duration;

fn db_with_consumed_message(session: &str) -> SharedDb {
    let db = Database::open_in_memory().unwrap();
    db.conn()
        .execute(
            "INSERT INTO cross_session_threads
               (id, originator_session, participants, status, max_hops, msg_count, deadline_at, created_at)
             VALUES ('t1', 'sender', ?1, 'active', 4, 1, 4000000000, 0)",
            [format!("[\"sender\",\"{session}\"]")],
        )
        .unwrap();
    db.insert_cross_session_message(&CrossSessionMessage {
        id: "m1".into(),
        thread_id: "t1".into(),
        from_session: "sender".into(),
        to_session: session.into(),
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

fn requeue(live: bool) -> (SharedDb, Option<()>) {
    let session = "rq-live";
    let db = db_with_consumed_message(session);
    let agents = AgentRuntimeState::bootstrap().unwrap();
    if live {
        agents.mark_live(session, "pty-1");
    }
    let (tx, rx) = mpsc::channel();
    requeue_off_reader_then(
        Arc::clone(&db),
        Box::new(|_, _| {}),
        agents,
        session,
        vec!["m1".to_string()],
        Box::new(move || {
            let _ = tx.send(());
        }),
    );
    let polled = rx.recv_timeout(Duration::from_secs(2)).ok();
    (db, polled)
}

#[test]
fn a_requeue_on_a_live_session_schedules_the_readiness_poll() {
    let (_, polled) = requeue(true);

    assert_eq!(polled, Some(()), "no readiness poll after the requeue");
}

#[test]
fn the_poll_is_scheduled_after_the_message_is_pending_again() {
    let session = "rq-order";
    let db = db_with_consumed_message(session);
    let agents = AgentRuntimeState::bootstrap().unwrap();
    agents.mark_live(session, "pty-1");
    let (tx, rx) = mpsc::channel();
    let probe_db = Arc::clone(&db);
    requeue_off_reader_then(
        Arc::clone(&db),
        Box::new(|_, _| {}),
        agents,
        session,
        vec!["m1".to_string()],
        Box::new(move || {
            let pending = probe_db
                .lock()
                .map(|g| {
                    g.cross_session_undelivered_for(session)
                        .unwrap_or_default()
                        .len()
                })
                .unwrap_or(0);
            let _ = tx.send(pending);
        }),
    );

    assert_eq!(
        rx.recv_timeout(Duration::from_secs(2)).ok(),
        Some(1),
        "the poll must be scheduled once the message is pending again"
    );
}

#[test]
fn a_requeue_on_a_session_with_no_live_pty_schedules_no_poll() {
    let (db, polled) = requeue(false);

    assert_eq!(polled, None);
    assert_eq!(
        db.lock()
            .unwrap()
            .cross_session_undelivered_for("rq-live")
            .unwrap()
            .len(),
        1
    );
}
