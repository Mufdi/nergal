use super::*;
use crate::db::Database;

fn cfg() -> crate::config::CrossSessionConfig {
    crate::config::CrossSessionConfig {
        enabled: true,
        max_hops: 4,
        deadline_secs: 3600,
    }
}

fn undelivered_bodies(db: &Database, to: &str) -> Vec<String> {
    db.cross_session_undelivered_for(to)
        .unwrap()
        .into_iter()
        .map(|m| m.body)
        .collect()
}

#[test]
fn a_body_the_session_already_consumed_is_relayed_again() {
    let db = Database::open_in_memory().unwrap();
    let thread = store_relayed_message(&db, &cfg(), "R", "S", "revisa el PR", 1000).unwrap();
    let first: Vec<String> = db
        .cross_session_undelivered_for("S")
        .unwrap()
        .into_iter()
        .map(|m| m.id)
        .collect();
    db.mark_cross_session_agent_consumed(&first, 1100, 3600)
        .unwrap();

    let again = store_relayed_message(&db, &cfg(), "R", "S", "revisa el PR", 2000).unwrap();

    assert_eq!(again, thread);
    assert_eq!(
        undelivered_bodies(&db, "S"),
        vec!["revisa el PR".to_string()]
    );
    assert_eq!(
        db.cross_session_messages_for_thread(&thread).unwrap().len(),
        2
    );
}

#[test]
fn a_second_relay_of_the_same_body_while_the_first_is_undelivered_stores_nothing() {
    let db = Database::open_in_memory().unwrap();
    let thread = store_relayed_message(&db, &cfg(), "R", "S", "revisa el PR", 1000).unwrap();

    let retry = store_relayed_message(&db, &cfg(), "R", "S", "revisa el PR", 1005).unwrap();

    assert_eq!(retry, thread);
    assert_eq!(
        db.cross_session_messages_for_thread(&thread).unwrap().len(),
        1
    );
}
