use super::*;

fn live(session: &str, pty: &str) -> AgentRuntimeState {
    let state = AgentRuntimeState::bootstrap().unwrap();
    state.register_session(session, AgentId::claude_code());
    state.mark_live(session, pty);
    state
}

#[test]
fn a_fresh_session_has_no_turn_owner() {
    let state = live("to-fresh", "pty-1");

    assert_eq!(state.turn_owner("to-fresh"), None);
}

#[test]
fn the_turn_owner_is_stored_for_the_sessions_current_pty_and_the_latest_wins() {
    let state = live("to-store", "pty-1");

    state.record_turn_owner("to-store", "pty-1", TurnOwner::Group(801));
    assert_eq!(state.turn_owner("to-store"), Some(TurnOwner::Group(801)));

    state.record_turn_owner("to-store", "pty-1", TurnOwner::Completed);
    assert_eq!(state.turn_owner("to-store"), Some(TurnOwner::Completed));
}

#[test]
fn a_turn_owner_from_a_stale_pty_or_a_dead_session_is_ignored() {
    let state = live("to-stale", "pty-new");
    state.record_turn_owner("to-stale", "pty-old", TurnOwner::Group(801));
    state.record_turn_owner("to-dead", "pty-1", TurnOwner::Group(801));

    assert_eq!(state.turn_owner("to-stale"), None);
    assert_eq!(state.turn_owner("to-dead"), None);
}

#[test]
fn the_turn_owner_goes_with_the_live_entry() {
    type Teardown = fn(&AgentRuntimeState, &str);
    let teardowns: [(&str, Teardown); 4] = [
        ("mark_dead", |s, id| {
            s.mark_dead(id);
        }),
        ("mark_dead_if the current pty", |s, id| {
            s.mark_dead_if(id, "pty-1");
        }),
        ("forget_session", |s, id| {
            s.forget_session(id);
        }),
        ("a new reservation of the session", |s, id| {
            s.mark_live(id, "pty-2");
        }),
    ];
    for (name, teardown) in teardowns {
        let session = format!("to-clear-{name}");
        let state = live(&session, "pty-1");
        state.record_turn_owner(&session, "pty-1", TurnOwner::Group(801));
        assert_eq!(
            state.turn_owner(&session),
            Some(TurnOwner::Group(801)),
            "{name}: recorded before the teardown"
        );

        teardown(&state, &session);

        assert_eq!(state.turn_owner(&session), None, "{name}");
    }
}

#[test]
fn a_late_teardown_of_an_older_pty_keeps_the_newer_ptys_turn_owner() {
    let state = live("to-late", "pty-2");
    state.record_turn_owner("to-late", "pty-2", TurnOwner::Group(801));

    state.mark_dead_if("to-late", "pty-1");

    assert_eq!(state.turn_owner("to-late"), Some(TurnOwner::Group(801)));
}
