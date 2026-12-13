use super::*;
use std::time::Duration;

fn secs(base: Instant, n: u64) -> Instant {
    base + Duration::from_secs(n)
}

fn reason(result: Result<ConfirmPermit, CtlError>) -> &'static str {
    result.err().expect("the admit should be refused").reason
}

#[test]
fn a_second_switch_dialog_is_refused_while_one_is_pending() {
    let gate = ConfirmGate::default();
    let t0 = Instant::now();
    let _first = gate.admit(ConfirmKind::Switch, "external", t0).unwrap();

    assert_eq!(
        reason(gate.admit(ConfirmKind::Switch, "S1", t0)),
        "confirmation_pending"
    );
}

#[test]
fn a_denied_switch_dialog_starts_a_60_second_cooldown() {
    for outcome in [
        ConfirmOutcome::Deny,
        ConfirmOutcome::TimedOut,
        ConfirmOutcome::Cancelled,
    ] {
        let gate = ConfirmGate::default();
        let t0 = Instant::now();
        gate.admit(ConfirmKind::Switch, "external", t0)
            .unwrap()
            .finish(outcome, t0);

        assert_eq!(
            reason(gate.admit(ConfirmKind::Switch, "external", secs(t0, 30))),
            "confirmation_cooldown",
            "{outcome:?} at 30 s"
        );
        assert!(
            gate.admit(ConfirmKind::Switch, "external", secs(t0, 61))
                .is_ok(),
            "{outcome:?} at 61 s"
        );
    }
}

#[test]
fn an_allowed_or_unavailable_switch_dialog_arms_no_cooldown() {
    for outcome in [ConfirmOutcome::Allow, ConfirmOutcome::Unavailable] {
        let gate = ConfirmGate::default();
        let t0 = Instant::now();
        gate.admit(ConfirmKind::Switch, "external", t0)
            .unwrap()
            .finish(outcome, t0);

        assert!(
            gate.admit(ConfirmKind::Switch, "external", secs(t0, 1))
                .is_ok(),
            "{outcome:?}"
        );
    }
}

#[test]
fn only_one_destructive_dialog_per_caller_key() {
    let gate = ConfirmGate::default();
    let t0 = Instant::now();
    let _first = gate.admit(ConfirmKind::Destructive, "S1", t0).unwrap();

    assert_eq!(
        reason(gate.admit(ConfirmKind::Destructive, "S1", t0)),
        "confirmation_pending"
    );
    assert!(gate.admit(ConfirmKind::Destructive, "S2", t0).is_ok());
}

#[test]
fn a_fifth_concurrent_dialog_of_any_kind_is_refused() {
    let gate = ConfirmGate::default();
    let t0 = Instant::now();
    let held: Vec<ConfirmPermit> = (0..4)
        .map(|n| {
            gate.admit(ConfirmKind::Destructive, &format!("S{n}"), t0)
                .unwrap()
        })
        .collect();

    assert_eq!(
        reason(gate.admit(ConfirmKind::Destructive, "S9", t0)),
        "confirmation_pending"
    );
    assert_eq!(
        reason(gate.admit(ConfirmKind::Switch, "external", t0)),
        "confirmation_pending"
    );
    drop(held);
}

#[test]
fn dropping_a_permit_frees_its_slot_on_every_path() {
    let gate = ConfirmGate::default();
    let t0 = Instant::now();

    drop(gate.admit(ConfirmKind::Destructive, "S1", t0).unwrap());
    assert!(gate.admit(ConfirmKind::Destructive, "S1", t0).is_ok());

    drop(gate.admit(ConfirmKind::Switch, "external", t0).unwrap());
    assert!(gate.admit(ConfirmKind::Switch, "external", t0).is_ok());

    gate.admit(ConfirmKind::Destructive, "S2", t0)
        .unwrap()
        .finish(ConfirmOutcome::Allow, t0);
    assert!(gate.admit(ConfirmKind::Destructive, "S2", t0).is_ok());
}
