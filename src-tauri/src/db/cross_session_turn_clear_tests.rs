// Contract for the revised clear rule (design D8 "Clear (revised ...)", task 7.4), at the
// AgentRuntimeState + DB level, composing the steps the delivery, hook and PTY paths will:
//
//   agents::state::TurnStream { Hooks, RootStatus }
//   AgentRuntimeState:
//     begin_turn(session, &OwnerKey, TurnStream) / end_turn(session, &OwnerKey, TurnStream)
//         one ordered counter per owner. Only the session's own stream counts: Claude Code
//         reads Hooks (UserPromptSubmit / top-level Stop), Codex reads RootStatus (Working /
//         turn end). A call on the other stream, or for NoOwner, changes nothing.
//         begin_turn adds 1 to the counter; end_turn of turn T (T = the counter now) clears
//         the owner's notes whose `clear_after <= T`.
//     current_turn(session, &OwnerKey) -> usize
//         turns the owner's stream has started so far (0 for a new owner).
//     note_consumed_at(session, &OwnerKey, &[String], clear_after) -> bool
//         like `note_consumed`, recording the turn that processes the ids: a wake passes
//         `current_turn + 1` read at the readiness decision, `read_messages` passes `current_turn`.
use super::*;
use crate::agents::AgentId;
use crate::agents::state::{AgentRuntimeState, OwnerIdentity, OwnerKey, TurnOwner, TurnStream};
use crate::db::{CrossSessionMessage, SharedDb};
use proptest::prelude::*;
use std::sync::{Arc, Mutex};

const SESSION: &str = "target";

fn key(leader: i32, start: u64) -> OwnerKey {
    OwnerKey::Group {
        leader,
        start: Some(start),
    }
}

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

struct World {
    db: SharedDb,
    state: AgentRuntimeState,
    pty: String,
    own: TurnStream,
    other: TurnStream,
}

impl World {
    fn claude() -> Self {
        Self::new(
            AgentId::claude_code(),
            TurnStream::Hooks,
            TurnStream::RootStatus,
        )
    }

    fn codex() -> Self {
        Self::new(AgentId::codex(), TurnStream::RootStatus, TurnStream::Hooks)
    }

