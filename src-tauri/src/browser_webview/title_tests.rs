use std::time::Duration;

use super::create::ChildEventSink;
use super::fake_host::rig;
use super::host::{
    ChildEvents, HistoryState, PageEvent, page_event_for_title_change, page_event_for_uri_change,
};
use super::page_events::MAX_TITLE_CHARS;

fn titled(tab: &str, url: &str, title: &str) -> PageEvent {
    let untitled = page_event_for_uri_change(
        tab,
        url,
        HistoryState {
            can_back: false,
            can_forward: false,
        },
        false,
    );
    page_event_for_title_change(&untitled, title)
}

#[test]
fn the_rust_side_title_follows_the_page_events_and_resets_on_commit() {
    let rig = rig();
    assert!(rig.open("s1", "bt-1").is_ok());
    let sink = ChildEventSink::with_interval(rig.env.clone(), Duration::from_millis(60));

    sink.on_page_event(titled("bt-1", "https://a.test/", "First"));
    assert_eq!(rig.registry.page_title("bt-1").as_deref(), Some("First"));

    sink.on_commit("bt-1");
    assert_eq!(
        rig.registry.page_title("bt-1").as_deref(),
        Some(""),
        "the previous page's title must not survive the next commit"
    );

    sink.on_page_event(titled("bt-1", "https://a.test/b", "Second"));
    assert_eq!(rig.registry.page_title("bt-1").as_deref(), Some("Second"));
}

#[test]
fn an_event_without_a_title_keeps_the_title_of_the_commit() {
    let rig = rig();
    assert!(rig.open("s1", "bt-1").is_ok());
    let sink = ChildEventSink::with_interval(rig.env.clone(), Duration::from_millis(60));
    sink.on_page_event(titled("bt-1", "https://a.test/", "First"));
    let mut untitled = titled("bt-1", "https://a.test/#x", "ignored");
    untitled.title = None;

    sink.on_page_event(untitled);

    assert_eq!(rig.registry.page_title("bt-1").as_deref(), Some("First"));
}

#[test]
fn the_rust_side_title_is_bounded() {
    let rig = rig();
    assert!(rig.open("s1", "bt-1").is_ok());
    let sink = ChildEventSink::with_interval(rig.env.clone(), Duration::from_millis(60));

    sink.on_page_event(titled(
        "bt-1",
        "https://a.test/",
        &"t".repeat(MAX_TITLE_CHARS * 4),
    ));

    let title = rig.registry.page_title("bt-1").unwrap();
    assert!(title.chars().count() <= MAX_TITLE_CHARS, "{}", title.len());
}

#[test]
fn an_unknown_tab_has_no_title() {
    let rig = rig();

    assert_eq!(rig.registry.page_title("bt-404"), None);
}
