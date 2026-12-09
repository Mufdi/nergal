use super::*;
use crate::config::NotificationLevel;
use std::time::{Duration, Instant};

fn now() -> Instant {
    Instant::now() + Duration::from_secs(1000)
}

#[test]
fn drops_at_waiting_level() {
    assert!(!tracker_should_send(
        NotificationLevel::Waiting,
        Some(false),
        None,
        now()
    ));
}

#[test]
fn drops_at_none_level() {
    assert!(!tracker_should_send(
        NotificationLevel::None,
        Some(false),
        None,
        now()
    ));
}

#[test]
fn drops_when_focused() {
    assert!(!tracker_should_send(
        NotificationLevel::All,
        Some(true),
        None,
        now()
    ));
}

#[test]
fn passes_at_all_when_unfocused() {
    assert!(tracker_should_send(
        NotificationLevel::All,
        Some(false),
        None,
        now()
    ));
}

#[test]
fn unreadable_focus_counts_as_unfocused() {
    assert!(tracker_should_send(
        NotificationLevel::All,
        None,
        None,
        now()
    ));
}

#[test]
fn drops_within_five_minute_window() {
    let n = now();
    let last = n - Duration::from_secs(299);
    assert!(!tracker_should_send(
        NotificationLevel::All,
        Some(false),
        Some(last),
        n
    ));
}

#[test]
fn passes_after_window() {
    let n = now();
    let last = n - Duration::from_secs(301);
    assert!(tracker_should_send(
        NotificationLevel::All,
        Some(false),
        Some(last),
        n
    ));
}
