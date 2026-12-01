use super::*;
use crate::agents::codex::thread_watch::ThreadState;

#[test]
fn the_first_state_stored_counts_as_a_change_even_when_ok() {
    let state = AgentRuntimeState::bootstrap().unwrap();

    assert!(state.set_codex_thread_state("thr-first", ThreadState::Ok));
}

#[test]
fn the_same_state_again_is_not_a_change_and_a_different_one_is() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    state.set_codex_thread_state("thr-diff", ThreadState::OtherThread);

    assert!(!state.set_codex_thread_state("thr-diff", ThreadState::OtherThread));
    assert!(state.set_codex_thread_state("thr-diff", ThreadState::OutsideWorktree));
    assert!(state.set_codex_thread_state("thr-diff", ThreadState::Ok));
}

#[test]
fn states_are_tracked_per_session() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    state.set_codex_thread_state("thr-a", ThreadState::OtherThread);

    assert!(state.set_codex_thread_state("thr-b", ThreadState::OtherThread));
}

#[test]
fn mark_dead_clears_the_state_so_a_relaunch_emits_ok() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    state.mark_live("thr-dead", "pty-1");
    state.set_codex_thread_state("thr-dead", ThreadState::Ok);

    state.mark_dead("thr-dead");

    assert!(state.set_codex_thread_state("thr-dead", ThreadState::Ok));
}

#[test]
fn mark_dead_if_with_the_same_pty_clears_the_state() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    state.mark_live("thr-dead-if", "pty-1");
    state.set_codex_thread_state("thr-dead-if", ThreadState::OtherThread);

    state.mark_dead_if("thr-dead-if", "pty-1");

    assert!(state.set_codex_thread_state("thr-dead-if", ThreadState::Ok));
}

#[test]
fn mark_dead_if_with_another_pty_keeps_the_state() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    state.mark_live("thr-keep", "pty-2");
    state.set_codex_thread_state("thr-keep", ThreadState::OtherThread);

    state.mark_dead_if("thr-keep", "pty-1");

    assert!(!state.set_codex_thread_state("thr-keep", ThreadState::OtherThread));
}

#[test]
fn forget_session_clears_the_state() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    state.set_codex_thread_state("thr-forget", ThreadState::OutsideWorktree);

    state.forget_session("thr-forget");

    assert!(state.set_codex_thread_state("thr-forget", ThreadState::Ok));
}

#[test]
fn a_reset_stores_ok_so_the_next_other_thread_is_a_change() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    state.set_codex_thread_state("thr-reset", ThreadState::OtherThread);

    assert!(state.reset_codex_thread_state("thr-reset"));

    assert!(state.set_codex_thread_state("thr-reset", ThreadState::OtherThread));
}

#[test]
fn a_reset_of_a_session_already_ok_is_not_a_change() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    state.set_codex_thread_state("thr-reset-ok", ThreadState::Ok);

    assert!(!state.reset_codex_thread_state("thr-reset-ok"));
}

#[test]
fn a_result_from_the_current_epoch_is_stored() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    let epoch = state.codex_thread_epoch("thr-epoch");

    assert!(state.set_codex_thread_state_at("thr-epoch", epoch, ThreadState::OtherThread));
    assert!(!state.set_codex_thread_state_at("thr-epoch", epoch, ThreadState::OtherThread));
}

#[test]
fn a_probe_that_started_before_a_reset_cannot_store_after_it() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    let epoch = state.codex_thread_epoch("thr-stale");
    state.reset_codex_thread_state("thr-stale");

    assert!(!state.set_codex_thread_state_at("thr-stale", epoch, ThreadState::OtherThread));

    assert!(!state.set_codex_thread_state("thr-stale", ThreadState::Ok));
}

#[test]
fn a_reset_moves_the_epoch_even_when_the_state_did_not_change() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    state.set_codex_thread_state("thr-epoch-move", ThreadState::Ok);
    let before = state.codex_thread_epoch("thr-epoch-move");

    state.reset_codex_thread_state("thr-epoch-move");

    assert_ne!(state.codex_thread_epoch("thr-epoch-move"), before);
}

#[test]
fn a_probe_that_started_before_the_pty_died_cannot_store_after_it() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    state.mark_live("thr-stale-dead", "pty-1");
    let epoch = state.codex_thread_epoch("thr-stale-dead");

    state.mark_dead_if("thr-stale-dead", "pty-1");

    assert!(!state.set_codex_thread_state_at("thr-stale-dead", epoch, ThreadState::OtherThread));
}

#[test]
fn a_teardown_of_another_pty_does_not_invalidate_a_running_probe() {
    let state = AgentRuntimeState::bootstrap().unwrap();
    state.mark_live("thr-keep-epoch", "pty-2");
    let epoch = state.codex_thread_epoch("thr-keep-epoch");

    state.mark_dead_if("thr-keep-epoch", "pty-1");

    assert!(state.set_codex_thread_state_at("thr-keep-epoch", epoch, ThreadState::OtherThread));
}
