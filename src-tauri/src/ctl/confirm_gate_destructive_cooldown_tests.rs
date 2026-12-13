use super::*;

fn reason(result: Result<ConfirmPermit, CtlError>) -> &'static str {
    result.err().map(|e| e.reason).unwrap_or("admitted")
}

#[test]
fn a_denied_destructive_call_cannot_be_repeated_at_once_by_the_same_caller() {
    let gate = ConfirmGate::default();
    let t0 = Instant::now();
    gate.admit(ConfirmKind::Destructive, "S1", t0)
        .unwrap()
        .finish(ConfirmOutcome::Deny, t0);

    assert_eq!(
        reason(gate.admit(ConfirmKind::Destructive, "S1", t0)),
        "confirmation_cooldown"
    );
    assert!(gate.admit(ConfirmKind::Destructive, "S2", t0).is_ok());
}

#[test]
fn the_destructive_cooldown_ends_and_an_allow_never_starts_it() {
    let gate = ConfirmGate::default();
    let t0 = Instant::now();
    gate.admit(ConfirmKind::Destructive, "S1", t0)
        .unwrap()
        .finish(ConfirmOutcome::TimedOut, t0);

    assert!(
        gate.admit(
            ConfirmKind::Destructive,
            "S1",
            t0 + DESTRUCTIVE_COOLDOWN + Duration::from_secs(1)
        )
        .is_ok()
    );
    gate.admit(ConfirmKind::Destructive, "S3", t0)
        .unwrap()
        .finish(ConfirmOutcome::Allow, t0);
    assert!(gate.admit(ConfirmKind::Destructive, "S3", t0).is_ok());
}

#[test]
fn a_destructive_deny_does_not_start_the_switch_cooldown() {
    let gate = ConfirmGate::default();
    let t0 = Instant::now();
    gate.admit(ConfirmKind::Destructive, "S1", t0)
        .unwrap()
        .finish(ConfirmOutcome::Deny, t0);

    assert!(gate.admit(ConfirmKind::Switch, "S1", t0).is_ok());
}
