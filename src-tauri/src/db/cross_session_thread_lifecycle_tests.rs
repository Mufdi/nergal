// Contract for the transactional send (implemented by the Builder, called by messaging.rs):
//   Database::record_cross_session_send(&self, &CrossSessionSendInput) -> Result<CrossSessionSend>
//   Input carries caller-generated ids (`new_thread_id` used only when a thread is created,
//   `message_id`) so results are deterministic. With `thread_id: None` the pair thread of
//   {sender, to} is resolved via `latest_pair_thread`; with `Some(id)` that thread is used.
//   Inside one transaction: expired active thread -> conditional close (reported in
//   `closed_upto`); closed thread with the sender as participant -> reopen (`reopened`);
//   participant / hop / dedup gates; insert message; participants gain `to`; msg_count += 1;
//   deadline_at = max(deadline_at, now + deadline_secs). Gate refusals leave the thread unchanged.
use crate::db::cross_session::{CrossSessionSend, CrossSessionSendInput, CrossSessionSendOutcome};
use crate::db::{CrossSessionMessage, Database};

const WINDOW: u64 = 3600;
const RELAY_FALLBACK: u64 = 7 * 24 * 3600;

fn seed_thread(
    db: &Database,
    id: &str,
    participants: &[&str],
    status: &str,
    created_at: u64,
    deadline_at: u64,
) {
    let participants_json = serde_json::to_string(participants).unwrap();
    db.conn
        .execute(
            "INSERT INTO cross_session_threads
               (id, originator_session, participants, status, max_hops, msg_count, deadline_at, created_at)
             VALUES (?1, ?2, ?3, ?4, 4, 1, ?5, ?6)",
            rusqlite::params![id, participants[0], participants_json, status, deadline_at, created_at],
        )
        .unwrap();
}

fn seed_message(
    db: &Database,
    id: &str,
    thread_id: &str,
    from: &str,
    to: &str,
    body: &str,
    created_at: u64,
) {
    db.insert_cross_session_message(&CrossSessionMessage {
        id: id.to_string(),
        thread_id: thread_id.to_string(),
        from_session: from.into(),
        to_session: to.into(),
        body: body.into(),
        depth: 1,
        dedup_key: crate::mcp::router::dedup_key(from, to, body),
        agent_consumed_at: None,
        human_seen_at: None,
        created_at,
    })
    .unwrap();
}

fn status_of(db: &Database, id: &str) -> String {
    db.get_cross_session_thread(id).unwrap().unwrap().status
}

fn deadline_of(db: &Database, id: &str) -> Option<u64> {
    db.get_cross_session_thread(id)
        .unwrap()
        .unwrap()
        .deadline_at
}

fn send(
    db: &Database,
    sender: &str,
    to: &str,
    thread_id: Option<&str>,
    body: &str,
    now: u64,
    msg_id: &str,
) -> CrossSessionSend {
    db.record_cross_session_send(&CrossSessionSendInput {
        sender,
        to,
        thread_id,
        new_thread_id: "t-new",
        message_id: msg_id,
        body,
        dedup_key: &crate::mcp::router::dedup_key(sender, to, body),
        now,
        deadline_secs: WINDOW,
        max_hops: 4,
    })
    .unwrap()
}

fn recorded(msg_id: &str, depth: u32) -> CrossSessionSendOutcome {
    CrossSessionSendOutcome::Recorded {
        message_id: msg_id.to_string(),
        depth,
    }
}

#[test]
fn migration_036_adds_the_summary_and_opened_at_columns() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "t1", &["A", "B"], "active", 1000, 2000);

    let (summary, summarized_at, opened_at): (Option<String>, Option<i64>, Option<i64>) = db
        .conn
        .query_row(
            "SELECT summary, summarized_at, opened_at FROM cross_session_threads WHERE id = 't1'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();

    assert_eq!((summary, summarized_at, opened_at), (None, None, None));
}

#[test]
fn the_pair_lookup_returns_the_newest_two_party_thread_for_either_order() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "old", &["A", "B"], "closed", 1000, 2000);
    seed_thread(&db, "new", &["B", "A"], "active", 5000, 9000);
    seed_thread(&db, "other", &["A", "C"], "active", 8000, 9000);

    let found = db.latest_pair_thread("A", "B").unwrap();

    assert_eq!(found.map(|t| t.id), Some("new".to_string()));
}

#[test]
fn the_pair_lookup_ignores_a_three_party_thread() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "trio", &["A", "B", "C"], "active", 5000, 9000);

    assert!(db.latest_pair_thread("A", "B").unwrap().is_none());
}

#[test]
fn reopening_sets_active_and_the_new_opening_and_deadline() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "t1", &["A", "B"], "closed", 1000, 2000);

    db.reopen_cross_session_thread("t1", 7000, 10_600).unwrap();

    assert_eq!(status_of(&db, "t1"), "active");
    assert_eq!(deadline_of(&db, "t1"), Some(10_600));
    let opened_at: Option<i64> = db
        .conn
        .query_row(
            "SELECT opened_at FROM cross_session_threads WHERE id = 't1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(opened_at, Some(7000));
}

