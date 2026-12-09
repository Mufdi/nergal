// Contract: `drain_idle` reserves a wake turn only when it will paste (after the in-flight mark and
// a non-empty pending queue), and gives the reservation back through
// `SessionDelivery::wake_turn_release_handle` -> `AgentRuntimeState::release_wake_turn` when the
// paste or the submit fails. A drain that pastes nothing never moves `reserved_turn`, so a message's
// `clear_after` is the turn that really processes it and survives the PTY ending as consumed.
use super::*;
use crate::agents::AgentId;
use crate::agents::state::{AgentRuntimeState, OwnerIdentity, OwnerKey, TurnOwner, TurnStream};
use crate::db::{CrossSessionMessage, CrossSessionThread, Database, SharedDb};
use proptest::prelude::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const PTY: &str = "pty-1";

#[derive(Clone, Copy, PartialEq)]
enum Wake {
    PasteFails,
    SubmitFails,
    Lands,
}

struct Delivery {
    state: AgentRuntimeState,
    owner: OwnerKey,
    ready: AtomicBool,
    wake: Mutex<Wake>,
}

impl SessionDelivery for Delivery {
    fn wake_idle(
        &self,
        _session_id: &str,
        _note: &str,
        on_settled: SettleCallback,
    ) -> anyhow::Result<()> {
        match *self.wake.lock().unwrap() {
            Wake::PasteFails => anyhow::bail!("paste failed"),
            Wake::SubmitFails => on_settled(false),
            Wake::Lands => on_settled(true),
        }
        Ok(())
    }

    fn ready_for_wake(&self, _session_id: &str) -> Option<OwnerKey> {
        self.ready
            .load(Ordering::SeqCst)
            .then(|| self.owner.clone())
    }

    fn reserve_wake_turn(&self, session_id: &str, owner: &OwnerKey) -> usize {
        self.state.reserve_wake_turn(session_id, owner)
    }

    fn note_handle(&self) -> NoteHandle {
        let state = self.state.clone();
        Box::new(move |sid, owner, ids, clear_after| {
            state.note_consumed_at(sid, owner, ids, clear_after)
        })
    }

    fn wake_turn_release_handle(&self) -> ReleaseHandle {
        let state = self.state.clone();
        Box::new(move |sid, owner, turn| state.release_wake_turn(sid, owner, turn))
    }

    fn emit(&self, _event: &str, _payload: serde_json::Value) {}

    fn emit_handle(&self) -> EmitHandle {
        Box::new(|_, _| {})
    }
}

struct World {
    db: SharedDb,
    state: AgentRuntimeState,
    delivery: Delivery,
    session: String,
    stream: TurnStream,
}

impl World {
    fn new(session: &str) -> Self {
        Self::with_agent(session, AgentId::claude_code(), TurnStream::Hooks)
    }

    fn codex(session: &str) -> Self {
        Self::with_agent(session, AgentId::codex(), TurnStream::RootStatus)
    }

    fn with_agent(session: &str, agent: AgentId, stream: TurnStream) -> Self {
        let db: SharedDb = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
        db.lock()
            .unwrap()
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
        let state = AgentRuntimeState::bootstrap().unwrap();
        state.register_session(session, agent);
        state.mark_live(session, PTY);
        state.record_turn_owner(session, PTY, TurnOwner::Group(801));
        state.record_owner_identity(
            session,
            PTY,
            OwnerIdentity {
                leader_start: Some(5),
                agent_pids: vec![801],
            },
        );
        let owner = OwnerKey::Group {
            leader: 801,
            start: Some(5),
        };
        let delivery = Delivery {
            state: state.clone(),
            owner,
            ready: AtomicBool::new(true),
            wake: Mutex::new(Wake::Lands),
        };
        Self {
            db,
            state,
            delivery,
            session: session.into(),
            stream,
        }
    }

    fn seed(&self, id: &str) {
        self.db
            .lock()
            .unwrap()
            .insert_cross_session_message(&CrossSessionMessage {
                id: id.into(),
                thread_id: "t1".into(),
                from_session: "sender".into(),
                to_session: self.session.clone(),
                body: format!("body of {id}"),
                depth: 1,
                dedup_key: format!("k-{id}"),
                agent_consumed_at: None,
                human_seen_at: None,
                created_at: 1,
            })
            .unwrap();
    }

    fn pending(&self) -> Vec<String> {
        self.db
            .lock()
            .unwrap()
            .cross_session_undelivered_for(&self.session)
            .unwrap()
            .into_iter()
            .map(|m| m.id)
            .collect()
    }

    fn drain(&self) -> usize {
        drain_idle(&self.db, &self.delivery, &self.session, true)
    }

    fn set_ready(&self, ready: bool) {
        self.delivery.ready.store(ready, Ordering::SeqCst);
    }

    fn set_wake(&self, wake: Wake) {
        *self.delivery.wake.lock().unwrap() = wake;
    }

    fn turn(&self) {
        self.state
            .begin_turn(&self.session, &self.delivery.owner, self.stream);
        self.state
            .end_turn(&self.session, &self.delivery.owner, self.stream);
    }

    fn pty_ends(&self) {
        let released = self
            .state
            .mark_dead_if_notes(&self.session, PTY)
            .unwrap_or_default();
        self.db
            .lock()
            .unwrap()
            .requeue_cross_session_messages(&released)
            .unwrap();
    }

