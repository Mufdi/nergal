use super::*;

fn state_with_live(sessions: &[(&str, &str, u32)]) -> AgentRuntimeState {
    let state = AgentRuntimeState::bootstrap().unwrap();
    for (session, pty, shell) in sessions {
        state.register_session(session, AgentId::claude_code());
        state.mark_live(session, pty);
        state.set_shell_pid(session, pty, *shell);
    }
    state
}

#[test]
fn a_shell_pid_is_stored_for_the_sessions_current_pty() {
    let state = state_with_live(&[("ci-store", "pty-1", 500)]);

    assert_eq!(state.shell_pid("ci-store"), Some(500));
}

#[test]
fn a_shell_pid_from_a_stale_pty_is_ignored() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    state.mark_live("ci-stale", "pty-new");
    state.set_shell_pid("ci-stale", "pty-old", 500);

    assert_eq!(state.shell_pid("ci-stale"), None);
}

#[test]
fn a_shell_pid_for_a_session_that_is_not_live_is_ignored() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    state.set_shell_pid("ci-not-live", "pty-1", 500);

    assert_eq!(state.shell_pid("ci-not-live"), None);
}

#[test]
fn mark_dead_clears_the_shell_pid() {
    let state = state_with_live(&[("ci-dead", "pty-1", 500)]);
    state.mark_dead("ci-dead");

    assert_eq!(state.shell_pid("ci-dead"), None);
}

#[test]
fn mark_dead_if_clears_the_shell_pid_only_for_the_current_pty() {
    let state = state_with_live(&[("ci-dead-if", "pty-2", 500)]);
    state.mark_dead_if("ci-dead-if", "pty-1");
    assert_eq!(state.shell_pid("ci-dead-if"), Some(500));

    state.mark_dead_if("ci-dead-if", "pty-2");
    assert_eq!(state.shell_pid("ci-dead-if"), None);
}

#[test]
fn forget_session_clears_the_shell_pid() {
    let state = state_with_live(&[("ci-forget", "pty-1", 500)]);
    state.forget_session("ci-forget");

    assert_eq!(state.shell_pid("ci-forget"), None);
}

#[test]
fn a_valid_hint_whose_shell_is_an_ancestor_is_bound() {
    let state = state_with_live(&[("ci-valid", "pty-1", 500)]);

    assert_eq!(
        state.resolve_caller(Some("ci-valid"), &[800, 500, 1]),
        Ok("ci-valid".to_string())
    );
}

#[test]
fn an_unknown_hint_is_unidentified_even_with_a_matching_shell() {
    let state = state_with_live(&[("ci-known", "pty-1", 500)]);

    assert_eq!(
        state.resolve_caller(Some("ci-nobody"), &[500]),
        Err(CallerError::Unidentified)
    );
}

#[test]
fn no_hint_binds_by_the_process_alone() {
    let state = state_with_live(&[("ci-nohint", "pty-1", 600)]);

    assert_eq!(
        state.resolve_caller(None, &[700, 600, 1]),
        Ok("ci-nohint".to_string())
    );
}

#[test]
fn a_hint_naming_another_session_is_unidentified() {
    let state = state_with_live(&[("ci-s", "pty-1", 500), ("ci-t", "pty-2", 600)]);

    assert_eq!(
        state.resolve_caller(Some("ci-s"), &[700, 600, 1]),
        Err(CallerError::Unidentified)
    );
}

#[test]
fn a_killed_sessions_hint_is_unidentified() {
    let state = state_with_live(&[("ci-killed", "pty-1", 500)]);
    state.mark_dead_if("ci-killed", "pty-1");

    assert_eq!(
        state.resolve_caller(Some("ci-killed"), &[500]),
        Err(CallerError::Unidentified)
    );
}

#[test]
fn a_peer_outside_every_pty_is_unidentified_with_or_without_a_hint() {
    let state = state_with_live(&[("ci-outside", "pty-1", 500)]);
    let daemon_ancestors = [121068, 3108, 1];

    assert_eq!(
        state.resolve_caller(Some("ci-outside"), &daemon_ancestors),
        Err(CallerError::Unidentified)
    );
    assert_eq!(
        state.resolve_caller(None, &daemon_ancestors),
        Err(CallerError::Unidentified)
    );
}

#[test]
fn the_nearest_session_shell_wins() {
    let state = state_with_live(&[("ci-outer", "pty-1", 500), ("ci-inner", "pty-2", 600)]);
    let ancestors = [700, 600, 650, 500];

    assert_eq!(
        state.resolve_caller(Some("ci-inner"), &ancestors),
        Ok("ci-inner".to_string())
    );
    assert_eq!(
        state.resolve_caller(None, &ancestors),
        Ok("ci-inner".to_string())
    );
    assert_eq!(
        state.resolve_caller(Some("ci-outer"), &ancestors),
        Err(CallerError::Unidentified)
    );
}

#[test]
fn a_cc_session_id_hint_resolves_to_the_session_of_its_shell() {
    let state = state_with_live(&[("ci-cc", "pty-1", 500)]);
    state.map_cc_session("cc-uuid-ci", "ci-cc");

    assert_eq!(
        state.resolve_caller(Some("cc-uuid-ci"), &[800, 500]),
        Ok("ci-cc".to_string())
    );
}

#[test]
fn a_claude_code_chain_binds_shim_claude_shell() {
    let state = state_with_live(&[("ci-chain-cc", "pty-1", 500)]);

    assert_eq!(
        state.resolve_caller(None, &[800, 500]),
        Ok("ci-chain-cc".to_string())
    );
}

#[test]
fn a_codex_chain_binds_shim_codex_shell() {
    let state = state_with_live(&[("ci-chain-codex", "pty-1", 500)]);

    assert_eq!(
        state.resolve_caller(None, &[700, 500]),
        Ok("ci-chain-codex".to_string())
    );
}

#[test]
fn a_deep_chain_binds_through_node_and_prelude_levels() {
    let state = state_with_live(&[("ci-chain-deep", "pty-1", 500)]);
    // shim -> codex-native -> node -> prelude -> shell, shell at the 16th level.
    let mut ancestors: Vec<u32> = (1000..1015).collect();
    ancestors.push(500);
    assert_eq!(ancestors.len(), 16);

    assert_eq!(
        state.resolve_caller(None, &[710, 700, 650, 600, 500]),
        Ok("ci-chain-deep".to_string())
    );
    assert_eq!(
        state.resolve_caller(None, &ancestors),
        Ok("ci-chain-deep".to_string())
    );
}
