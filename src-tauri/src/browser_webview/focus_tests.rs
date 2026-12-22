use super::focus::{Focus, FocusEffect, FocusEvent, step};
use super::key_filter::ChordKind;

fn run(start: Focus, events: &[FocusEvent]) -> (Focus, Vec<FocusEffect>) {
    let mut state = start;
    let mut effects = Vec::new();
    for event in events {
        let (next, effect) = step(state, *event);
        state = next;
        effects.push(effect);
    }
    (state, effects)
}

const OVERLAY: FocusEvent = FocusEvent::Intercept(ChordKind::Overlay);
const HIDE_FOR_OVERLAY: FocusEvent = FocusEvent::BeginHide { overlay: true };

#[test]
fn closing_an_overlay_restores_page_focus_only_if_it_had_it() {
    assert_eq!(
        step(Focus::Page, OVERLAY),
        (Focus::HostHoldingPage, FocusEffect::MoveToHost)
    );

    let (state, effects) = run(
        Focus::Page,
        &[
            OVERLAY,
            HIDE_FOR_OVERLAY,
            FocusEvent::ChildFocusOut,
            FocusEvent::Show,
        ],
    );

    assert_eq!(state, Focus::Page);
    assert_eq!(
        effects,
        [
            FocusEffect::MoveToHost,
            FocusEffect::None,
            FocusEffect::None,
            FocusEffect::RestoreFocus
        ]
    );
}

#[test]
fn a_child_focus_out_during_the_hide_is_ignored() {
    let (state, effects) = run(
        Focus::Page,
        &[OVERLAY, HIDE_FOR_OVERLAY, FocusEvent::ChildFocusOut],
    );

    assert_eq!(state, Focus::HostHoldingPage);
    assert_eq!(effects[2], FocusEffect::None);
}

#[test]
fn typing_after_a_browser_action_stays_in_the_page() {
    assert_eq!(
        step(Focus::Page, FocusEvent::Intercept(ChordKind::Action)),
        (Focus::Page, FocusEffect::None)
    );
    assert_eq!(
        step(Focus::Host, FocusEvent::Intercept(ChordKind::Action)),
        (Focus::Host, FocusEffect::None)
    );
}

#[test]
fn intercepted_move_chords_hand_focus_to_the_host_and_drop_the_memory() {
    assert_eq!(
        step(Focus::Page, FocusEvent::Intercept(ChordKind::Move)),
        (Focus::Host, FocusEffect::MoveToHost)
    );
    assert_eq!(
        step(
            Focus::HostHoldingPage,
            FocusEvent::Intercept(ChordKind::Move)
        ),
        (Focus::Host, FocusEffect::MoveToHost)
    );
    let (state, effects) = run(
        Focus::Page,
        &[
            FocusEvent::Intercept(ChordKind::Move),
            HIDE_FOR_OVERLAY,
            FocusEvent::Show,
        ],
    );
    assert_eq!(state, Focus::Host);
    assert_eq!(effects[2], FocusEffect::None);
}

#[test]
fn ctrl_l_from_inside_the_page() {
    assert_eq!(
        step(Focus::Page, FocusEvent::Intercept(ChordKind::Move)),
        (Focus::Host, FocusEffect::MoveToHost)
    );
}

#[test]
fn stale_page_focus_does_not_leak_to_a_later_overlay() {
    let (state, effects) = run(
        Focus::Page,
        &[
            FocusEvent::Intercept(ChordKind::Move),
            OVERLAY,
            HIDE_FOR_OVERLAY,
            FocusEvent::Show,
        ],
    );

    assert_eq!(state, Focus::Host);
    assert_eq!(effects[1], FocusEffect::MoveToHost);
    assert_eq!(effects[3], FocusEffect::None);
    assert_eq!(
        step(Focus::Host, OVERLAY),
        (Focus::Host, FocusEffect::MoveToHost)
    );
}

#[test]
fn a_leader_action_that_moves_focus_elsewhere_is_not_undone() {
    for clearing in [
        FocusEvent::UrlBarFocus,
        FocusEvent::HostClick,
        FocusEvent::ReleaseFocus,
    ] {
        let (state, effects) = run(
            Focus::Page,
            &[OVERLAY, HIDE_FOR_OVERLAY, clearing, FocusEvent::Show],
        );

        assert_eq!(state, Focus::Host, "{clearing:?}");
        assert_eq!(effects[3], FocusEffect::None, "{clearing:?}");
    }
}

#[test]
fn leader_continuation_after_the_hint_appears() {
    let (state, effects) = run(
        Focus::Page,
        &[
            OVERLAY,
            HIDE_FOR_OVERLAY,
            FocusEvent::ReleaseFocus,
            FocusEvent::Show,
        ],
    );

    assert_eq!(state, Focus::Host);
    assert_eq!(effects.last(), Some(&FocusEffect::None));
    assert_eq!(
        step(Focus::Host, FocusEvent::ChildFocusIn),
        (Focus::Page, FocusEffect::None)
    );
}

#[test]
fn a_hide_that_is_not_an_overlay_clears_the_memory() {
    assert_eq!(
        step(Focus::Page, FocusEvent::BeginHide { overlay: false }),
        (Focus::Host, FocusEffect::None)
    );
    assert_eq!(
        step(
            Focus::HostHoldingPage,
            FocusEvent::BeginHide { overlay: false }
        ),
        (Focus::Host, FocusEffect::None)
    );
    let (state, effects) = run(
        Focus::Page,
        &[
            OVERLAY,
            FocusEvent::BeginHide { overlay: false },
            FocusEvent::Show,
        ],
    );
    assert_eq!(state, Focus::Host);
    assert_eq!(effects[2], FocusEffect::None);
}

#[test]
fn a_child_focus_out_outside_a_hide_moves_focus_to_the_host() {
    assert_eq!(
        step(Focus::Page, FocusEvent::ChildFocusOut),
        (Focus::Host, FocusEffect::None)
    );
}

#[test]
fn ctrl_l_then_an_overlay_open_and_close_does_not_restore_the_page() {
    let (state, effects) = run(
        Focus::Page,
        &[
            FocusEvent::Intercept(ChordKind::Move),
            FocusEvent::UrlBarFocus,
            OVERLAY,
            HIDE_FOR_OVERLAY,
            FocusEvent::Show,
        ],
    );

    assert_eq!(state, Focus::Host);
    assert_eq!(effects[4], FocusEffect::None);
}
