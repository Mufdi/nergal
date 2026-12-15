use url::Url;

use super::commands::{POLICY_DENIED_PREFIX, focus_tab};
use super::edge_resize::{Edge, cursor_change};
use super::fake_host::{HostCall, rig};
use super::focus::{Focus, FocusEvent, step};
use super::hardening::{SandboxPlan, page_focus_payload, sandbox_plan};
use super::host::{HistoryState, page_event_for_uri_change};
use super::page_events::MAX_URL_BYTES;
use super::policy::NavPolicy;
use crate::browser::loggable_url;

fn policy() -> NavPolicy {
    NavPolicy::new(Some(Url::parse("http://localhost:1420/").unwrap()), true)
}

#[test]
fn a_navigation_action_lets_subframe_data_and_blob_documents_through() {
    let policy = policy();
    assert!(policy.allows_action(&Url::parse("data:text/html,x").unwrap()));
    assert!(policy.allows_action(&Url::parse("blob:https://a.test/1").unwrap()));
    assert!(!policy.allows_action(&Url::parse("http://localhost:1420/").unwrap()));
    assert!(!policy.allows_action(&Url::parse("file:///etc/hosts").unwrap()));
    assert!(!policy.allows(&Url::parse("data:text/html,x").unwrap()));
}

#[test]
fn activating_a_page_takes_the_focus_state_from_the_host_and_forgets_the_memory() {
    for from in [Focus::Host, Focus::HostHoldingPage, Focus::Page] {
        let (state, _) = step(from, FocusEvent::PageActivated);
        assert_eq!(state, Focus::Page);
    }
    let (after_show, effect) = step(Focus::Page, FocusEvent::Show);
    assert_eq!(after_show, Focus::Page);
    assert_eq!(effect, super::focus::FocusEffect::None);
}

#[test]
fn the_focus_command_clears_a_stale_page_memory() {
    let rig = rig();
    rig.open("s1", "bt-1").unwrap();
    rig.registry.apply_focus("bt-1", FocusEvent::ChildFocusIn);
    rig.registry.apply_focus(
        "bt-1",
        FocusEvent::Intercept(super::key_filter::ChordKind::Overlay),
    );
    assert_eq!(rig.registry.focus("bt-1"), Some(Focus::HostHoldingPage));

    focus_tab(&rig.env, "bt-1").unwrap();

    assert_eq!(rig.registry.focus("bt-1"), Some(Focus::Page));
    assert!(
        rig.host
            .focus_calls()
            .iter()
            .any(|call| matches!(call, HostCall::Focus(label) if label == "browser-bt-1"))
    );
}

#[test]
fn an_open_refused_by_policy_or_validation_carries_the_policy_denied_prefix() {
    let rig = rig();
    for url in [
        "http://localhost:1420/",
        "file:///etc/hosts",
        "tauri://localhost/",
    ] {
        let err = rig.open_url("s1", "bt-1", url).unwrap_err();
        assert!(err.starts_with(POLICY_DENIED_PREFIX), "{url}: {err}");
    }
    assert_eq!(POLICY_DENIED_PREFIX, "policy_denied: ");
}

#[test]
fn an_unknown_session_is_not_a_policy_denial() {
    let rig = rig();
    let err = rig.open("missing", "bt-1").unwrap_err();
    assert!(!err.starts_with(POLICY_DENIED_PREFIX), "{err}");
}

#[test]
fn an_oversized_page_url_is_neither_adopted_nor_emitted() {
    let rig = rig();
    rig.open("s1", "bt-1").unwrap();
    let before = rig.emitter.emitted().len();
    let huge = format!("https://a.test/?q={}", "x".repeat(MAX_URL_BYTES));

    rig.host.fire_page_event(page_event_for_uri_change(
        "bt-1",
        &huge,
        HistoryState {
            can_back: false,
            can_forward: false,
        },
        false,
    ));

    assert_eq!(rig.registry.url("bt-1").as_deref(), Some("https://a.test/"));
    assert_eq!(rig.emitter.emitted().len(), before);
}

#[test]
fn a_url_at_the_cap_still_goes_through() {
    let rig = rig();
    rig.open("s1", "bt-1").unwrap();
    let prefix = "https://a.test/?q=";
    let ok = format!("{prefix}{}", "x".repeat(MAX_URL_BYTES - prefix.len()));
    assert_eq!(ok.len(), MAX_URL_BYTES);

    rig.host.fire_page_event(page_event_for_uri_change(
        "bt-1",
        &ok,
        HistoryState {
            can_back: false,
            can_forward: false,
        },
        false,
    ));

    assert_eq!(rig.registry.url("bt-1").as_deref(), Some(ok.as_str()));
}

#[test]
fn the_log_keeps_scheme_and_host_only() {
    let url = Url::parse("https://user:pw@a.test:8443/path/x?token=abc#frag").unwrap();
    let logged = loggable_url(&url);
    assert_eq!(logged, "https://a.test:8443");
    assert!(!logged.contains("token") && !logged.contains("pw") && !logged.contains("frag"));
    assert_eq!(loggable_url(&Url::parse("about:blank").unwrap()), "about:");
}

#[test]
fn the_edge_cursor_changes_only_on_transitions() {
    assert_eq!(cursor_change(None, None), None);
    assert_eq!(cursor_change(Some(Edge::East), Some(Edge::East)), None);
    assert_eq!(
        cursor_change(None, Some(Edge::East)),
        Some(Some(Edge::East))
    );
    assert_eq!(
        cursor_change(Some(Edge::East), Some(Edge::South)),
        Some(Some(Edge::South))
    );
    assert_eq!(cursor_change(Some(Edge::East), None), Some(None));
}

#[test]
fn the_sandbox_is_enabled_only_when_bwrap_is_present() {
    assert_eq!(sandbox_plan(true), SandboxPlan::Enable);
    assert_eq!(sandbox_plan(false), SandboxPlan::Skip);
}

#[test]
fn page_focus_names_the_tab_for_the_main_window() {
    assert_eq!(
        page_focus_payload("bt-3"),
        serde_json::json!({ "tab_id": "bt-3" })
    );
}
