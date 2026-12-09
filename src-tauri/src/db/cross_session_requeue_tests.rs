// Contract for the per-owner notes (tasks 5.3-5.5), exercised here at the AgentRuntimeState + DB level.
// The tests compose the same steps the delivery and hook paths will: mark in the DB, then note under the
// owner key captured with the readiness decision; a refused note, a replaced owner, an ended owner, a
// dead PTY or a stale owner hands back message ids that are requeued with
// `Database::requeue_cross_session_messages`.
//
//   agents::state::OwnerKey { Group { leader: i32, start: Option<u64> }, Completed, NoOwner }
//   AgentRuntimeState:
//     note_consumed(session, &OwnerKey, &[String]) -> bool
//         true and the ids are noted (numbered from 0 in call order) only when the key equals the
//         session's current owner key; NoOwner equals "no owner recorded"; a dead session refuses.
//     begin_turn / end_turn(session, &OwnerKey, TurnStream), note_consumed_at(.., clear_after)
//         the revised clear rule (D8): see cross_session_turn_clear_tests.rs. A turn end of T clears
//         the notes with `clear_after <= T`; `consume` here notes like `read_messages` (the turn in
//         progress).
//     record_turn_owner(..) / record_owner_identity(..) -> Vec<String>
//         ids released by a replaced owner (a different leader pid or start time) plus any NoOwner
//         notes; recording the same owner again releases nothing and keeps its notes.
//     end_owner(session, &[u32]) -> Vec<String>
//         when the ancestors contain the owner's leader pid: clears the owner and returns all its
//         notes; otherwise returns nothing and changes nothing.
//     stale_owner_notes() -> Vec<(String, Vec<String>)>
//         sessions whose owner leader pid no longer has the recorded start time: returns their notes
//         and clears the owner. Sessions with nothing noted are omitted.
//     mark_dead_if_notes(session, pty_id) -> Vec<String>
//         what `mark_dead_if` hands back once it returns the removed LivePty (task 5.3): every note,
//         NoOwner ones included, of the PTY it removed; nothing for a stale pty_id.
//   pty::requeue_off_reader(db, emit, session, ids)
//         returns at once; a spawned thread requeues and emits `crossmsg:agent-consumed`.
use super::*;
use crate::agents::AgentId;
use crate::agents::state::{AgentRuntimeState, OwnerIdentity, OwnerKey, TurnOwner, TurnStream};
use crate::db::{CrossSessionMessage, SharedDb};
use crate::mcp::delivery::test_support::MockDelivery;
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
        state.mark_live(SESSION, "pty-1");
        Self {
            db,
            state,
            pty: "pty-1".into(),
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

    fn consume(&self, owner: &OwnerKey, id: &str) {
        self.consume_for_turn(owner, id, self.state.current_turn(SESSION, owner));
    }

    fn consume_for_turn(&self, owner: &OwnerKey, id: &str, clear_after: usize) {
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

    fn turn(&self, owner: &OwnerKey) {
        self.state.begin_turn(SESSION, owner, TurnStream::Hooks);
        self.state.end_turn(SESSION, owner, TurnStream::Hooks);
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
fn a_message_consumed_before_the_session_died_is_pending_again() {
    let w = World::new();
    w.seed("m1");
    let o = w.owner(801, 5);
    w.consume(&o, "m1");

    w.pty_ends();

    assert_eq!(w.pending(), ids(&["m1"]));
}

#[test]
fn a_message_whose_turn_ended_stays_consumed() {
    let w = World::new();
    w.seed("m1");
    let o = w.owner(801, 5);
    w.consume(&o, "m1");
    w.turn(&o);

    w.pty_ends();

    assert_eq!(w.pending(), Vec::<String>::new());
}

#[test]
fn a_drain_after_the_stop_of_the_same_second_is_still_tracked() {
    let w = World::new();
    w.seed("m1");
    let o = w.owner(801, 5);
    w.turn(&o);
    w.consume(&o, "m1");

    w.pty_ends();

    assert_eq!(w.pending(), ids(&["m1"]));
}

#[test]
fn a_killed_and_relaunched_agent_gets_the_message_again() {
    let w = World::new();
    w.seed("m1");
    let old = w.owner(801, 5);
    w.consume(&old, "m1");

    let new = w.owner(960, 9);
    assert_eq!(
        w.pending(),
        ids(&["m1"]),
        "released when the new owner is recorded"
    );

    w.turn(&new);
    assert_eq!(
        w.pending(),
        ids(&["m1"]),
        "the new owner's turn end does not mark it processed"
    );
    assert_eq!(
        w.state
            .mark_dead_if_notes(SESSION, &w.pty)
            .unwrap_or_default(),
        Vec::<String>::new()
    );
}

#[cfg(target_os = "linux")]
#[test]
fn a_dead_owner_is_found_by_the_sweep_and_a_live_one_is_not() {
    let w = World::new();
    w.seed("m1");
    let me = std::process::id() as i32;
    let real_start = crate::platform_proc::start_time_of(me as u32).unwrap();
    let dead = w.owner(me, real_start + 1);
    w.consume(&dead, "m1");
    w.state.register_session("alive", AgentId::claude_code());
    w.state.mark_live("alive", "pty-9");
    w.state
        .record_turn_owner("alive", "pty-9", TurnOwner::Group(me));
    w.state.record_owner_identity(
        "alive",
        "pty-9",
        OwnerIdentity {
            leader_start: Some(real_start),
            agent_pids: vec![me as u32],
        },
    );
    w.state
        .note_consumed("alive", &key(me, real_start), &ids(&["m-alive"]));

    let swept = w.state.stale_owner_notes();

    assert_eq!(swept, vec![(SESSION.to_string(), ids(&["m1"]))]);
}

#[test]
fn a_background_completion_that_records_the_same_owner_again_releases_nothing() {
    let w = World::new();
    w.seed("m1");
    let o = w.owner(801, 5);
    w.consume(&o, "m1");

    w.owner(801, 5);
    w.pty_ends();

    assert_eq!(w.pending(), ids(&["m1"]));
}

#[test]
fn a_wake_that_settles_after_the_owner_ended_is_requeued_at_once() {
    let w = World::new();
    w.seed("m1");
    let decided_for = w.owner(801, 5);
    let released = w.state.end_owner(SESSION, &[801, 500]);
    w.requeue(&released);

    w.consume(&decided_for, "m1");

    assert_eq!(w.pending(), ids(&["m1"]));
}

#[test]
fn history_from_an_earlier_pty_is_never_requeued() {
    let mut w = World::new();
    w.seed("m1");
    w.seed("m2");
    let first = w.owner(801, 5);
    w.consume(&first, "m1");
    w.turn(&first);
    w.pty_ends();
    w.new_pty("pty-2");
    let second = w.owner(960, 9);
    w.consume(&second, "m2");

    w.pty_ends();

    assert_eq!(w.pending(), ids(&["m2"]));
}

#[test]
fn a_note_taken_after_the_turn_started_is_kept_by_a_late_turn_end_of_the_other_stream() {
    let w = World::new();
    w.seed("m2");
    let o = w.owner(801, 5);
    w.turn(&o);
    let clear_after = w.state.current_turn(SESSION, &o) + 1;
    w.state.begin_turn(SESSION, &o, TurnStream::Hooks);
    w.consume_for_turn(&o, "m2", clear_after);

    w.state.end_turn(SESSION, &o, TurnStream::RootStatus);
    w.pty_ends();

    assert_eq!(w.pending(), ids(&["m2"]));
}

#[test]
fn a_consumption_before_any_owner_is_recorded_is_requeued_when_the_pty_ends() {
    let w = World::new();
    w.seed("m1");
    w.consume(&OwnerKey::NoOwner, "m1");

    w.pty_ends();

    assert_eq!(w.pending(), ids(&["m1"]));
}

#[test]
fn a_consumption_before_any_owner_is_recorded_is_requeued_when_an_owner_appears() {
    let w = World::new();
    w.seed("m1");
    w.consume(&OwnerKey::NoOwner, "m1");

    w.owner(801, 5);

    assert_eq!(w.pending(), ids(&["m1"]));
}

#[test]
fn a_late_session_end_from_the_previous_process_does_not_end_the_new_owner() {
    let w = World::new();
    w.seed("m1");
    w.owner(801, 5);
    let new = w.owner(960, 9);
    w.consume(&new, "m1");

    let released = w.state.end_owner(SESSION, &[801, 500]);
    w.pty_ends();

    assert_eq!(released, Vec::<String>::new());
    assert_eq!(
        w.pending(),
        ids(&["m1"]),
        "the new owner's note survived until the PTY ended"
    );
}

#[test]
fn a_session_end_for_a_clear_or_resume_does_not_disarm() {
    use crate::hooks::events::disarms_on_session_end;

    assert!(!disarms_on_session_end(true, Some("clear")));
    assert!(!disarms_on_session_end(true, Some("resume")));
    assert!(disarms_on_session_end(true, Some("other")));
}

#[test]
fn a_requeued_message_is_delivered_in_a_wake_note_after_resume() {
    let mut w = World::new();
    w.seed("m1");
    let o = w.owner(801, 5);
    w.consume(&o, "m1");
    w.pty_ends();
    w.new_pty("pty-2");
    let mock = MockDelivery::new(false);

    let pasted = crate::mcp::delivery::drain_idle(&w.db, &mock, SESSION, true);

    assert_eq!(pasted, 1);
    assert!(mock.last_note().unwrap().contains("body of m1"));
}

#[derive(Debug, Clone)]
enum Step {
    Decide,
    Settle,
    Read,
    TurnStart,
    TurnEnd,
    ChangeOwner { with_end: bool },
    SessionEnd,
    LateSessionEnd,
    Eof,
    Sweep,
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        3 => Just(Step::Decide),
        3 => Just(Step::Settle),
        2 => Just(Step::Read),
        3 => Just(Step::TurnStart),
        3 => Just(Step::TurnEnd),
        2 => any::<bool>().prop_map(|with_end| Step::ChangeOwner { with_end }),
        1 => Just(Step::SessionEnd),
        1 => Just(Step::LateSessionEnd),
        1 => Just(Step::Eof),
        1 => Just(Step::Sweep),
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
    fn nothing_consumed_after_the_last_turn_end_of_a_gone_owner_stays_consumed(
        steps in proptest::collection::vec(step(), 1..40)
    ) {
        let mut w = World::new();
        let all: Vec<String> = (0..6).map(|i| format!("m{i}")).collect();
        for id in &all {
            w.seed(id);
        }
        let mut owner: Option<u32> = None;
        let mut next_owner = 1u32;
        let mut previous_owner: Option<u32> = None;
        let mut in_flight: Option<(String, OwnerKey, Option<u32>, usize)> = None;
        let mut started: std::collections::HashMap<u32, usize> = Default::default();
        let mut ends: Vec<TurnEnd> = Vec::new();
        let mut consumptions: Vec<Consumption> = Vec::new();
        let mut ptys = 1;

        let next_pending = |w: &World, skip: Option<&String>| {
            w.pending().into_iter().find(|id| Some(id) != skip)
        };

        for (at, s) in steps.iter().enumerate() {
            match s {
                Step::Decide => {
                    if in_flight.is_none()
                        && let Some(id) = next_pending(&w, None)
                    {
                        let turns = owner.map_or(0, |o| started.get(&o).copied().unwrap_or(0));
                        in_flight = Some((id, key_of(owner), owner, turns + 1));
                    }
                }
                Step::Settle => {
                    if let Some((id, k, decided_for, processing_turn)) = in_flight.take() {
                        w.consume_for_turn(&k, &id, processing_turn);
                        consumptions.push(Consumption { message: id, owner: decided_for, processing_turn, at });
                    }
                }
                Step::Read => {
                    let skip = in_flight.as_ref().map(|(id, _, _, _)| id);
                    if let Some(id) = next_pending(&w, skip) {
                        let turns = owner.map_or(0, |o| started.get(&o).copied().unwrap_or(0));
                        w.consume(&key_of(owner), &id);
                        consumptions.push(Consumption { message: id, owner, processing_turn: turns, at });
                    }
                }
                Step::TurnStart => {
                    w.state.begin_turn(SESSION, &key_of(owner), TurnStream::Hooks);
                    if let Some(o) = owner {
                        *started.entry(o).or_default() += 1;
                    }
                }
                Step::TurnEnd => {
                    w.state.end_turn(SESSION, &key_of(owner), TurnStream::Hooks);
                    if let Some(o) = owner {
                        ends.push(TurnEnd { owner: o, ended: started.get(&o).copied().unwrap_or(0), at });
                    }
                }
                Step::ChangeOwner { with_end } => {
                    if *with_end && let Some(o) = owner {
                        let released = w.state.end_owner(SESSION, &[pid_of(o) as u32, 1]);
                        w.requeue(&released);
                    }
                    previous_owner = owner;
                    let fresh = next_owner;
                    next_owner += 1;
                    w.owner(pid_of(fresh), 10_000_000 + fresh as u64);
                    owner = Some(fresh);
                }
                Step::SessionEnd => {
                    if let Some(o) = owner {
                        let released = w.state.end_owner(SESSION, &[pid_of(o) as u32, 1]);
                        w.requeue(&released);
                        previous_owner = owner;
                        owner = None;
                    }
                }
                Step::LateSessionEnd => {
                    if let Some(old) = previous_owner.filter(|p| Some(*p) != owner) {
                        let released = w.state.end_owner(SESSION, &[pid_of(old) as u32, 1]);
                        w.requeue(&released);
                    }
                }
                Step::Eof => {
                    w.pty_ends();
                    ptys += 1;
                    w.new_pty(&format!("pty-{ptys}"));
                    owner = None;
                    previous_owner = None;
                }
                Step::Sweep => {
                    for (_, released) in w.state.stale_owner_notes() {
                        w.requeue(&released);
                    }
                    if owner.is_some() {
                        previous_owner = owner;
                        owner = None;
                    }
                }
            }
        }
        w.pty_ends();

        let pending = w.pending();
        for message in all.iter().filter(|id| !pending.contains(id)) {
            let processed = consumptions.iter().rev().find(|c| &c.message == message).is_some_and(|c| {
                c.owner.is_some_and(|o| {
                    ends.iter().any(|e| e.owner == o && e.at > c.at && e.ended >= c.processing_turn)
                })
            });
            prop_assert!(
                processed,
                "{message} stays consumed after its owner is gone without its processing turn ending after it (steps: {steps:?})"
            );
        }
    }
}
