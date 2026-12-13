use super::*;
use std::time::{Duration, Instant};

const PTY: &str = "pty-1";
const TTL: Duration = Duration::from_secs(5);

fn live(session: &str) -> (AgentRuntimeState, OwnerKey) {
    let state = AgentRuntimeState::bootstrap().unwrap();
    state.register_session(session, AgentId::claude_code());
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
    let owner = state.owner_key(session);
    (state, owner)
}

#[test]
fn a_session_with_no_hold_is_not_held() {
    let (state, _) = live("S1");

    assert!(!state.wake_held_at("S1", Instant::now()));
}

#[test]
fn a_hold_blocks_the_next_wake_until_the_turn_starts() {
    let (state, owner) = live("S1");
    let now = Instant::now();

    state.hold_wake_at("S1", &owner, now, TTL);

    assert!(state.wake_held_at("S1", now));
    assert!(state.wake_held_at("S1", now + Duration::from_millis(4900)));
}

#[test]
fn the_hold_expires_after_five_seconds() {
    let (state, owner) = live("S1");
    let now = Instant::now();
    state.hold_wake_at("S1", &owner, now, TTL);

    assert!(!state.wake_held_at("S1", now + TTL));
    assert!(!state.wake_held_at("S1", now + TTL + Duration::from_millis(1)));
}

#[test]
fn a_turn_start_after_the_paste_ends_the_hold() {
    let (state, owner) = live("S1");
    let now = Instant::now();
    state.hold_wake_at("S1", &owner, now, TTL);

    state.begin_turn("S1", &owner, TurnStream::Hooks);

    assert!(!state.wake_held_at("S1", now));
}

#[test]
fn a_turn_that_started_before_the_hold_does_not_end_it() {
    let (state, owner) = live("S1");
    state.begin_turn("S1", &owner, TurnStream::Hooks);
    let now = Instant::now();

    state.hold_wake_at("S1", &owner, now, TTL);

    assert!(state.wake_held_at("S1", now));
}

#[test]
fn a_begin_turn_that_lands_before_the_hold_is_recorded_is_still_seen() {
    let (state, owner) = live("S1");
    let now = Instant::now();

    state.hold_wake_at("S1", &owner, now, TTL);
    state.begin_turn("S1", &owner, TurnStream::Hooks);
    state.begin_turn("S1", &owner, TurnStream::Hooks);

    assert!(!state.wake_held_at("S1", now));
}

#[test]
fn an_owner_change_ends_the_hold() {
    let (state, owner) = live("S1");
    let now = Instant::now();
    state.hold_wake_at("S1", &owner, now, TTL);

    state.record_turn_owner("S1", PTY, TurnOwner::Group(900));

    assert!(!state.wake_held_at("S1", now));
}

#[test]
fn releasing_the_notes_of_a_session_ends_the_hold() {
    let (state, owner) = live("S1");
    let now = Instant::now();
    state.hold_wake_at("S1", &owner, now, TTL);

    state.clear_turn_owner("S1");

    assert!(!state.wake_held_at("S1", now));
}

#[test]
fn the_end_of_the_terminal_ends_the_hold() {
    let (state, owner) = live("S1");
    let now = Instant::now();
    state.hold_wake_at("S1", &owner, now, TTL);

    state.mark_dead("S1");

    assert!(!state.wake_held_at("S1", now));
}

#[test]
fn a_hold_for_an_owner_that_is_gone_is_ignored() {
    let (state, _) = live("S1");
    let now = Instant::now();

    state.hold_wake_at(
        "S1",
        &OwnerKey::Group {
            leader: 1,
            start: Some(1),
        },
        now,
        TTL,
    );

    assert!(!state.wake_held_at("S1", now));
}

#[test]
fn a_hold_on_one_session_does_not_hold_another() {
    let (state, owner) = live("S1");
    state.register_session("S2", AgentId::claude_code());
    state.mark_live("S2", "pty-2");
    let now = Instant::now();

    state.hold_wake_at("S1", &owner, now, TTL);

    assert!(!state.wake_held_at("S2", now));
}
