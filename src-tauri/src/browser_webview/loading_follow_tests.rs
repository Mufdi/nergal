use std::time::Duration;

use super::create::ChildEventSink;
use super::fake_host::rig;
use super::host::{ChildEvents, HistoryState, page_event_for_uri_change};

fn event(url: &str, loading: bool) -> super::host::PageEvent {
    page_event_for_uri_change(
        "bt-1",
        url,
        HistoryState {
            can_back: true,
            can_forward: false,
        },
        loading,
    )
}

#[test]
fn the_sink_lowers_loading_when_a_page_event_says_the_load_ended() {
    let rig = rig();
    assert!(rig.open("s1", "bt-1").is_ok());
    let sink = ChildEventSink::with_interval(rig.env.clone(), Duration::from_millis(60));

    sink.on_page_event(event("https://a.test/#a", true));
    assert!(rig.registry.load_state("bt-1").is_some_and(|s| s.loading));

    sink.on_page_event(event("https://a.test/#a", false));
    assert!(rig.registry.load_state("bt-1").is_some_and(|s| !s.loading));
}
