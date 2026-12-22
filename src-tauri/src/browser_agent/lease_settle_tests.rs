use std::cell::Cell;

use super::access::BrowserAgentAccess;
use super::lease_settle::{hold_while_current, is_current};

fn granted() -> (BrowserAgentAccess, u64) {
    let access = BrowserAgentAccess::new();
    access.grant("s1");
    let generation = access.admit("s1").expect("admitted").generation;
    (access, generation)
}

#[test]
fn a_lease_taken_after_a_stop_is_given_back() {
    let (access, generation) = granted();
    access.revoke("s1");
    let held = Cell::new(0);
    let released = Cell::new(0);

    let kept = hold_while_current(
        &access,
        "s1",
        "bt-1",
        generation,
        || {
            held.set(held.get() + 1);
            true
        },
        || released.set(released.get() + 1),
    );

    assert!(!kept);
    assert_eq!((held.get(), released.get()), (1, 1));
}

#[test]
fn a_lease_taken_before_a_stop_is_listed_for_the_stop_to_release() {
    let (access, generation) = granted();
    let released = Cell::new(0);

    let kept = hold_while_current(
        &access,
        "s1",
        "bt-1",
        generation,
        || true,
        || released.set(released.get() + 1),
    );
    let report = access.revoke("s1");

    assert!(kept);
    assert_eq!(released.get(), 0);
    assert_eq!(report.release, vec![("s1".to_string(), "bt-1".to_string())]);
}

#[test]
fn a_stale_generation_is_not_current_after_a_stop_and_a_new_grant() {
    let (access, generation) = granted();
    assert!(is_current(&access, "s1", generation));

    access.revoke("s1");
    assert!(!is_current(&access, "s1", generation));

    access.grant("s1");
    assert!(!is_current(&access, "s1", generation));
}
