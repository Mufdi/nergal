use super::*;
use crate::agents::AgentId;
use crate::agents::state::StatusChange;
use crate::terminal::program_status::{ProgramStatus, RootState};
use std::path::{Path, PathBuf};

fn status(state: RootState) -> ProgramStatus {
    ProgramStatus {
        state,
        kind: None,
        msg: None,
    }
}

fn change(previous: Option<RootState>, current: Option<RootState>) -> StatusChange {
    StatusChange {
        previous: previous.map(status),
        current: current.map(status),
    }
}

fn rollout() -> PathBuf {
    PathBuf::from("sessions/2026/12/01/rollout-2026-12-01T10-00-00-abc.jsonl")
}

#[test]
fn a_codex_turn_that_ends_done_yields_the_bound_rollout() {
    let c = change(Some(RootState::Working), Some(RootState::Done));
    let path = rollout();

    assert_eq!(
        codex_turn_marker(Some(&AgentId::codex()), &c, Some(path.as_path())),
        Some(path)
    );
}

#[test]
fn a_codex_turn_that_ends_idle_yields_the_bound_rollout() {
    let c = change(Some(RootState::Working), Some(RootState::Idle));
    let path = rollout();

    assert_eq!(
        codex_turn_marker(Some(&AgentId::codex()), &c, Some(path.as_path())),
        Some(path)
    );
}

#[test]
fn a_turn_that_starts_yields_no_marker() {
    let c = change(Some(RootState::Idle), Some(RootState::Working));

    assert_eq!(
        codex_turn_marker(Some(&AgentId::codex()), &c, Some(rollout().as_path())),
        None
    );
}

#[test]
fn a_first_idle_report_yields_no_marker() {
    let c = change(None, Some(RootState::Idle));

    assert_eq!(
        codex_turn_marker(Some(&AgentId::codex()), &c, Some(rollout().as_path())),
        None
    );
}

#[test]
fn a_status_clear_yields_no_marker() {
    let c = change(Some(RootState::Working), None);

    assert_eq!(
        codex_turn_marker(Some(&AgentId::codex()), &c, Some(rollout().as_path())),
        None
    );
}

#[test]
fn a_claude_code_turn_keeps_its_stop_hook_marker_only() {
    let c = change(Some(RootState::Working), Some(RootState::Done));

    assert_eq!(
        codex_turn_marker(Some(&AgentId::claude_code()), &c, Some(rollout().as_path())),
        None
    );
    assert_eq!(codex_turn_marker(None, &c, Some(rollout().as_path())), None);
}

#[test]
fn a_codex_turn_without_a_bound_rollout_yields_no_marker() {
    let c = change(Some(RootState::Working), Some(RootState::Done));

    assert_eq!(
        codex_turn_marker(Some(&AgentId::codex()), &c, None::<&Path>),
        None
    );
}
