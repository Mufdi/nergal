use super::host::{HistoryState, page_event_for_title_change, page_event_for_uri_change};
use super::policy::tab_for_label;

#[test]
fn single_page_navigation_updates_the_url_bar_and_history() {
    let history = HistoryState {
        can_back: true,
        can_forward: false,
    };

    let event = page_event_for_uri_change("bt-1", "https://example.com/settings", history, false);

    assert_eq!(event.url, "https://example.com/settings");
    assert!(event.can_back);
    assert!(!event.can_forward);
    assert!(!event.loading);
    let json = serde_json::to_value(&event).unwrap();
    assert_eq!(json["url"], "https://example.com/settings");
    assert_eq!(json["can_back"], true);
}

#[test]
fn title_updates_the_tab_label() {
    let history = HistoryState {
        can_back: false,
        can_forward: false,
    };
    let loaded = page_event_for_uri_change("bt-1", "https://example.com/", history, false);

    let titled = page_event_for_title_change(&loaded, "Example Domain");

    assert_eq!(titled.title.as_deref(), Some("Example Domain"));
    assert_eq!(titled.url, "https://example.com/");
    let json = serde_json::to_value(&titled).unwrap();
    assert_eq!(json["title"], "Example Domain");
}

#[test]
fn events_carry_the_tab_id_of_the_emitting_webview() {
    let history = HistoryState {
        can_back: false,
        can_forward: false,
    };
    let emitting = tab_for_label("browser-bt-7").expect("a browser label maps to its tab");

    let event = page_event_for_uri_change(&emitting, "https://example.com/", history, true);

    assert_eq!(event.tab_id, "bt-7");
    assert_eq!(serde_json::to_value(&event).unwrap()["tab_id"], "bt-7");
}
