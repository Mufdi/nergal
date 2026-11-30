use super::{AgentRuntimeState, OwnerIdentity, TurnOwner};

fn identity(start: u64) -> OwnerIdentity {
    OwnerIdentity {
        leader_start: Some(start),
        agent_pids: vec![801],
    }
}

#[test]
fn the_identity_is_stored_with_the_owner_of_the_same_pty() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    state.mark_live("oi", "pty-1");
    state.record_turn_owner("oi", "pty-1", TurnOwner::Group(801));
    state.record_owner_identity("oi", "pty-1", identity(5));
    assert_eq!(state.owner_identity("oi"), Some(identity(5)));

    state.record_owner_identity("oi", "pty-old", identity(6));
    assert_eq!(state.owner_identity("oi"), Some(identity(5)));
}

#[test]
fn a_newer_turn_end_discards_the_previous_identity() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    state.mark_live("oi-new", "pty-1");
    state.record_turn_owner("oi-new", "pty-1", TurnOwner::Group(801));
    state.record_owner_identity("oi-new", "pty-1", identity(5));
    state.record_turn_owner("oi-new", "pty-1", TurnOwner::Group(802));
    assert_eq!(state.owner_identity("oi-new"), None);
}

#[test]
fn clearing_the_owner_drops_both_the_owner_and_its_identity() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    state.mark_live("oi-end", "pty-1");
    state.record_turn_owner("oi-end", "pty-1", TurnOwner::Group(801));
    state.record_owner_identity("oi-end", "pty-1", identity(5));
    state.clear_turn_owner("oi-end");
    assert_eq!(state.turn_owner("oi-end"), None);
    assert_eq!(state.owner_identity("oi-end"), None);
}
