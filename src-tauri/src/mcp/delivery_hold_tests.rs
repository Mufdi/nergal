use super::*;
use crate::agents::AgentId;
use crate::agents::state::{AgentRuntimeState, OwnerKey};
use crate::db::{CrossSessionMessage, CrossSessionThread, Database, SharedDb};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Recorder {
    events: Mutex<Vec<String>>,
    holds: Mutex<Vec<(String, OwnerKey)>>,
    fail_paste: bool,
}

impl Recorder {
    fn events(&self) -> Vec<String> {
        self.events.lock().unwrap().clone()
    }
}

impl SessionDelivery for Recorder {
    fn wake_idle(&self, session_id: &str, _note: &str, on_settled: SettleCallback) -> Result<()> {
        self.events
            .lock()
            .unwrap()
            .push(format!("wake:{session_id}"));
        if self.fail_paste {
            anyhow::bail!("paste failed");
        }
        on_settled(true);
        Ok(())
    }

    fn ready_for_wake(&self, _session_id: &str) -> Option<OwnerKey> {
        Some(OwnerKey::Completed)
    }

    fn hold_wake(&self, session_id: &str, owner: &OwnerKey) {
        self.events
            .lock()
            .unwrap()
            .push(format!("hold:{session_id}"));
        self.holds
            .lock()
            .unwrap()
            .push((session_id.to_string(), owner.clone()));
    }

    fn emit(&self, _event: &str, _payload: Value) {}

    fn emit_handle(&self) -> EmitHandle {
        Box::new(|_, _| {})
    }
}

fn noop_settle() -> SettleCallback {
    Box::new(|_| {})
}

#[test]
fn the_shared_helper_sets_the_hold_before_it_pastes() {
    let delivery = Recorder::default();

    wake_with_hold(&delivery, "S1", &OwnerKey::Completed, "note", noop_settle()).unwrap();

    assert_eq!(delivery.events(), vec!["hold:S1", "wake:S1"]);
    assert_eq!(delivery.holds.lock().unwrap()[0].1, OwnerKey::Completed);
}

#[test]
fn a_failed_paste_is_reported_to_the_caller() {
    let delivery = Recorder {
        fail_paste: true,
        ..Default::default()
    };

    let result = wake_with_hold(&delivery, "S1", &OwnerKey::Completed, "note", noop_settle());

    assert!(result.is_err());
}

fn db_with_pending(session: &str) -> SharedDb {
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
                body: "hello".into(),
                depth: 1,
                dedup_key: "k-m1".into(),
                agent_consumed_at: None,
                human_seen_at: None,
                created_at: 1,
            })
            .unwrap();
    }
    db
}

#[test]
fn the_idle_drain_holds_the_target_before_it_pastes() {
    let db = db_with_pending("S1");
    let delivery = Recorder::default();

    let woken = drain_idle(&db, &delivery, "S1", true);

    assert_eq!(woken, 1);
    assert_eq!(delivery.events(), vec!["hold:S1", "wake:S1"]);
}

#[test]
fn the_rename_delivery_holds_the_target_before_it_pastes() {
    let db = db_with_pending("S1");
    db.lock()
        .unwrap()
        .create_workspace("W1", "w", "/tmp/repo")
        .unwrap();
    db.lock()
        .unwrap()
        .create_session(&crate::ctl::fake_host::session_row("S1", "W1", "named"))
        .unwrap();
    let agents = AgentRuntimeState::bootstrap().unwrap();
    agents.register_session("S1", AgentId::codex());
    let delivery = Recorder::default();

    deliver_rename(&db, &delivery, &agents, "S1");

    assert_eq!(delivery.events(), vec!["hold:S1", "wake:S1"]);
}

#[test]
fn a_worktree_outcome_note_holds_the_idle_requester_before_it_pastes() {
    let gate = crate::mcp::worktree_sessions::WorktreeGateState::default();
    let agents = AgentRuntimeState::bootstrap().unwrap();
    agents.record_activity("A", "idle", None);
    let delivery = Recorder::default();

    crate::mcp::worktree_sessions::notify_outcome(
        &gate,
        &delivery,
        &agents,
        "A",
        "R1",
        &crate::mcp::worktree_sessions::WorktreeRequestState::Denied,
    );

    assert_eq!(delivery.events(), vec!["hold:A", "wake:A"]);
}

struct HeldAfterHold {
    inner: Recorder,
    held: Mutex<bool>,
}

impl SessionDelivery for HeldAfterHold {
    fn wake_idle(&self, session_id: &str, note: &str, on_settled: SettleCallback) -> Result<()> {
        self.inner.wake_idle(session_id, note, on_settled)
    }

    fn ready_for_wake(&self, session_id: &str) -> Option<OwnerKey> {
        if *self.held.lock().unwrap() {
            None
        } else {
            self.inner.ready_for_wake(session_id)
        }
    }

    fn hold_wake(&self, session_id: &str, owner: &OwnerKey) {
        *self.held.lock().unwrap() = true;
        self.inner.hold_wake(session_id, owner);
    }

    fn emit(&self, _event: &str, _payload: Value) {}

    fn emit_handle(&self) -> EmitHandle {
        Box::new(|_, _| {})
    }
}

#[test]
fn the_drain_delivers_nothing_while_a_send_holds_the_target() {
    let db = db_with_pending("S1");
    let delivery = HeldAfterHold {
        inner: Recorder::default(),
        held: Mutex::new(false),
    };

    wake_with_hold(
        &delivery,
        "S1",
        &OwnerKey::Completed,
        "typed",
        noop_settle(),
    )
    .unwrap();
    let woken = drain_idle(&db, &delivery, "S1", true);

    assert_eq!(woken, 0);
    assert_eq!(delivery.inner.events(), vec!["hold:S1", "wake:S1"]);
    assert_eq!(
        db.lock()
            .unwrap()
            .cross_session_undelivered_for("S1")
            .unwrap()
            .len(),
        1,
        "the note stays queued until the hold ends"
    );
}
