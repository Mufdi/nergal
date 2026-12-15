use std::time::{Duration, Instant};

use super::bounds::Rect;
use super::focus::{Focus, FocusEffect, FocusEvent};
use super::registry::{
    BrowserWebviewRegistry, CreationVerdict, Desired, EntryState, InsertOutcome, NewEntry,
};

const R1: Rect = Rect {
    x: 10,
    y: 10,
    w: 100,
    h: 100,
};
const R2: Rect = Rect {
    x: 20,
    y: 20,
    w: 200,
    h: 200,
};
const R3: Rect = Rect {
    x: 30,
    y: 30,
    w: 300,
    h: 300,
};

pub(super) fn new_entry(tab: &str, session: &str) -> NewEntry {
    NewEntry {
        tab_id: tab.to_string(),
        label: format!("browser-{tab}"),
        session_id: session.to_string(),
        workspace_id: "ws-7f3a".to_string(),
        url: "https://a.test/".to_string(),
        seq: 1,
        desired: Desired {
            rect: R1,
            visible: false,
        },
    }
}

pub(super) fn live(registry: &BrowserWebviewRegistry, tab: &str, session: &str) {
    assert_eq!(
        registry.insert_pending(new_entry(tab, session)),
        InsertOutcome::Inserted
    );
    assert!(registry.mark_live(tab));
}

fn desired(rect: Rect, visible: bool) -> Option<Desired> {
    Some(Desired { rect, visible })
}

#[test]
fn closing_a_tab_closes_its_webview() {
    let registry = BrowserWebviewRegistry::new();
    live(&registry, "bt-1", "s1");

    assert_eq!(registry.remove("bt-1").as_deref(), Some("browser-bt-1"));

    assert!(!registry.exists("bt-1"));
    assert_eq!(registry.state("bt-1"), None);
}

#[test]
fn closing_a_session_closes_all_its_webviews() {
    let registry = BrowserWebviewRegistry::new();
    live(&registry, "bt-1", "s1");
    live(&registry, "bt-2", "s1");
    live(&registry, "bt-3", "s2");

    let mut labels = registry.remove_session("s1");
    labels.sort();

    assert_eq!(labels, ["browser-bt-1", "browser-bt-2"]);
    assert!(!registry.exists("bt-1"));
    assert!(!registry.exists("bt-2"));
    assert!(registry.exists("bt-3"));
}

#[test]
fn older_state_is_ignored() {
    let registry = BrowserWebviewRegistry::new();
    live(&registry, "bt-1", "s1");

    assert!(registry.apply_state_if_newer("bt-1", 7, R3, true));
    assert!(!registry.apply_state_if_newer("bt-1", 6, R2, false));

    assert_eq!(registry.desired("bt-1"), desired(R3, true));
}

#[test]
fn rectangle_and_visibility_arrive_together() {
    let registry = BrowserWebviewRegistry::new();
    live(&registry, "bt-1", "s1");

    assert!(registry.apply_state_if_newer("bt-1", 7, R3, true));
    assert!(!registry.apply_state_if_newer("bt-1", 6, R2, true));

    assert_eq!(registry.desired("bt-1"), desired(R3, true));
}

#[test]
fn navigate_is_not_filtered() {
    let registry = BrowserWebviewRegistry::new();
    live(&registry, "bt-1", "s1");
    assert!(registry.apply_state_if_newer("bt-1", 10, R2, true));

    assert!(registry.set_url("bt-1", "https://example.com/"));

    assert_eq!(
        registry.url("bt-1").as_deref(),
        Some("https://example.com/")
    );
    assert_eq!(registry.desired("bt-1"), desired(R2, true));
}

#[test]
fn navigate_while_pending() {
    let registry = BrowserWebviewRegistry::new();
    registry.insert_pending(new_entry("bt-1", "s1"));
    assert_eq!(registry.state("bt-1"), Some(EntryState::Pending));

    assert!(registry.set_url("bt-1", "https://b.test/"));

    assert_eq!(registry.url("bt-1").as_deref(), Some("https://b.test/"));
    assert_eq!(registry.state("bt-1"), Some(EntryState::Pending));
}

