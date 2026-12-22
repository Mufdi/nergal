use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use url::Url;

use super::bounds::Rect;
use super::commands::{
    OpenOutcome, SetStateRequest, close_all, close_session, close_tab, handle_crash,
    history_action, navigate_tab, set_state,
};
use super::crash_budget::{CrashAction, crash_page_url};
use super::fake_host::{Rig, SLOT, rig};
use super::host::HistoryAction;
use super::registry::EntryState;
use super::visibility::Visibility;

const LABEL: &str = "browser-bt-1";

fn state(tab: &str, rect: Rect, visible: bool, seq: u64) -> SetStateRequest {
    SetStateRequest {
        tab_id: tab.into(),
        rect,
        visible,
        overlay: false,
        seq,
    }
}

fn open_three(rig: &Rig) {
    for (session, tab) in [("s1", "bt-1"), ("s1", "bt-2"), ("s2", "bt-3")] {
        assert_eq!(rig.open(session, tab), Ok(OpenOutcome::Created), "{tab}");
    }
}

#[test]
fn open_rejects_a_file_url_without_calling_the_host() {
    let rig = rig();

    let refused = rig.open_url("s1", "bt-1", "file:///etc/hosts");

    assert!(refused.is_err());
    assert!(rig.host.calls().is_empty());
    assert!(!rig.registry.exists("bt-1"));
    assert_eq!(rig.open("s1", "bt-2"), Ok(OpenOutcome::Created));
}

#[test]
fn open_inserts_a_pending_entry_first_then_creates_one_unfocused_webview() {
    let rig = rig();
    let seen = Arc::new(Mutex::new(None));
    let (registry, slot) = (rig.registry.clone(), seen.clone());
    rig.host.on_create(move |_| {
        *slot.lock().unwrap() = registry.state("bt-1");
    });

    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));

    assert_eq!(*seen.lock().unwrap(), Some(EntryState::Pending));
    let creates = rig.host.creates();
    assert_eq!(creates.len(), 1);
    assert_eq!(creates[0].label, LABEL);
    assert_eq!(creates[0].url, "https://a.test/");
    assert_eq!(creates[0].profile_dir, rig.profile_dir("ws-7f3a"));
    assert!(!creates[0].focused);
    assert_eq!(rig.registry.state("bt-1"), Some(EntryState::Live));
    let applied = rig.host.applies();
    assert_eq!(
        applied.last().cloned(),
        Some((LABEL.to_string(), Visibility::Visible, SLOT))
    );
}

#[test]
fn creating_a_child_keeps_focus_in_the_host() {
    let rig = rig();

    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));

    let creates = rig.host.creates();
    assert_eq!(creates.len(), 1);
    assert!(!creates[0].focused);
    assert!(rig.host.focus_calls().is_empty());
}

#[test]
fn the_create_spec_carries_a_navigation_policy_that_refuses_the_app_origin() {
    let rig = rig();
    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));
    let creates = rig.host.creates();
    assert_eq!(creates.len(), 1);
    let policy = &creates[0].policy;

    assert!(!policy.allows(&Url::parse("file:///etc/hosts").unwrap()));
    assert!(!policy.allows(&Url::parse("http://localhost:1420/").unwrap()));
    assert!(!policy.allows(&Url::parse("tauri://localhost/").unwrap()));
    assert!(policy.allows(&Url::parse("https://example.com/").unwrap()));
}

#[test]
fn hide_requested_while_the_child_is_being_created() {
    let rig = rig();
    let env = rig.env.clone();
    rig.host.on_create(move |_| {
        set_state(&env, state("bt-1", SLOT, false, 2)).unwrap();
    });

    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));

    let applied = rig.host.applies();
    assert_eq!(applied.last().map(|a| a.1), Some(Visibility::Hidden));
    assert!(rig.host.focus_calls().is_empty());
}

#[test]
fn close_while_pending_leaves_no_orphan() {
    let rig = rig();
    let env = rig.env.clone();
    rig.host.on_create(move |_| {
        close_tab(&env, "bt-1").unwrap();
    });

    let outcome = rig.open("s1", "bt-1");

    assert!(outcome.is_ok(), "{outcome:?}");
    assert_eq!(rig.host.creates().len(), 1);
    assert_eq!(rig.host.closes(), [LABEL]);
    assert!(!rig.registry.exists("bt-1"));
    assert_eq!(rig.registry.state("bt-1"), None);
}

#[test]
fn close_all_against_an_open_in_progress() {
    let rig = rig();
    let env = rig.env.clone();
    rig.host.on_create(move |_| {
        close_all(&env).unwrap();
    });

    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Superseded));

    assert!(rig.host.closes().contains(&LABEL.to_string()));
    assert!(!rig.registry.exists("bt-1"));
}

