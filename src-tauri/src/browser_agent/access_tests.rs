use std::sync::Arc;
use std::time::Duration;

use super::access::{BrowserAgentAccess, INDICATOR_TAIL, Indicator, LEASE_IDLE};
use super::fake_host::ManualClock;

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

fn access() -> (BrowserAgentAccess, Arc<ManualClock>) {
    let clock = ManualClock::new();
    (BrowserAgentAccess::with_clock(clock.clone()), clock)
}

#[test]
fn default_is_off() {
    let (access, _) = access();

    assert!(!access.is_on("s1"));
}

#[test]
fn permission_is_per_session() {
    let (access, _) = access();

    access.grant("s1");

    assert!(access.is_on("s1"));
    assert!(!access.is_on("s2"));
}

#[test]
fn restart_resets_the_permission() {
    let (first, _) = access();
    first.grant("s1");

    let (restarted, _) = access();

    assert!(first.is_on("s1"));
    assert!(!restarted.is_on("s1"));
    let source = include_str!("access.rs");
    for storage in ["std::fs", "tokio::fs", "rusqlite", "SharedDb", "Database"] {
        assert!(
            !source.contains(storage),
            "access.rs must stay in memory: it names {storage}"
        );
    }
}

#[test]
fn revoke_turns_it_off_bumps_the_generation_and_signals_the_watch() {
    let (access, _) = access();
    access.grant("s1");
    let mut admission = access.admit("s1").expect("admitted while on");
    let before = admission.generation;

    access.revoke("s1");

    assert!(!access.is_on("s1"));
    assert!(admission.rx.has_changed().unwrap());
    assert_ne!(*admission.rx.borrow_and_update(), before);
    assert!(access.admit("s1").is_none());
}

#[test]
fn remove_forgets_the_session() {
    let (access, _) = access();
    access.grant("s1");

    access.remove("s1");

    assert!(!access.is_on("s1"));
    assert!(access.admit("s1").is_none());
}

#[test]
fn indicator_stays_active_for_three_seconds_after_the_guard_drops() {
    let (access, clock) = access();
    access.grant("s1");
    let guard = access.begin("s1", Some("bt-1"));
    assert_eq!(
        access.indicator("s1", clock.now_for_test()),
        Indicator::Active
    );

    drop(guard);
    clock.advance(secs(3));
    assert_eq!(
        access.indicator("s1", clock.now_for_test()),
        Indicator::Active
    );
    clock.advance(Duration::from_millis(100));
    assert_eq!(
        access.indicator("s1", clock.now_for_test()),
        Indicator::Idle
    );
}

#[test]
fn a_long_action_stays_active_and_names_its_tab() {
    let (access, clock) = access();
    access.grant("s1");
    let guard = access.begin("s1", Some("bt-1"));

    clock.advance(secs(5));

    assert_eq!(
        access.indicator("s1", clock.now_for_test()),
        Indicator::Active
    );
    assert_eq!(
        access.acting_tab("s1", clock.now_for_test()).as_deref(),
        Some("bt-1")
    );

    clock.advance(secs(5));
    drop(guard);
    clock.advance(secs(2));
    assert_eq!(
        access.acting_tab("s1", clock.now_for_test()).as_deref(),
        Some("bt-1")
    );
    clock.advance(Duration::from_millis(1100));
    assert_eq!(access.acting_tab("s1", clock.now_for_test()), None);
}

#[test]
fn a_guard_can_retarget_to_a_tab_created_by_the_action() {
    let (access, clock) = access();
    access.grant("s1");
    let guard = access.begin("s1", None);
    assert_eq!(access.acting_tab("s1", clock.now_for_test()), None);

    guard.retarget("bt-7");

    assert_eq!(
        access.acting_tab("s1", clock.now_for_test()).as_deref(),
        Some("bt-7")
    );
}

#[test]
fn permission_on_but_idle_never_reports_active() {
    let (access, clock) = access();
    access.grant("s1");

    clock.advance(secs(5));

    assert_eq!(
        access.indicator("s1", clock.now_for_test()),
        Indicator::Idle
    );
    assert!(access.is_on("s1"));
    assert!(access.active_sessions(clock.now_for_test()).is_empty());
}

#[test]
fn tick_never_reports_a_session_with_an_action_in_flight() {
    let (access, clock) = access();
    access.grant("s1");
    let guard = access.begin("s1", Some("bt-1"));

    clock.advance(secs(30));
    let report = access.tick(clock.now_for_test());

    assert!(report.idle.is_empty(), "{report:?}");
    drop(guard);
}

#[test]
fn tick_reports_idle_exactly_once_after_the_tail() {
    let (access, clock) = access();
    access.grant("s1");
    drop(access.begin("s1", Some("bt-1")));

    clock.advance(secs(1));
    assert!(access.tick(clock.now_for_test()).idle.is_empty());
    clock.advance(INDICATOR_TAIL);
    assert_eq!(
        access.tick(clock.now_for_test()).idle,
        vec!["s1".to_string()]
    );
    clock.advance(secs(1));
    assert!(access.tick(clock.now_for_test()).idle.is_empty());
}

#[test]
fn active_sessions_lists_every_session_whose_indicator_is_active() {
    let (access, clock) = access();
    access.grant("s1");
    access.grant("s2");
    let g1 = access.begin("s1", Some("bt-1"));
    let g2 = access.begin("s2", Some("bt-2"));

    let mut active = access.active_sessions(clock.now_for_test());
    active.sort();

    assert_eq!(active, vec!["s1".to_string(), "s2".to_string()]);
    drop((g1, g2));
}

#[test]
fn a_lease_is_released_sixty_seconds_after_the_last_action() {
    let (access, clock) = access();
    access.grant("s1");
    drop(access.begin("s1", Some("bt-1")));

    clock.advance(LEASE_IDLE - secs(1));
    assert!(access.tick(clock.now_for_test()).release.is_empty());
    clock.advance(secs(2));
    assert_eq!(
        access.tick(clock.now_for_test()).release,
        vec![("s1".to_string(), "bt-1".to_string())]
    );
    clock.advance(secs(1));
    assert!(access.tick(clock.now_for_test()).release.is_empty());
}

#[test]
fn a_second_action_extends_the_lease_without_releasing_it_between() {
    let (access, clock) = access();
    access.grant("s1");
    drop(access.begin("s1", Some("bt-1")));

    clock.advance(secs(10));
    assert!(access.tick(clock.now_for_test()).release.is_empty());
    drop(access.begin("s1", Some("bt-1")));

    clock.advance(secs(59));
    assert!(access.tick(clock.now_for_test()).release.is_empty());
    clock.advance(secs(2));
    assert_eq!(
        access.tick(clock.now_for_test()).release,
        vec![("s1".to_string(), "bt-1".to_string())],
        "listed once, 60 seconds after the second action"
    );
}

#[test]
fn revoke_lists_every_lease_of_the_session_at_once() {
    let (access, _) = access();
    access.grant("s1");
    drop(access.begin("s1", Some("bt-1")));
    drop(access.begin("s1", Some("bt-2")));

    let mut released = access.revoke("s1").release;
    released.sort();

    assert_eq!(
        released,
        vec![
            ("s1".to_string(), "bt-1".to_string()),
            ("s1".to_string(), "bt-2".to_string()),
        ]
    );
}