#[test]
fn hide_requested_while_the_child_is_being_created() {
    let registry = BrowserWebviewRegistry::new();
    let mut entry = new_entry("bt-1", "s1");
    entry.desired.visible = true;
    registry.insert_pending(entry);
    let epoch = registry.epoch();

    assert!(registry.apply_state_if_newer("bt-1", 2, R1, false));
    assert_eq!(
        registry.finish_creation("bt-1", epoch),
        CreationVerdict::Proceed
    );

    assert_eq!(registry.state("bt-1"), Some(EntryState::Live));
    assert_eq!(registry.desired("bt-1"), desired(R1, false));
}

#[test]
fn close_while_pending_leaves_no_orphan() {
    let registry = BrowserWebviewRegistry::new();
    registry.insert_pending(new_entry("bt-1", "s1"));
    let epoch = registry.epoch();

    assert!(registry.mark_closing("bt-1"));

    assert_eq!(
        registry.finish_creation("bt-1", epoch),
        CreationVerdict::Closing
    );
    assert!(!registry.exists("bt-1"));
    registry.remove("bt-1");
    assert_eq!(registry.state("bt-1"), None);
}

#[test]
fn close_all_against_an_open_in_progress() {
    let registry = BrowserWebviewRegistry::new();
    registry.insert_pending(new_entry("bt-1", "s1"));
    let captured = registry.epoch();

    let labels = registry.drain_all();

    assert_eq!(labels, ["browser-bt-1"]);
    assert!(registry.epoch() > captured);
    assert_eq!(
        registry.finish_creation("bt-1", captured),
        CreationVerdict::Superseded
    );
    assert!(!registry.exists("bt-1"));
}

#[test]
fn set_state_before_open_arrives() {
    let registry = BrowserWebviewRegistry::new();

    assert!(registry.upsert_desired("bt-1", 5, R2, true));
    assert_eq!(registry.state("bt-1"), Some(EntryState::Placeholder));
    assert!(!registry.exists("bt-1"));

    let mut open = new_entry("bt-1", "s1");
    open.seq = 3;
    assert_eq!(registry.insert_pending(open), InsertOutcome::Inserted);

    assert_eq!(registry.state("bt-1"), Some(EntryState::Pending));
    assert_eq!(registry.desired("bt-1"), desired(R2, true));
    assert!(registry.exists("bt-1"));
}

#[test]
fn an_open_with_a_newer_state_than_the_placeholder_wins() {
    let registry = BrowserWebviewRegistry::new();
    registry.upsert_desired("bt-1", 2, R2, true);
    let mut open = new_entry("bt-1", "s1");
    open.seq = 4;
    open.desired = Desired {
        rect: R3,
        visible: false,
    };

    registry.insert_pending(open);

    assert_eq!(registry.desired("bt-1"), desired(R3, false));
}

#[test]
fn open_twice() {
    let registry = BrowserWebviewRegistry::new();

    assert_eq!(
        registry.insert_pending(new_entry("bt-1", "s1")),
        InsertOutcome::Inserted
    );
    assert_eq!(
        registry.insert_pending(new_entry("bt-1", "s1")),
        InsertOutcome::AlreadyExists
    );
    assert!(registry.exists("bt-1"));
}

#[test]
fn frontend_reload_leaves_no_orphans() {
    let registry = BrowserWebviewRegistry::new();
    live(&registry, "bt-1", "s1");
    live(&registry, "bt-2", "s1");

    let mut labels = registry.drain_all();
    labels.sort();

    assert_eq!(labels, ["browser-bt-1", "browser-bt-2"]);
    assert!(!registry.exists("bt-1"));
    assert!(!registry.exists("bt-2"));
    assert_eq!(registry.live_count(), 0);
}