    fn new(agent: AgentId, own: TurnStream, other: TurnStream) -> Self {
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
        state.register_session(SESSION, agent);
        state.mark_live(SESSION, "pty-1");
        Self {
            db,
            state,
            pty: "pty-1".into(),
            own,
            other,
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
        let mut out: Vec<String> = self
            .db
            .lock()
            .unwrap()
            .cross_session_undelivered_for(SESSION)
            .unwrap()
            .into_iter()
            .map(|m| m.id)
            .collect();
        out.sort();
        out
    }

    fn requeue(&self, released: &[String]) {
        self.db
            .lock()
            .unwrap()
            .requeue_cross_session_messages(released)
            .unwrap();
    }

    fn owner(&self, leader: i32, start: u64) -> OwnerKey {
        let mut released =
            self.state
                .record_turn_owner(SESSION, &self.pty, TurnOwner::Group(leader));
        released.extend(self.state.record_owner_identity(
            SESSION,
            &self.pty,
            OwnerIdentity {
                leader_start: Some(start),
                agent_pids: vec![leader as u32],
            },
        ));
        self.requeue(&released);
        key(leader, start)
    }

    fn note(&self, owner: &OwnerKey, id: &str, clear_after: usize) {
        let batch = ids(&[id]);
        self.db
            .lock()
            .unwrap()
            .mark_cross_session_agent_consumed(&batch, 100, 3600)
            .unwrap();
        if !self
            .state
            .note_consumed_at(SESSION, owner, &batch, clear_after)
        {
            self.requeue(&batch);
        }
    }

    fn wake_decision(&self, owner: &OwnerKey) -> usize {
        self.state.current_turn(SESSION, owner) + 1
    }

    fn read(&self, owner: &OwnerKey, id: &str) {
        self.note(owner, id, self.state.current_turn(SESSION, owner));
    }

    fn start(&self, owner: &OwnerKey) {
        self.state.begin_turn(SESSION, owner, self.own);
    }

    fn end(&self, owner: &OwnerKey) {
        self.state.end_turn(SESSION, owner, self.own);
    }

    fn completed_turns(&self, owner: &OwnerKey, count: usize) {
        for _ in 0..count {
            self.start(owner);
            self.end(owner);
        }
    }

    fn pty_ends(&self) {
        let released = self
            .state
            .mark_dead_if_notes(SESSION, &self.pty)
            .unwrap_or_default();
        self.requeue(&released);
    }

    fn new_pty(&mut self, pty: &str) {
        self.pty = pty.into();
        self.state.mark_live(SESSION, pty);
    }
}

#[test]
fn a_wake_processed_by_the_turn_its_prompt_started_stays_consumed() {
    let w = World::claude();
    w.seed("m1");
    let o = w.owner(801, 5);
    w.completed_turns(&o, 4);
    let clear_after = w.wake_decision(&o);
    w.start(&o);
    w.note(&o, "m1", clear_after);

    w.end(&o);
    w.pty_ends();

    assert_eq!(w.pending(), Vec::<String>::new());
}

#[test]
fn a_message_read_during_a_turn_stays_consumed_after_that_turn_ends() {
    let w = World::claude();
    w.seed("m1");
    let o = w.owner(801, 5);
    w.completed_turns(&o, 2);
    w.start(&o);
    w.read(&o, "m1");

    w.end(&o);
    w.pty_ends();

    assert_eq!(w.pending(), Vec::<String>::new());
}

#[test]
fn a_codex_wake_clears_at_its_own_turn_end() {
    let w = World::codex();
    w.seed("m1");
    let o = w.owner(960, 7);
    w.completed_turns(&o, 2);
    let clear_after = w.wake_decision(&o);
    w.start(&o);
    w.note(&o, "m1", clear_after);

    w.end(&o);
    w.pty_ends();

    assert_eq!(w.pending(), Vec::<String>::new());
}

#[test]
fn a_wake_noted_before_its_prompt_starts_is_kept_by_the_previous_turn_end() {
    let w = World::claude();
    w.seed("m1");
    let o = w.owner(801, 5);
    w.completed_turns(&o, 2);
    let clear_after = w.wake_decision(&o);
    w.note(&o, "m1", clear_after);

    w.end(&o);
    w.pty_ends();

    assert_eq!(w.pending(), ids(&["m1"]));
}

#[test]
fn a_note_taken_after_the_turn_started_is_kept_by_a_late_turn_end_of_the_other_stream() {
    let w = World::claude();
    w.seed("m2");
    let o = w.owner(801, 5);
    w.completed_turns(&o, 1);
    let clear_after = w.wake_decision(&o);
    w.start(&o);
    w.note(&o, "m2", clear_after);

    w.state.end_turn(SESSION, &o, w.other);
    w.pty_ends();

    assert_eq!(w.pending(), ids(&["m2"]));
}

#[test]
fn a_codex_note_is_not_cleared_by_a_hook_stop() {
    let w = World::codex();
    w.seed("m1");
    let o = w.owner(960, 7);
    let clear_after = w.wake_decision(&o);
    w.start(&o);
    w.note(&o, "m1", clear_after);

    w.state.end_turn(SESSION, &o, w.other);
    w.pty_ends();

    assert_eq!(w.pending(), ids(&["m1"]));
}

#[derive(Debug, Clone)]
enum Step {
    Decide,
    Settle,
    Read,
    TurnStart,
    TurnEnd,
    OtherStreamEnd,
    ChangeOwner,
    Eof,
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        3 => Just(Step::Decide),
        3 => Just(Step::Settle),
        2 => Just(Step::Read),
        3 => Just(Step::TurnStart),
        3 => Just(Step::TurnEnd),
        1 => Just(Step::OtherStreamEnd),
        1 => Just(Step::ChangeOwner),
        1 => Just(Step::Eof),
    ]
}

