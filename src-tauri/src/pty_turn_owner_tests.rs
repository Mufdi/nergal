use super::*;
use crate::agents::state::{StatusChange, TurnOwner};
use crate::terminal::program_status::{ProgramStatus, RootState};

const AGENT_GROUP: i32 = 801;
const SHELL_PID: u32 = 500;

type Case = (
    &'static str,
    Option<RootState>,
    Option<RootState>,
    Option<TurnOwner>,
);

fn change(previous: Option<RootState>, current: Option<RootState>) -> StatusChange {
    let status = |state| ProgramStatus {
        state,
        kind: None,
        msg: None,
    };
    StatusChange {
        previous: previous.map(status),
        current: current.map(status),
    }
}

#[test]
fn only_a_root_change_from_working_to_done_or_idle_records_the_foreground_group() {
    use RootState::{Blocked, Done, Error, Idle, Working};
    let cases: [Case; 9] = [
        (
            "working to done",
            Some(Working),
            Some(Done),
            Some(TurnOwner::Group(AGENT_GROUP)),
        ),
        (
            "working to idle",
            Some(Working),
            Some(Idle),
            Some(TurnOwner::Group(AGENT_GROUP)),
        ),
        ("first report is idle", None, Some(Idle), None),
        ("first report is done", None, Some(Done), None),
        ("idle to working", Some(Idle), Some(Working), None),
        ("working to blocked", Some(Working), Some(Blocked), None),
        ("working to error", Some(Working), Some(Error), None),
        ("done to idle", Some(Done), Some(Idle), None),
        ("status cleared", Some(Working), None, None),
    ];
    for (name, previous, current, expected) in cases {
        assert_eq!(
            osc_turn_owner(
                &change(previous, current),
                Some(AGENT_GROUP),
                Some(SHELL_PID),
                true
            ),
            expected,
            "{name}"
        );
    }
}

#[test]
fn the_shell_group_and_an_unreadable_foreground_never_become_the_turn_owner() {
    let ended = change(Some(RootState::Working), Some(RootState::Done));

    assert_eq!(
        osc_turn_owner(&ended, Some(500), Some(SHELL_PID), true),
        None
    );
    assert_eq!(osc_turn_owner(&ended, None, Some(SHELL_PID), true), None);
}

#[test]
fn a_target_without_process_groups_records_the_bare_completed_marker() {
    let ended = change(Some(RootState::Working), Some(RootState::Done));
    let first_idle = change(None, Some(RootState::Idle));

    assert_eq!(
        osc_turn_owner(&ended, None, None, false),
        Some(TurnOwner::Completed)
    );
    assert_eq!(osc_turn_owner(&first_idle, None, None, false), None);
}
