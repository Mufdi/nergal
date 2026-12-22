use std::time::{Duration, Instant};

use url::Url;

use super::crash_budget::crash_page_url;
use super::create::ChildEventSink;
use super::fake_host::rig;
use super::host::{ChildEvents, HistoryState, PageEvent, page_event_for_uri_change};
use super::page_events::{MAX_TITLE_CHARS, PageEventCoalescer, Submit, truncate_title};
use super::policy::{FrameKind, NavPolicy, allow_navigation_in};
use super::profile::create_private_dir_all;

const WINDOW: Duration = Duration::from_millis(100);

fn event(tab: &str, url: &str) -> PageEvent {
    page_event_for_uri_change(
        tab,
        url,
        HistoryState {
            can_back: false,
            can_forward: false,
        },
        false,
    )
}

fn titled(tab: &str, title: &str) -> PageEvent {
    PageEvent {
        title: Some(title.to_string()),
        ..event(tab, "https://a.test/")
    }
}

#[test]
fn the_first_event_of_a_tab_emits_at_once() {
    let mut coalescer = PageEventCoalescer::new(WINDOW);

    let outcome = coalescer.submit(event("bt-1", "https://a.test/"), Instant::now());

    assert!(matches!(outcome, Submit::Emit(_)));
}

#[test]
fn a_burst_collapses_to_one_flush_with_the_last_state() {
    let mut coalescer = PageEventCoalescer::new(WINDOW);
    let t0 = Instant::now();
    coalescer.submit(event("bt-1", "https://a.test/0"), t0);

    let first = coalescer.submit(
        event("bt-1", "https://a.test/1"),
        t0 + Duration::from_millis(10),
    );
    let second = coalescer.submit(
        event("bt-1", "https://a.test/2"),
        t0 + Duration::from_millis(20),
    );
    let third = coalescer.submit(
        event("bt-1", "https://a.test/3"),
        t0 + Duration::from_millis(30),
    );

    assert_eq!(first, Submit::FlushAfter(Duration::from_millis(90)));
    assert_eq!(second, Submit::Held);
    assert_eq!(third, Submit::Held);
    let flushed = coalescer.flush("bt-1", t0 + WINDOW).unwrap();
    assert_eq!(flushed.url, "https://a.test/3");
    assert!(coalescer.flush("bt-1", t0 + WINDOW).is_none());
}

#[test]
fn an_event_after_the_window_emits_at_once() {
    let mut coalescer = PageEventCoalescer::new(WINDOW);
    let t0 = Instant::now();
    coalescer.submit(event("bt-1", "https://a.test/0"), t0);

    let outcome = coalescer.submit(event("bt-1", "https://a.test/1"), t0 + WINDOW);

    assert!(matches!(outcome, Submit::Emit(_)));
}

#[test]
fn tabs_are_coalesced_independently() {
    let mut coalescer = PageEventCoalescer::new(WINDOW);
    let t0 = Instant::now();
    coalescer.submit(event("bt-1", "https://a.test/"), t0);

    let other = coalescer.submit(
        event("bt-2", "https://b.test/"),
        t0 + Duration::from_millis(5),
    );

    assert!(matches!(other, Submit::Emit(_)));
}

#[test]
fn a_held_event_flushes_even_when_nothing_follows() {
    let mut coalescer = PageEventCoalescer::new(WINDOW);
    let t0 = Instant::now();
    coalescer.submit(event("bt-1", "https://a.test/0"), t0);
    coalescer.submit(
        event("bt-1", "https://a.test/final"),
        t0 + Duration::from_millis(1),
    );

    assert_eq!(
        coalescer.flush("bt-1", t0 + WINDOW).unwrap().url,
        "https://a.test/final"
    );
}

#[test]
fn titles_are_cut_to_the_limit() {
    let long = "é".repeat(MAX_TITLE_CHARS + 50);

    assert_eq!(truncate_title(&long).chars().count(), MAX_TITLE_CHARS);
    assert_eq!(truncate_title("short"), "short");

    let mut coalescer = PageEventCoalescer::new(WINDOW);
    let Submit::Emit(emitted) = coalescer.submit(titled("bt-1", &long), Instant::now()) else {
        panic!("first event must emit");
    };
    assert_eq!(emitted.title.unwrap().chars().count(), MAX_TITLE_CHARS);
}

