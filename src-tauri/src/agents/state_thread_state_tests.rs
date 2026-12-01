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
