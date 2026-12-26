use std::time::Duration;

use super::*;

/// The refusal message of a dialog asked `after` the previous one ended as `outcome`.
fn refusal(kind: ConfirmKind, outcome: ConfirmOutcome, after: Duration) -> String {
    let gate = ConfirmGate::default();
    let t0 = Instant::now();
    gate.admit(kind, "external", t0)
        .unwrap()
        .finish(outcome, t0);

    let error = gate
        .admit(kind, "external", t0 + after)
        .err()
        .expect("the cooldown refuses the dialog");

    assert_eq!(error.reason, "confirmation_cooldown");
    error.message
}

#[test]
fn cooldown_after_a_denied_destructive_call() {
    assert_eq!(
        refusal(
            ConfirmKind::Destructive,
            ConfirmOutcome::Deny,
            Duration::from_secs(13)
        ),
        "the last confirmation dialog of this caller was denied; retry in 17 s"
    );
}

#[test]
fn cooldown_after_the_caller_stopped_waiting() {
    assert_eq!(
        refusal(
            ConfirmKind::Destructive,
            ConfirmOutcome::Cancelled,
            Duration::from_millis(500)
        ),
        "the last confirmation dialog of this caller was closed because the command stopped waiting; retry in 30 s"
    );
}

#[test]
fn cooldown_after_an_unanswered_switch_dialog() {
    assert_eq!(
        refusal(
            ConfirmKind::Switch,
            ConfirmOutcome::TimedOut,
            Duration::from_secs(18)
        ),
        "the last dialog to turn a switch on was not answered; retry in 42 s"
    );
}

#[test]
fn every_dialog_and_ending_has_its_own_message() {
    let dialogs = [
        (
            ConfirmKind::Destructive,
            "the last confirmation dialog of this caller",
            20,
        ),
        (
            ConfirmKind::Switch,
            "the last dialog to turn a switch on",
            50,
        ),
    ];
    let endings = [
        (ConfirmOutcome::Deny, "was denied"),
        (ConfirmOutcome::TimedOut, "was not answered"),
        (
            ConfirmOutcome::Cancelled,
            "was closed because the command stopped waiting",
        ),
    ];

    for (kind, dialog, left) in dialogs {
        for (outcome, ending) in endings {
            assert_eq!(
                refusal(kind, outcome, Duration::from_millis(10_200)),
                format!("{dialog} {ending}; retry in {left} s"),
                "{kind:?} {outcome:?}"
            );
        }
    }
}