#[test]
fn navigate_while_pending_changes_the_loaded_url() {
    let rig = rig();
    let env = rig.env.clone();
    rig.host.on_create(move |_| {
        navigate_tab(&env, "bt-1", "https://b.test/").unwrap();
    });

    assert_eq!(
        rig.open_url("s1", "bt-1", "https://a.test/"),
        Ok(OpenOutcome::Created)
    );

    let creates = rig.host.creates();
    assert_eq!(creates.len(), 1);
    let loaded = rig
        .host
        .navigates()
        .last()
        .map(|(_, url)| url.clone())
        .unwrap_or_else(|| creates[0].url.clone());
    assert_eq!(loaded, "https://b.test/");
}

#[test]
fn navigate_is_not_filtered_by_the_state_sequence() {
    let rig = rig();
    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));
    set_state(&rig.env, state("bt-1", SLOT, true, 10)).unwrap();

    navigate_tab(&rig.env, "bt-1", "https://example.com/").unwrap();

    assert_eq!(
        rig.host.navigates(),
        [(LABEL.to_string(), "https://example.com/".to_string())]
    );
}

#[test]
fn set_state_before_open_arrives() {
    let rig = rig();
    let early = Rect {
        x: 10,
        y: 20,
        w: 300,
        h: 400,
    };

    assert_eq!(set_state(&rig.env, state("bt-1", early, true, 5)), Ok(()));
    assert_eq!(rig.registry.state("bt-1"), Some(EntryState::Placeholder));
    assert!(rig.host.calls().is_empty());
    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));

    assert_eq!(
        rig.host.applies().last().cloned(),
        Some((LABEL.to_string(), Visibility::Visible, early))
    );
}

#[test]
fn window_resize_moves_the_child() {
    let rig = rig();
    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));
    assert_eq!(set_state(&rig.env, state("bt-1", SLOT, true, 1)), Ok(()));
    let shrunk = Rect {
        x: 400,
        y: 80,
        w: 380,
        h: 700,
    };

    assert_eq!(set_state(&rig.env, state("bt-1", shrunk, true, 2)), Ok(()));

    assert_eq!(
        rig.host.applies().last().cloned(),
        Some((LABEL.to_string(), Visibility::Visible, shrunk))
    );
}

#[test]
fn pages_keep_state_across_session_switches() {
    let rig = rig();
    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));
    assert_eq!(set_state(&rig.env, state("bt-1", SLOT, true, 1)), Ok(()));

    assert_eq!(set_state(&rig.env, state("bt-1", SLOT, false, 2)), Ok(()));
    assert_eq!(set_state(&rig.env, state("bt-1", SLOT, true, 3)), Ok(()));

    assert!(rig.host.closes().is_empty());
    assert_eq!(rig.host.creates().len(), 1);
    assert_eq!(
        rig.host.applies().last().cloned(),
        Some((LABEL.to_string(), Visibility::Visible, SLOT))
    );
}

#[test]
fn open_twice() {
    let rig = rig();

    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));
    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::AlreadyExists));

    assert_eq!(rig.host.creates().len(), 1);
}

#[test]
fn every_host_call_runs_with_the_registry_lock_free() {
    let rig = rig();
    open_three(&rig);
    set_state(&rig.env, state("bt-1", SLOT, false, 2)).unwrap();
    navigate_tab(&rig.env, "bt-1", "https://b.test/").unwrap();
    history_action(&rig.env, "bt-1", HistoryAction::Reload).unwrap();
    close_tab(&rig.env, "bt-2").unwrap();
    close_session(&rig.env, "s2").unwrap();
    close_all(&rig.env).unwrap();

    assert!(rig.host.calls().len() >= 8, "{:?}", rig.host.calls());
    assert_eq!(rig.host.lock_violations(), 0);
    assert_eq!(rig.emitter.lock_violations(), 0);
}

#[test]
fn back_forward_navigate_history() {
    let rig = rig();
    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));

    history_action(&rig.env, "bt-1", HistoryAction::Back).unwrap();
    history_action(&rig.env, "bt-1", HistoryAction::Forward).unwrap();

    assert_eq!(
        rig.host.histories(),
        [
            (LABEL.to_string(), HistoryAction::Back),
            (LABEL.to_string(), HistoryAction::Forward)
        ]
    );
}

#[test]
fn reload_current_page() {
    let rig = rig();
    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));

    history_action(&rig.env, "bt-1", HistoryAction::Reload).unwrap();
    history_action(&rig.env, "bt-1", HistoryAction::HardReload).unwrap();

    assert_eq!(
        rig.host.histories(),
        [
            (LABEL.to_string(), HistoryAction::Reload),
            (LABEL.to_string(), HistoryAction::HardReload)
        ]
    );
}