struct Consumption {
    message: String,
    owner: Option<u32>,
    processing_turn: usize,
    at: usize,
}

struct TurnEnd {
    owner: u32,
    ended: usize,
    at: usize,
}

fn pid_of(owner: u32) -> i32 {
    800 + owner as i32
}

fn key_of(owner: Option<u32>) -> OwnerKey {
    owner.map_or(OwnerKey::NoOwner, |o| key(pid_of(o), 10_000_000 + o as u64))
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn a_message_whose_processing_turn_ended_stays_consumed_when_the_owner_is_gone(
        steps in proptest::collection::vec(step(), 1..40)
    ) {
        let mut w = World::claude();
        let all: Vec<String> = (0..6).map(|i| format!("m{i}")).collect();
        for id in &all {
            w.seed(id);
        }
        let mut owner: Option<u32> = None;
        let mut next_owner = 1u32;
        let mut started: std::collections::HashMap<u32, usize> = Default::default();
        let mut in_flight: Option<(String, Option<u32>, usize)> = None;
        let mut ends: Vec<TurnEnd> = Vec::new();
        let mut consumptions: Vec<Consumption> = Vec::new();
        let mut ptys = 1;

        for (at, s) in steps.iter().enumerate() {
            match s {
                Step::Decide => {
                    if in_flight.is_none()
                        && let Some(id) = w.pending().into_iter().next()
                    {
                        let turns = owner.map_or(0, |o| started.get(&o).copied().unwrap_or(0));
                        in_flight = Some((id, owner, turns + 1));
                    }
                }
                Step::Settle => {
                    if let Some((id, decided_for, processing_turn)) = in_flight.take() {
                        w.note(&key_of(decided_for), &id, processing_turn);
                        consumptions.push(Consumption { message: id, owner: decided_for, processing_turn, at });
                    }
                }
                Step::Read => {
                    let skip = in_flight.as_ref().map(|(id, _, _)| id);
                    if let Some(id) = w.pending().into_iter().find(|id| Some(id) != skip) {
                        let turns = owner.map_or(0, |o| started.get(&o).copied().unwrap_or(0));
                        w.read(&key_of(owner), &id);
                        consumptions.push(Consumption { message: id, owner, processing_turn: turns, at });
                    }
                }
                Step::TurnStart => {
                    w.start(&key_of(owner));
                    if let Some(o) = owner {
                        *started.entry(o).or_default() += 1;
                    }
                }
                Step::TurnEnd => {
                    w.end(&key_of(owner));
                    if let Some(o) = owner {
                        ends.push(TurnEnd { owner: o, ended: started.get(&o).copied().unwrap_or(0), at });
                    }
                }
                Step::OtherStreamEnd => {
                    w.state.end_turn(SESSION, &key_of(owner), w.other);
                }
                Step::ChangeOwner => {
                    let fresh = next_owner;
                    next_owner += 1;
                    w.owner(pid_of(fresh), 10_000_000 + fresh as u64);
                    owner = Some(fresh);
                }
                Step::Eof => {
                    w.pty_ends();
                    ptys += 1;
                    w.new_pty(&format!("pty-{ptys}"));
                    owner = None;
                }
            }
        }
        w.pty_ends();

        let pending = w.pending();
        for message in &all {
            let Some(latest) = consumptions.iter().rev().find(|c| &c.message == message) else {
                continue;
            };
            let processed = latest.owner.is_some_and(|o| {
                ends.iter().any(|e| e.owner == o && e.at > latest.at && e.ended >= latest.processing_turn)
            });
            prop_assert!(
                !processed || !pending.contains(message),
                "{message} was processed by a turn that ended but is pending again (steps: {steps:?})"
            );
        }
    }
}
