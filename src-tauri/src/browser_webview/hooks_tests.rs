use super::commands::{OpenOutcome, close_all};
use super::fake_host::rig;

const POPUP: &str = "https://example.com/popup";

fn position(log: &[String], entry: &str) -> Option<usize> {
    log.iter().position(|line| line == entry)
}

#[test]
fn a_handled_new_window_emits_no_event() {
    let rig = rig();
    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));
    rig.hooks.handle_new_windows(true);

    rig.host.fire_new_window("bt-1", POPUP);

    let log = rig.log.lock().unwrap().clone();
    assert!(position(&log, &format!("hook:new-window:bt-1:{POPUP}")).is_some());
    assert!(rig.emitter.events_named("browser:new-window").is_empty());
}

#[test]
fn link_that_opens_a_new_window() {
    let rig = rig();
    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));

    rig.host.fire_new_window("bt-1", POPUP);

    let events = rig.emitter.events_named("browser:new-window");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["url"], POPUP);
}

#[test]
fn an_unhandled_new_window_opens_a_nergal_tab() {
    let rig = rig();
    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));

    rig.host.fire_new_window("bt-1", POPUP);

    let log = rig.log.lock().unwrap().clone();
    let hook = position(&log, &format!("hook:new-window:bt-1:{POPUP}"));
    let emit = position(&log, "emit:browser:new-window");
    assert!(hook.is_some() && emit.is_some(), "{log:?}");
    assert!(hook < emit, "the hook runs before the event: {log:?}");
    let events = rig.emitter.events_named("browser:new-window");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["url"], POPUP);
}

#[test]
fn hooks_never_hold_the_registry_lock() {
    let rig = rig();
    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));
    rig.host.fire_new_window("bt-1", POPUP);
    close_all(&rig.env).unwrap();

    let log = rig.log.lock().unwrap().clone();
    assert!(position(&log, "hook:close-all").is_some(), "{log:?}");
    assert!(position(&log, &format!("hook:new-window:bt-1:{POPUP}")).is_some());
    assert_eq!(rig.hooks.lock_violations(), 0);
    assert_eq!(rig.emitter.lock_violations(), 0);
    assert_eq!(rig.host.lock_violations(), 0);
}

#[test]
fn close_all_notifies_after_the_drain() {
    let rig = rig();
    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));
    assert_eq!(rig.open("s1", "bt-2"), Ok(OpenOutcome::Created));
    let epoch_before = rig.registry.epoch();

    close_all(&rig.env).unwrap();

    let log = rig.log.lock().unwrap().clone();
    let notified: Vec<_> = log.iter().filter(|l| *l == "hook:close-all").collect();
    assert_eq!(notified.len(), 1, "{log:?}");
    let hook = position(&log, "hook:close-all").unwrap();
    for label in ["browser-bt-1", "browser-bt-2"] {
        let closed = position(&log, &format!("host:close:{label}"));
        assert!(closed.is_some_and(|at| at < hook), "{label} in {log:?}");
    }
    assert!(!rig.registry.exists("bt-1") && !rig.registry.exists("bt-2"));
    assert!(rig.registry.epoch() > epoch_before);
    let seen = rig.hooks.close_all_epochs();
    assert_eq!(seen.len(), 1);
    assert!(
        seen[0] > epoch_before,
        "the epoch is bumped before the hook runs"
    );
}