#[test]
fn the_sink_emits_the_first_event_and_flushes_the_last_of_a_burst() {
    let rig = rig();
    assert!(rig.open("s1", "bt-1").is_ok());
    let sink = ChildEventSink::with_interval(rig.env.clone(), Duration::from_millis(60));

    for step in 0..20 {
        sink.on_page_event(event("bt-1", &format!("https://a.test/{step}")));
    }
    assert_eq!(rig.emitter.events_named("browser:page-event").len(), 1);
    std::thread::sleep(Duration::from_millis(300));

    let urls: Vec<String> = rig
        .emitter
        .events_named("browser:page-event")
        .iter()
        .map(|payload| payload["url"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(urls, ["https://a.test/0", "https://a.test/19"]);
}

#[test]
fn a_page_that_rewrites_its_title_in_a_loop_does_not_flood_the_ui() {
    let rig = rig();
    assert!(rig.open("s1", "bt-1").is_ok());
    let sink = ChildEventSink::with_interval(rig.env.clone(), Duration::from_millis(100));
    let final_title = "z".repeat(600);

    for step in 0..1000 {
        let title = if step == 999 {
            final_title.clone()
        } else {
            format!("title {step}")
        };
        sink.on_page_event(titled("bt-1", &title));
    }
    std::thread::sleep(Duration::from_millis(400));

    let events = rig.emitter.events_named("browser:page-event");
    assert!(events.len() <= 2, "{} events", events.len());
    let last_title = events.last().unwrap()["title"].as_str().unwrap();
    assert_eq!(last_title.chars().count(), MAX_TITLE_CHARS);
    assert!(last_title.chars().all(|c| c == 'z'));
}

fn dev() -> Url {
    Url::parse("http://localhost:1420").unwrap()
}

#[test]
fn the_main_frame_refuses_data_and_blob_documents() {
    let crash = Url::parse(&crash_page_url()).unwrap();
    for raw in ["data:text/html,fake-login", "blob:https://a.test/x"] {
        let target = Url::parse(raw).unwrap();
        assert!(
            !allow_navigation_in(&target, Some(&dev()), true, FrameKind::Main),
            "{raw} in the main frame"
        );
    }
    assert!(allow_navigation_in(
        &crash,
        Some(&dev()),
        true,
        FrameKind::Main
    ));
}

#[test]
fn a_subframe_loads_data_and_blob_documents() {
    for raw in ["data:text/html,fake-login", "blob:https://a.test/x"] {
        let target = Url::parse(raw).unwrap();
        assert!(
            allow_navigation_in(&target, Some(&dev()), true, FrameKind::Sub),
            "{raw} in a subframe"
        );
    }
}

#[test]
fn the_main_frame_still_loads_web_pages_and_the_crash_page() {
    let crash = Url::parse(&crash_page_url()).unwrap();

    assert!(allow_navigation_in(&crash, None, false, FrameKind::Main));
    assert!(allow_navigation_in(
        &Url::parse("https://a.test/").unwrap(),
        None,
        false,
        FrameKind::Main
    ));
    assert!(allow_navigation_in(
        &Url::parse("about:blank").unwrap(),
        None,
        false,
        FrameKind::Main
    ));
}

#[test]
fn nergal_initiated_navigation_uses_the_main_frame_rule() {
    let policy = NavPolicy::new(None, false);

    assert!(!policy.allows(&Url::parse("data:text/html,x").unwrap()));
    assert!(policy.allows_in(&Url::parse("data:text/html,x").unwrap(), FrameKind::Sub));
}

#[cfg(unix)]
#[test]
fn profile_directories_are_private() {
    use std::os::unix::fs::PermissionsExt;

    let root = tempfile::tempdir().unwrap();
    let profile = root.path().join("browser-profiles").join("ws-1");

    create_private_dir_all(&profile).unwrap();

    for dir in [root.path().join("browser-profiles"), profile] {
        let mode = std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700, "{}", dir.display());
    }
}

#[cfg(unix)]
#[test]
fn an_existing_loose_profile_directory_is_tightened() {
    use std::os::unix::fs::PermissionsExt;

    let root = tempfile::tempdir().unwrap();
    let profile = root.path().join("browser-profiles").join("ws-1");
    std::fs::create_dir_all(&profile).unwrap();
    std::fs::set_permissions(&profile, std::fs::Permissions::from_mode(0o755)).unwrap();

    create_private_dir_all(&profile).unwrap();

    let mode = std::fs::metadata(&profile).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o700);
}