    fn deliver_process_and_close(&self) {
        self.seed("m1");
        assert_eq!(self.drain(), 1, "the seeded message is pasted");
        self.turn();
        self.pty_ends();
    }
}

#[test]
fn a_message_drained_after_empty_drains_stays_consumed_once_its_turn_ends() {
    let w = World::new("wrd-empty-drains");
    for _ in 0..3 {
        assert_eq!(w.drain(), 0);
    }

    w.deliver_process_and_close();

    assert!(w.pending().is_empty());
}

#[test]
fn a_drain_while_the_session_is_not_ready_reserves_nothing() {
    let w = World::new("wrd-not-ready");
    w.set_ready(false);
    for _ in 0..3 {
        assert_eq!(w.drain(), 0);
    }
    w.set_ready(true);

    w.deliver_process_and_close();

    assert!(w.pending().is_empty());
}

#[test]
fn a_drain_skipped_because_a_wake_is_in_flight_reserves_nothing() {
    let sid = "wrd-in-flight";
    let w = World::new(sid);
    w.seed("m1");
    assert!(try_mark_in_flight(sid));
    for _ in 0..3 {
        assert_eq!(w.drain(), 0);
    }
    clear_in_flight(sid);

    assert_eq!(w.drain(), 1);
    w.turn();
    w.pty_ends();

    assert!(w.pending().is_empty());
}

#[test]
fn a_paste_failure_releases_its_reservation_so_the_retry_is_processed_by_the_first_turn() {
    let w = World::new("wrd-paste-fails");
    w.seed("m1");
    w.set_wake(Wake::PasteFails);
    assert_eq!(w.drain(), 0);
    w.set_wake(Wake::Lands);

    assert_eq!(w.drain(), 1);
    w.turn();
    w.pty_ends();

    assert!(w.pending().is_empty());
}

#[test]
fn a_submit_failure_releases_its_reservation_so_the_retry_is_processed_by_the_first_turn() {
    let w = World::new("wrd-submit-fails");
    w.seed("m1");
    w.set_wake(Wake::SubmitFails);
    assert_eq!(w.drain(), 1);
    assert_eq!(w.pending(), vec!["m1".to_string()]);
    w.set_wake(Wake::Lands);

    assert_eq!(w.drain(), 1);
    w.turn();
    w.pty_ends();

    assert!(w.pending().is_empty());
}

#[test]
fn a_codex_message_drained_after_empty_drains_stays_consumed_once_its_turn_ends() {
    let w = World::codex("wrd-codex-empty-drains");
    for _ in 0..3 {
        assert_eq!(w.drain(), 0);
    }

    w.deliver_process_and_close();

    assert!(w.pending().is_empty());
}

fn reservation_world(session: &str) -> World {
    World::new(session)
}

#[test]
fn releasing_the_latest_reservation_makes_the_next_one_reuse_its_number() {
    let w = reservation_world("wrd-release-latest");
    let owner = w.delivery.owner.clone();
    let first = w.state.reserve_wake_turn(&w.session, &owner);

    w.state.release_wake_turn(&w.session, &owner, first);

    assert_eq!(w.state.reserve_wake_turn(&w.session, &owner), first);
}

#[test]
fn releasing_an_older_reservation_does_nothing_when_a_later_one_exists() {
    let w = reservation_world("wrd-release-older");
    let owner = w.delivery.owner.clone();
    let first = w.state.reserve_wake_turn(&w.session, &owner);
    let second = w.state.reserve_wake_turn(&w.session, &owner);

    w.state.release_wake_turn(&w.session, &owner, first);

    assert_eq!(w.state.reserve_wake_turn(&w.session, &owner), second + 1);
}

#[test]
fn releasing_for_a_different_owner_does_nothing() {
    let w = reservation_world("wrd-release-other-owner");
    let owner = w.delivery.owner.clone();
    let first = w.state.reserve_wake_turn(&w.session, &owner);
    let stranger = OwnerKey::Group {
        leader: 900,
        start: Some(9),
    };

    w.state.release_wake_turn(&w.session, &stranger, first);

    assert_eq!(w.state.reserve_wake_turn(&w.session, &owner), first + 1);
}

#[derive(Debug, Clone, Copy)]
enum Step {
    EmptyDrain,
    NotReadyDrain,
    Turn,
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        Just(Step::EmptyDrain),
        Just(Step::NotReadyDrain),
        Just(Step::Turn),
    ]
}

static CASE: AtomicUsize = AtomicUsize::new(0);

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn a_message_pasted_after_any_idle_activity_is_never_pending_once_its_turn_ended(
        steps in proptest::collection::vec(step(), 0..20)
    ) {
        let sid = format!("wrd-prop-{}", CASE.fetch_add(1, Ordering::SeqCst));
        let w = World::new(&sid);
        for s in steps {
            match s {
                Step::EmptyDrain => {
                    w.set_ready(true);
                    prop_assert_eq!(w.drain(), 0);
                }
                Step::NotReadyDrain => {
                    w.set_ready(false);
                    prop_assert_eq!(w.drain(), 0);
                }
                Step::Turn => w.turn(),
            }
        }
        w.set_ready(true);

        w.deliver_process_and_close();

        prop_assert!(w.pending().is_empty());
    }
}
