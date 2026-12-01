use super::*;
use crate::agents::AgentId;
use crate::agents::state::StatusChange;
use crate::terminal::program_status::{ProgramStatus, RootState};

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

#[test]
fn claude_code_and_unknown_agents_are_never_checked() {
    let c = change(Some(RootState::Working), Some(RootState::Done));

    assert_eq!(thread_check_action(Some(&AgentId::claude_code()), &c), None);
    assert_eq!(thread_check_action(None, &c), None);
}

#[test]
fn codex_clear_report_resets_to_ok_without_probing() {
    let c = change(Some(RootState::Idle), None);

    assert_eq!(
        thread_check_action(Some(&AgentId::codex()), &c),
        Some(ThreadAction::ResetOk)
    );
}

#[test]
fn a_finished_turn_probes_and_schedules_a_recheck() {
    let done = change(Some(RootState::Working), Some(RootState::Done));
    let idle = change(Some(RootState::Working), Some(RootState::Idle));

    for c in [done, idle] {
        assert_eq!(
            thread_check_action(Some(&AgentId::codex()), &c),
            Some(ThreadAction::Probe { recheck: true })
        );
    }
}

#[test]
fn a_turn_start_probes_without_a_recheck() {
    let started = change(Some(RootState::Idle), Some(RootState::Working));
    let first = change(None, Some(RootState::Idle));

    assert_eq!(
        thread_check_action(Some(&AgentId::codex()), &started),
        Some(ThreadAction::Probe { recheck: false })
    );
    assert_eq!(
        thread_check_action(Some(&AgentId::codex()), &first),
        Some(ThreadAction::Probe { recheck: false })
    );
}

#[test]
fn a_clear_report_of_an_unresolved_agent_also_resets() {
    let c = change(Some(RootState::Idle), None);

    assert_eq!(thread_check_action(None, &c), Some(ThreadAction::ResetOk));
}

#[test]
fn a_clear_report_of_claude_code_does_not_reset() {
    let c = change(Some(RootState::Idle), None);

    assert_eq!(thread_check_action(Some(&AgentId::claude_code()), &c), None);
}