#[test]
fn crash_reload_loads_the_url_the_page_had() {
    let rig = rig();
    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));
    rig.registry
        .set_current_url("bt-1", "https://a.test/deep/page");

    let action = handle_crash(&rig.env, "bt-1", Instant::now());

    assert_eq!(action, Ok(CrashAction::Reload));
    assert_eq!(
        rig.host.navigates().last().cloned(),
        Some((LABEL.to_string(), "https://a.test/deep/page".to_string()))
    );
}

#[test]
fn crash_loop_is_bounded_and_reload_leaves_the_crash_page() {
    let rig = rig();
    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));
    rig.registry
        .set_current_url("bt-1", "https://a.test/deep/page");
    let start = Instant::now();
    for crash in 0..3 {
        let now = start + Duration::from_secs(crash);
        assert_eq!(handle_crash(&rig.env, "bt-1", now), Ok(CrashAction::Reload));
    }

    let fourth = handle_crash(&rig.env, "bt-1", start + Duration::from_secs(4));

    assert_eq!(fourth, Ok(CrashAction::CrashPage(crash_page_url())));
    assert_eq!(
        rig.host.navigates().last().cloned(),
        Some((LABEL.to_string(), crash_page_url()))
    );
    assert_eq!(
        rig.registry.current_url("bt-1").as_deref(),
        Some("https://a.test/deep/page")
    );
    history_action(&rig.env, "bt-1", HistoryAction::Reload).unwrap();
    assert_eq!(
        rig.host.navigates().last().cloned(),
        Some((LABEL.to_string(), "https://a.test/deep/page".to_string()))
    );
    assert!(rig.host.histories().is_empty());
}

#[test]
fn showing_a_dormant_tab_recreates_it_at_the_url_the_page_had() {
    let rig = rig();
    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));
    rig.registry
        .set_current_url("bt-1", "https://a.test/navigated");
    assert!(rig.registry.mark_dormant("bt-1"));

    set_state(&rig.env, state("bt-1", SLOT, true, 2)).unwrap();

    let creates = rig.host.creates();
    assert_eq!(creates.len(), 2);
    assert_eq!(creates[1].url, "https://a.test/navigated");
    assert!(!creates[1].focused);
    assert_eq!(rig.registry.state("bt-1"), Some(EntryState::Live));
}

#[test]
fn closing_a_session_closes_all_its_webviews() {
    let rig = rig();
    open_three(&rig);

    close_session(&rig.env, "s1").unwrap();

    let mut closed = rig.host.closes();
    closed.sort();
    assert_eq!(closed, ["browser-bt-1", "browser-bt-2"]);
    assert!(rig.registry.exists("bt-3"));
}

#[test]
fn close_all_closes_every_webview() {
    let rig = rig();
    open_three(&rig);

    close_all(&rig.env).unwrap();

    let mut closed = rig.host.closes();
    closed.sort();
    assert_eq!(closed, ["browser-bt-1", "browser-bt-2", "browser-bt-3"]);
    for tab in ["bt-1", "bt-2", "bt-3"] {
        assert!(!rig.registry.exists(tab));
    }
}

#[test]
fn closing_a_tab_closes_its_webview() {
    let rig = rig();
    open_three(&rig);

    close_tab(&rig.env, "bt-1").unwrap();

    assert_eq!(rig.host.closes(), [LABEL]);
    assert!(!rig.registry.exists("bt-1"));
    assert!(rig.registry.exists("bt-2"));
}

#[test]
fn download_is_refused() {
    let rig = rig();
    open_three(&rig);
    close_tab(&rig.env, "bt-1").unwrap();

    rig.host
        .fire_download("browser-bt-2", "https://files.test/a.zip");
    rig.host
        .fire_download("browser-bt-gone", "https://files.test/b.zip");

    let blocked = rig.emitter.events_named("browser:download-blocked");
    assert_eq!(blocked.len(), 1, "{blocked:?}");
    assert_eq!(blocked[0]["tab_id"], "bt-2");
}

#[test]
fn events_go_to_the_main_webview_only() {
    let rig = rig();
    open_three(&rig);
    rig.host
        .fire_download("browser-bt-2", "https://files.test/a.zip");
    rig.host
        .fire_new_window("bt-2", "https://example.com/popup");
    rig.host.fire_page_event(super::host::PageEvent {
        tab_id: "bt-2".into(),
        url: "https://a.test/next".into(),
        title: Some("Next".into()),
        loading: false,
        can_back: true,
        can_forward: false,
    });

    let emitted = rig.emitter.emitted();
    assert!(emitted.len() >= 3, "{emitted:?}");
    assert!(emitted.iter().all(|(target, _, _)| target == "main"));
    assert_eq!(
        rig.registry.current_url("bt-2").as_deref(),
        Some("https://a.test/next")
    );
}
