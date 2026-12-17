use super::*;
use crate::db::{CrossSessionMessage, CrossSessionThread, Database, SharedDb};
use std::sync::{Arc, Mutex};

struct Recording {
    browser_on: bool,
    notes: Mutex<Vec<String>>,
}

impl SessionDelivery for Recording {
    fn wake_idle(
        &self,
        _session_id: &str,
        note: &str,
        on_settled: SettleCallback,
    ) -> anyhow::Result<()> {
        self.notes.lock().unwrap().push(note.to_string());
        on_settled(false);
        Ok(())
    }

    fn ready_for_wake(&self, _session_id: &str) -> Option<crate::agents::state::OwnerKey> {
        Some(crate::agents::state::OwnerKey::NoOwner)
    }

    fn browser_control_on(&self, _session_id: &str) -> bool {
        self.browser_on
    }

    fn emit(&self, _event: &str, _payload: serde_json::Value) {}

    fn emit_handle(&self) -> EmitHandle {
        Box::new(|_, _| {})
    }
}

fn wake(session: &str, browser_on: bool) -> String {
    let db: SharedDb = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
    {
        let guard = db.lock().unwrap();
        guard
            .insert_cross_session_thread(&CrossSessionThread {
                id: "t1".into(),
                originator_session: "sender".into(),
                participants: vec!["sender".into(), session.into()],
                status: "active".into(),
                max_hops: 4,
                msg_count: 0,
                summary: None,
                summarized_at: None,
                opened_at: None,
                deadline_at: Some(u64::MAX >> 1),
                created_at: 0,
            })
            .unwrap();
        guard
            .insert_cross_session_message(&CrossSessionMessage {
                id: "m1".into(),
                thread_id: "t1".into(),
                from_session: "sender".into(),
                to_session: session.into(),
                body: "open the settings page".into(),
                depth: 1,
                dedup_key: "k1".into(),
                agent_consumed_at: None,
                human_seen_at: None,
                created_at: 1,
            })
            .unwrap();
    }
    let delivery = Recording {
        browser_on,
        notes: Mutex::new(Vec::new()),
    };
    assert_eq!(drain_idle(&db, &delivery, session, true), 1);
    let note = delivery.notes.lock().unwrap().remove(0);
    note
}

#[test]
fn the_wake_note_for_a_session_with_browser_control_says_so() {
    let note = wake("sec6-browser-on", true);

    assert!(note.contains("browser control"), "{note}");
    assert!(note.contains("advisory"), "{note}");
}

#[test]
fn the_wake_note_for_a_session_without_browser_control_is_unchanged() {
    let note = wake("sec6-browser-off", false);

    assert!(!note.to_lowercase().contains("browser"), "{note}");
}