#[test]
fn the_conditional_close_closes_an_expired_thread_and_reports_its_newest_message_time() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "t1", &["A", "B"], "active", 1000, 2000);
    seed_message(&db, "m1", "t1", "A", "B", "uno", 1000);
    seed_message(&db, "m2", "t1", "B", "A", "dos", 1500);

    let upto = db
        .close_cross_session_thread_if_expired("t1", 2000)
        .unwrap();

    assert_eq!(upto, Some(1500));
    assert_eq!(status_of(&db, "t1"), "closed");
}

#[test]
fn the_conditional_close_changes_nothing_for_an_extended_deadline() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "t1", &["A", "B"], "active", 1000, 5000);
    seed_message(&db, "m1", "t1", "A", "B", "uno", 1000);

    let upto = db
        .close_cross_session_thread_if_expired("t1", 2000)
        .unwrap();

    assert_eq!(upto, None);
    assert_eq!(status_of(&db, "t1"), "active");
}

#[test]
fn the_conditional_close_changes_nothing_for_an_already_closed_thread() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "t1", &["A", "B"], "closed", 1000, 2000);
    seed_message(&db, "m1", "t1", "A", "B", "uno", 1000);

    assert_eq!(
        db.close_cross_session_thread_if_expired("t1", 3000)
            .unwrap(),
        None
    );
}

#[test]
fn dedup_ignores_messages_from_before_the_current_opening() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "t1", &["A", "B"], "closed", 1000, 2000);
    seed_message(&db, "m1", "t1", "A", "B", "ok", 1000);
    let key = crate::mcp::router::dedup_key("A", "B", "ok");

    db.reopen_cross_session_thread("t1", 5000, 8600).unwrap();

    assert!(!db.cross_session_dedup_exists("t1", &key).unwrap());
}

#[test]
fn dedup_still_matches_a_message_inside_the_current_opening() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "t1", &["A", "B"], "active", 1000, 9000);
    seed_message(&db, "m1", "t1", "A", "B", "ok", 1000);
    let key = crate::mcp::router::dedup_key("A", "B", "ok");

    assert!(db.cross_session_dedup_exists("t1", &key).unwrap());
}

#[test]
fn requeue_clears_consumption_only_for_the_given_ids() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "t1", &["A", "B"], "active", 1000, 9000);
    for (id, at) in [("m1", 1000), ("m2", 1100), ("m3", 1200)] {
        seed_message(&db, id, "t1", "A", "B", id, at);
    }
    db.mark_cross_session_agent_consumed(
        &["m1".to_string(), "m2".to_string(), "m3".to_string()],
        2000,
        WINDOW,
    )
    .unwrap();

    let n = db
        .requeue_cross_session_messages(&["m1".to_string(), "m3".to_string()])
        .unwrap();

    assert_eq!(n, 2);
    let undelivered: Vec<String> = db
        .cross_session_undelivered_for("B")
        .unwrap()
        .into_iter()
        .map(|m| m.id)
        .collect();
    assert_eq!(undelivered, vec!["m1".to_string(), "m3".to_string()]);
}

#[test]
fn messages_between_returns_the_window_after_the_mark_up_to_the_bound() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "t1", &["A", "B"], "closed", 1000, 2000);
    for (id, at) in [("m1", 1000), ("m2", 1200), ("m3", 1500), ("m4", 1800)] {
        seed_message(&db, id, "t1", "A", "B", id, at);
    }

    let ids = |after, upto| -> Vec<String> {
        db.cross_session_messages_between("t1", after, upto)
            .unwrap()
            .into_iter()
            .map(|m| m.id)
            .collect()
    };

    assert_eq!(
        ids(Some(1000), 1500),
        vec!["m2".to_string(), "m3".to_string()]
    );
    assert_eq!(ids(None, 1200), vec!["m1".to_string(), "m2".to_string()]);
}

#[test]
fn setting_the_summary_stores_text_and_the_summarized_mark() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "t1", &["A", "B"], "closed", 1000, 2000);

    db.set_cross_session_thread_summary("t1", "they agreed on the fix", 1500)
        .unwrap();

    let (summary, at): (Option<String>, Option<i64>) = db
        .conn
        .query_row(
            "SELECT summary, summarized_at FROM cross_session_threads WHERE id = 't1'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(
        (summary.as_deref(), at),
        (Some("they agreed on the fix"), Some(1500))
    );
}

