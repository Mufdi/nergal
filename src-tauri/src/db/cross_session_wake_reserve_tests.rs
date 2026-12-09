// Contract (task 7.8): `AgentRuntimeState::reserve_wake_turn(session, &OwnerKey) -> usize` is what
// a wake calls at its readiness decision instead of `current_turn + 1`. It returns
// `max(reserved, current) + 1` and remembers it, so two wakes decided before the first one's turn
// starts get distinct processing turns. A reservation dies with the owner's notes.
use super::*;
use crate::agents::AgentId;
use crate::agents::state::{AgentRuntimeState, OwnerIdentity, OwnerKey, TurnOwner, TurnStream};
use crate::db::{CrossSessionMessage, SharedDb};
use std::sync::{Arc, Mutex};

const SESSION: &str = "target";
const PTY: &str = "pty-1";

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

struct World {
    db: SharedDb,
    state: AgentRuntimeState,
    owner: OwnerKey,
}

impl World {
    fn new() -> Self {
        let db = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
        db.lock()
            .unwrap()
            .conn
            .execute(
                "INSERT INTO cross_session_threads
                   (id, originator_session, participants, status, max_hops, msg_count, deadline_at, created_at)
                 VALUES ('t1', 'sender', '[\"sender\",\"target\"]', 'active', 4, 0, 4000000000, 0)",
                [],
            )
            .unwrap();
        let state = AgentRuntimeState::bootstrap().unwrap();
        state.register_session(SESSION, AgentId::claude_code());
        state.mark_live(SESSION, PTY);
        state.record_turn_owner(SESSION, PTY, TurnOwner::Group(801));
        state.record_owner_identity(
            SESSION,
            PTY,
            OwnerIdentity {
                leader_start: Some(5),
                agent_pids: vec![801],
            },
        );
        Self {
            db,
            state,
            owner: OwnerKey::Group {
                leader: 801,
                start: Some(5),
            },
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
                to_session: SESSION.into(),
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
            .cross_session_undelivered_for(SESSION)
            .unwrap()
            .into_iter()
            .map(|m| m.id)
            .collect()
    }

    fn consume_and_note(&self, id: &str, clear_after: usize) {
        let batch = ids(&[id]);
        self.db
            .lock()
            .unwrap()
            .mark_cross_session_agent_consumed(&batch, 100, 3600)
            .unwrap();
        assert!(
            self.state
                .note_consumed_at(SESSION, &self.owner, &batch, clear_after)
        );
    }

    fn reserve(&self) -> usize {
        self.state.reserve_wake_turn(SESSION, &self.owner)
    }

    fn start(&self) {
        self.state
            .begin_turn(SESSION, &self.owner, TurnStream::Hooks);
    }

    fn end(&self) {
        self.state.end_turn(SESSION, &self.owner, TurnStream::Hooks);
    }

    fn pty_ends(&self) {
        let released = self
            .state
            .mark_dead_if_notes(SESSION, PTY)
            .unwrap_or_default();
        self.db
            .lock()
            .unwrap()
            .requeue_cross_session_messages(&released)
            .unwrap();
    }
}

#[test]
fn two_wakes_decided_before_the_first_turn_starts_reserve_distinct_turns() {
    let w = World::new();

    let first = w.reserve();
    let second = w.reserve();

    assert_eq!(first, 1);
    assert_eq!(second, 2);
}

#[test]
fn the_first_turns_end_clears_only_the_first_wakes_message() {
    let w = World::new();
    w.seed("m1");
    w.seed("m2");
    let first = w.reserve();
    let second = w.reserve();
    w.consume_and_note("m1", first);
    w.consume_and_note("m2", second);

    w.start();
    w.end();
    w.pty_ends();

    assert_eq!(w.pending(), ids(&["m2"]));
}

#[test]
fn both_messages_stay_consumed_once_their_own_turns_end() {
    let w = World::new();
    w.seed("m1");
    w.seed("m2");
    let first = w.reserve();
    let second = w.reserve();
    w.consume_and_note("m1", first);
    w.consume_and_note("m2", second);

    w.start();
    w.end();
    w.start();
    w.end();
    w.pty_ends();

    assert!(w.pending().is_empty());
}

#[test]
fn a_reservation_continues_from_whichever_is_higher_the_reserved_or_the_current_turn() {
    let w = World::new();
    assert_eq!(w.reserve(), 1);
    assert_eq!(w.reserve(), 2);
    assert_eq!(w.reserve(), 3);
    for _ in 0..5 {
        w.start();
        w.end();
    }

    assert_eq!(w.reserve(), 6);
}

#[test]
fn a_new_owner_starts_reserving_from_its_own_first_turn() {
    let w = World::new();
    assert_eq!(w.reserve(), 1);
    assert_eq!(w.reserve(), 2);
    w.state
        .record_turn_owner(SESSION, PTY, TurnOwner::Group(900));
    w.state.record_owner_identity(
        SESSION,
        PTY,
        OwnerIdentity {
            leader_start: Some(9),
            agent_pids: vec![900],
        },
    );
    let replacement = OwnerKey::Group {
        leader: 900,
        start: Some(9),
    };

    assert_eq!(w.state.reserve_wake_turn(SESSION, &replacement), 1);
}