#[test]
fn navigation_updates_the_tracked_url_and_a_crash_page_never_replaces_it() {
    let registry = BrowserWebviewRegistry::new();
    live(&registry, "bt-1", "s1");

    assert!(registry.set_current_url("bt-1", "https://a.test/next"));
    assert!(!registry.set_current_url("bt-1", "data:text/html,crashed"));

    assert_eq!(
        registry.current_url("bt-1").as_deref(),
        Some("https://a.test/next")
    );
}

#[test]
fn dormant_recreation_reads_the_current_url() {
    let registry = BrowserWebviewRegistry::new();
    live(&registry, "bt-1", "s1");
    registry.set_current_url("bt-1", "https://a.test/navigated");
    assert!(registry.mark_dormant("bt-1"));
    assert_eq!(registry.state("bt-1"), Some(EntryState::Dormant));
    assert!(registry.exists("bt-1"));

    assert!(registry.apply_state_if_newer("bt-1", 2, R2, true));
    let recreation = registry
        .begin_recreation("bt-1")
        .expect("a visible dormant tab is recreated");

    assert_eq!(recreation.url, "https://a.test/navigated");
    assert_eq!(recreation.label, "browser-bt-1");
    assert_eq!(
        recreation.desired,
        Desired {
            rect: R2,
            visible: true
        }
    );
    assert_eq!(registry.state("bt-1"), Some(EntryState::Pending));
    assert!(registry.begin_recreation("bt-1").is_none());
}

#[test]
fn a_hidden_dormant_tab_is_not_recreated() {
    let registry = BrowserWebviewRegistry::new();
    live(&registry, "bt-1", "s1");
    registry.mark_dormant("bt-1");
    registry.apply_state_if_newer("bt-1", 2, R2, false);

    assert!(registry.begin_recreation("bt-1").is_none());
    assert_eq!(registry.state("bt-1"), Some(EntryState::Dormant));
}

#[test]
fn live_webview_cap() {
    let registry = BrowserWebviewRegistry::new();
    let base = Instant::now();
    for index in 1..=12u64 {
        let tab = format!("bt-{index}");
        live(&registry, &tab, "s1");
        registry.mark_shown(&tab, base + Duration::from_secs(index));
    }
    registry.apply_state_if_newer("bt-3", 2, R2, true);

    assert_eq!(registry.live_count(), 12);
    assert_eq!(registry.evict_candidate().as_deref(), Some("bt-1"));

    registry.remove("bt-12");
    assert_eq!(
        registry.evict_candidate(),
        None,
        "below the cap nothing is evicted"
    );
}

#[test]
fn a_visible_entry_is_never_the_eviction_candidate() {
    let registry = BrowserWebviewRegistry::new();
    let base = Instant::now();
    for index in 1..=12u64 {
        let tab = format!("bt-{index}");
        live(&registry, &tab, "s1");
        registry.mark_shown(&tab, base + Duration::from_secs(index));
    }
    registry.apply_state_if_newer("bt-1", 2, R2, true);

    assert_eq!(registry.evict_candidate().as_deref(), Some("bt-2"));
}

#[test]
fn focus_is_written_only_through_the_focus_module() {
    let registry = BrowserWebviewRegistry::new();
    live(&registry, "bt-1", "s1");

    assert_eq!(registry.focus("bt-1"), Some(Focus::Host));
    assert_eq!(
        registry.apply_focus("bt-1", FocusEvent::ChildFocusIn),
        FocusEffect::None
    );
    assert_eq!(registry.focus("bt-1"), Some(Focus::Page));
    assert_eq!(
        registry.apply_focus(
            "bt-1",
            FocusEvent::Intercept(super::key_filter::ChordKind::Overlay)
        ),
        FocusEffect::MoveToHost
    );
    assert_eq!(registry.focus("bt-1"), Some(Focus::HostHoldingPage));
}