#[test]
fn a_first_message_between_a_pair_creates_their_thread() {
    let db = Database::open_in_memory().unwrap();

    let res = send(&db, "A", "B", None, "hola", 10_000, "m1");

    assert_eq!(res.thread_id, "t-new");
    assert_eq!(res.outcome, recorded("m1", 1));
    assert_eq!((res.closed_upto, res.reopened), (None, false));
    let t = db.get_cross_session_thread("t-new").unwrap().unwrap();
    assert_eq!(t.participants, vec!["A".to_string(), "B".to_string()]);
    assert_eq!(t.originator_session, "A");
    assert_eq!(
        (t.status.as_str(), t.msg_count, t.deadline_at),
        ("active", 1, Some(10_000 + WINDOW))
    );
}

#[test]
fn an_active_pair_thread_is_reused_from_either_side() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "t1", &["A", "B"], "active", 9000, 9000 + WINDOW);

    let res = send(&db, "B", "A", None, "respuesta", 9500, "m1");

    assert_eq!(res.thread_id, "t1");
    assert_eq!(res.outcome, recorded("m1", 0));
    assert_eq!(db.cross_session_messages_for_thread("t1").unwrap().len(), 1);
    assert!(db.get_cross_session_thread("t-new").unwrap().is_none());
}

#[test]
fn each_message_slides_the_deadline_without_cutting_a_longer_relay_fallback() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "slides", &["A", "B"], "active", 9000, 9500);
    seed_thread(
        &db,
        "relay",
        &["A", "C"],
        "active",
        9000,
        9000 + RELAY_FALLBACK,
    );

    send(&db, "A", "B", None, "uno", 9400, "m1");
    send(&db, "A", "C", None, "dos", 9400, "m2");

    assert_eq!(deadline_of(&db, "slides"), Some(9400 + WINDOW));
    assert_eq!(deadline_of(&db, "relay"), Some(9000 + RELAY_FALLBACK));
}

#[test]
fn an_expired_active_thread_is_closed_and_reopened_by_the_same_send() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "t1", &["A", "B"], "active", 1000, 2000);
    seed_message(&db, "m0", "t1", "A", "B", "antes", 1500);

    let res = send(&db, "A", "B", None, "despues", 10_000, "m1");

    assert_eq!(res.thread_id, "t1");
    assert_eq!(res.outcome, recorded("m1", 0));
    assert_eq!((res.closed_upto, res.reopened), (Some(1500), true));
    assert_eq!(status_of(&db, "t1"), "active");
    assert_eq!(deadline_of(&db, "t1"), Some(10_000 + WINDOW));
}

#[test]
fn a_closed_pair_thread_reopens_on_the_next_message() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "t1", &["A", "B"], "closed", 1000, 2000);

    let res = send(&db, "B", "A", None, "volvi", 10_000, "m1");

    assert_eq!(res.thread_id, "t1");
    assert_eq!(res.outcome, recorded("m1", 0));
    assert_eq!((res.closed_upto, res.reopened), (None, true));
    assert_eq!(status_of(&db, "t1"), "active");
}

#[test]
fn a_reply_by_thread_id_reopens_a_closed_three_party_thread() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "trio", &["A", "B", "C"], "closed", 1000, 2000);

    let res = send(&db, "C", "A", Some("trio"), "respuesta", 10_000, "m1");

    assert_eq!(res.thread_id, "trio");
    assert_eq!(res.outcome, recorded("m1", 0));
    assert!(res.reopened);
    assert_eq!(status_of(&db, "trio"), "active");
}

#[test]
fn a_three_party_thread_is_not_reused_by_the_pair_lookup() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "trio", &["A", "B", "C"], "active", 9000, 9000 + WINDOW);

    let res = send(&db, "A", "B", None, "solo nosotros", 9500, "m1");

    assert_eq!(res.thread_id, "t-new");
    assert_eq!(status_of(&db, "trio"), "active");
    assert!(
        db.cross_session_messages_for_thread("trio")
            .unwrap()
            .is_empty()
    );
}

#[test]
fn the_same_body_after_a_reopen_is_delivered_but_inside_one_opening_it_is_suppressed() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "t1", &["A", "B"], "active", 1000, 1000 + WINDOW);
    seed_message(&db, "m0", "t1", "A", "B", "ok", 1000);

    let inside = send(&db, "A", "B", None, "ok", 1500, "m1");
    let after_reopen = send(&db, "A", "B", None, "ok", 10_000, "m2");

    assert_eq!(inside.outcome, CrossSessionSendOutcome::DuplicateSuppressed);
    assert_eq!(after_reopen.outcome, recorded("m2", 0));
    assert!(after_reopen.reopened);
}

#[test]
fn a_non_participant_cannot_post_to_a_thread_by_id_and_changes_nothing() {
    let db = Database::open_in_memory().unwrap();
    seed_thread(&db, "t1", &["A", "B"], "closed", 1000, 2000);

    let res = send(&db, "Z", "A", Some("t1"), "me cuelgo", 10_000, "m1");

    assert_eq!(res.outcome, CrossSessionSendOutcome::NotAParticipant);
    assert_eq!(status_of(&db, "t1"), "closed");
}
