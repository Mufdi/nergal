use super::focus::FocusEvent;
use super::visibility::{Visibility, effective_visibility, focus_event_for_transition};

#[test]
fn effective_visibility_follows_desired_state_and_leases() {
    assert_eq!(effective_visibility(true, 0), Visibility::Visible);
    assert_eq!(effective_visibility(false, 1), Visibility::Parked);
    assert_eq!(effective_visibility(false, 0), Visibility::Hidden);
    assert_eq!(effective_visibility(true, 1), Visibility::Visible);
}

#[test]
fn parking_and_unparking_produce_no_focus_event() {
    for (from, to) in [
        (Visibility::Visible, Visibility::Parked),
        (Visibility::Parked, Visibility::Visible),
        (Visibility::Hidden, Visibility::Parked),
        (Visibility::Parked, Visibility::Hidden),
    ] {
        assert_eq!(
            focus_event_for_transition(from, to, true),
            None,
            "{from:?} to {to:?}"
        );
    }
}

#[test]
fn hiding_and_showing_still_feed_the_focus_machine() {
    assert_eq!(
        focus_event_for_transition(Visibility::Visible, Visibility::Hidden, true),
        Some(FocusEvent::BeginHide { overlay: true })
    );
    assert_eq!(
        focus_event_for_transition(Visibility::Visible, Visibility::Hidden, false),
        Some(FocusEvent::BeginHide { overlay: false })
    );
    assert_eq!(
        focus_event_for_transition(Visibility::Hidden, Visibility::Visible, false),
        Some(FocusEvent::Show)
    );
}
