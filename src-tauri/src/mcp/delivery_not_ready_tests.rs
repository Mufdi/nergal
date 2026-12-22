use super::*;
use crate::agents::state::TurnOwner;

fn ready() -> ReadinessInputs {
    ReadinessInputs {
        turn_owner: Some(TurnOwner::Group(7)),
        foreground: Some(7),
        canonical: Some(false),
        idle: true,
        has_process_groups: true,
        foreign_reader_clear: true,
        draft_clean: true,
        marked_in_flight: false,
        wake_held: false,
    }
}

#[test]
fn an_idle_agent_in_raw_mode_with_a_clean_draft_is_ready() {
    assert_eq!(not_ready(&ready()), None);
}

#[test]
fn a_running_turn_is_reported_as_running() {
    let inputs = ReadinessInputs {
        idle: false,
        ..ready()
    };

    assert_eq!(not_ready(&inputs), Some(NotReady::Running));
}

#[test]
fn a_terminal_in_canonical_or_unknown_mode_is_not_raw() {
    for canonical in [Some(true), None] {
        let inputs = ReadinessInputs {
            canonical,
            ..ready()
        };

        assert_eq!(
            not_ready(&inputs),
            Some(NotReady::NotRawMode),
            "{canonical:?}"
        );
    }
}

#[test]
fn another_foreground_group_or_no_owner_is_the_wrong_group() {
    for (owner, foreground) in [
        (Some(TurnOwner::Group(7)), Some(8)),
        (Some(TurnOwner::Group(7)), None),
        (None, Some(7)),
        (Some(TurnOwner::Completed), Some(7)),
    ] {
        let inputs = ReadinessInputs {
            turn_owner: owner.clone(),
            foreground,
            ..ready()
        };

        assert_eq!(
            not_ready(&inputs),
            Some(NotReady::WrongGroup),
            "{owner:?} {foreground:?}"
        );
    }
}

#[test]
fn a_foreign_reader_of_the_terminal_is_reported() {
    let inputs = ReadinessInputs {
        foreign_reader_clear: false,
        ..ready()
    };

    assert_eq!(not_ready(&inputs), Some(NotReady::ForeignReader));
}

#[test]
fn a_draft_the_user_is_typing_is_reported() {
    let inputs = ReadinessInputs {
        draft_clean: false,
        ..ready()
    };

    assert_eq!(not_ready(&inputs), Some(NotReady::DraftDirty));
}

#[test]
fn a_send_that_is_still_settling_or_held_is_reported_as_in_flight() {
    let marked = ReadinessInputs {
        marked_in_flight: true,
        ..ready()
    };
    let held = ReadinessInputs {
        wake_held: true,
        ..ready()
    };

    assert_eq!(not_ready(&marked), Some(NotReady::InFlight));
    assert_eq!(not_ready(&held), Some(NotReady::InFlight));
}

#[test]
fn a_busy_agent_reports_running_before_any_other_reason() {
    let inputs = ReadinessInputs {
        idle: false,
        draft_clean: false,
        canonical: Some(true),
        wake_held: true,
        ..ready()
    };

    assert_eq!(not_ready(&inputs), Some(NotReady::Running));
}

#[test]
fn without_process_groups_only_the_completed_marker_is_ready() {
    let completed = ReadinessInputs {
        turn_owner: Some(TurnOwner::Completed),
        foreground: None,
        canonical: None,
        has_process_groups: false,
        ..ready()
    };
    let none = ReadinessInputs {
        turn_owner: None,
        ..completed_copy()
    };

    assert_eq!(not_ready(&completed), None);
    assert_eq!(not_ready(&none), Some(NotReady::WrongGroup));
}

fn completed_copy() -> ReadinessInputs {
    ReadinessInputs {
        turn_owner: Some(TurnOwner::Completed),
        foreground: None,
        canonical: None,
        has_process_groups: false,
        ..ready()
    }
}

#[test]
fn the_reasons_have_the_names_the_commands_report() {
    let names: Vec<&str> = [
        NotReady::Running,
        NotReady::NotRawMode,
        NotReady::WrongGroup,
        NotReady::ForeignReader,
        NotReady::DraftDirty,
        NotReady::InFlight,
    ]
    .into_iter()
    .map(NotReady::as_str)
    .collect();

    assert_eq!(
        names,
        vec![
            "running",
            "not_raw_mode",
            "wrong_group",
            "foreign_reader",
            "draft_dirty",
            "in_flight"
        ]
    );
}

#[test]
fn a_delivery_with_no_opinion_reports_nothing() {
    assert_eq!(NoopDelivery.not_ready_reason("S1"), None);
}
