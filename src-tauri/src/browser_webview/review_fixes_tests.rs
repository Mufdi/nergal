use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use anyhow::{Result, anyhow};

use super::bounds::Rect;
use super::commands::{
    BrowserEnv, OpenOutcome, SetStateRequest, close_all, close_session, navigate_tab, open_tab,
    set_state,
};
use super::crash_budget::crash_page_url;
use super::fake_host::{FakeChildHost, Rig, SLOT, rig};
use super::host::{ChildEvents, ChildHost, CreateSpec, HistoryAction, PageEvent};
use super::key_filter::{code_from_evdev, static_code};
use super::registry::EntryState;
use super::visibility::Visibility;

type Handshake = (Sender<()>, Receiver<()>);

struct ScriptedHost {
    inner: Arc<FakeChildHost>,
    block_create: Mutex<Option<Handshake>>,
    block_apply: Mutex<Option<Handshake>>,
    fail_next_create: AtomicBool,
    fail_close: AtomicBool,
    fail_apply: AtomicBool,
}

impl ScriptedHost {
    fn new(inner: Arc<FakeChildHost>) -> Arc<Self> {
        Arc::new(Self {
            inner,
            block_create: Mutex::new(None),
            block_apply: Mutex::new(None),
            fail_next_create: AtomicBool::new(false),
            fail_close: AtomicBool::new(false),
            fail_apply: AtomicBool::new(false),
        })
    }

    fn block_next_create(&self) -> (Receiver<()>, Sender<()>) {
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        *self.block_create.lock().unwrap() = Some((entered_tx, release_rx));
        (entered_rx, release_tx)
    }

    fn block_next_apply(&self) -> (Receiver<()>, Sender<()>) {
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        *self.block_apply.lock().unwrap() = Some((entered_tx, release_rx));
        (entered_rx, release_tx)
    }
}

fn park(slot: &Mutex<Option<Handshake>>) {
    let handshake = slot.lock().unwrap().take();
    if let Some((entered, release)) = handshake {
        entered.send(()).unwrap();
        release.recv().unwrap();
    }
}

impl ChildHost for ScriptedHost {
    fn create(&self, spec: &CreateSpec, events: Arc<dyn ChildEvents>) -> Result<()> {
        park(&self.block_create);
        self.inner.create(spec, events)?;
        if self.fail_next_create.swap(false, Ordering::SeqCst) {
            return Err(anyhow!("scripted create failure"));
        }
        Ok(())
    }

    fn apply(&self, label: &str, visibility: Visibility, rect: Rect) -> Result<()> {
        park(&self.block_apply);
        if self.fail_apply.load(Ordering::SeqCst) {
            return Err(anyhow!("scripted apply failure"));
        }
        self.inner.apply(label, visibility, rect)
    }

    fn navigate(&self, label: &str, url: &str) -> Result<()> {
        self.inner.navigate(label, url)
    }

    fn history(&self, label: &str, action: HistoryAction) -> Result<()> {
        self.inner.history(label, action)
    }

    fn close(&self, label: &str) -> Result<()> {
        if self.fail_close.load(Ordering::SeqCst) {
            return Err(anyhow!("scripted close failure"));
        }
        self.inner.close(label)
    }

    fn focus(&self, label: &str) -> Result<()> {
        self.inner.focus(label)
    }

    fn focus_host(&self) -> Result<()> {
        self.inner.focus_host()
    }

    fn window_active(&self) -> bool {
        self.inner.window_active()
    }
}

fn scripted(rig: &Rig) -> (BrowserEnv, Arc<ScriptedHost>) {
    let host = ScriptedHost::new(rig.host.clone());
    let env = BrowserEnv {
        host: host.clone(),
        ..rig.env.clone()
    };
    (env, host)
}

fn open_on(env: &BrowserEnv, rig: &Rig, tab: &str) -> Result<OpenOutcome, String> {
    open_tab(
        env,
        &rig.db,
        rig.platform_data_dir(),
        rig.request("s1", tab, "https://a.test/"),
    )
}

fn state(tab: &str, rect: Rect, visible: bool, seq: u64) -> SetStateRequest {
    SetStateRequest {
        tab_id: tab.into(),
        rect,
        visible,
        overlay: false,
        seq,
    }
}

fn settle() {
    thread::sleep(Duration::from_millis(150));
}

fn last_call_closes(rig: &Rig, label: &str) -> bool {
    use super::fake_host::HostCall;
    rig.host
        .calls()
        .iter()
        .rev()
        .find_map(|call| match call {
            HostCall::Close(l) if l == label => Some(true),
            HostCall::Create(spec) if spec.label == label => Some(false),
            HostCall::Apply { label: l, .. } if l == label => Some(false),
            _ => None,
        })
        .unwrap_or(false)
}

#[test]
fn a_superseded_open_does_not_close_the_newer_open() {
    let rig = rig();
    let (env, host) = scripted(&rig);
    let (entered, release) = host.block_next_create();
    let first = {
        let (env, rig_db, dir, request) = (
            env.clone(),
            rig.db.clone(),
            rig.platform_data_dir(),
            rig.request("s1", "bt-1", "https://a.test/"),
        );
        thread::spawn(move || open_tab(&env, &rig_db, dir, request))
    };
    entered.recv().unwrap();
    close_all(&env).unwrap();
    let second = {
        let (env, rig_db, dir, request) = (
            env.clone(),
            rig.db.clone(),
            rig.platform_data_dir(),
            rig.request("s1", "bt-1", "https://a.test/"),
        );
        thread::spawn(move || open_tab(&env, &rig_db, dir, request))
    };
    settle();
    release.send(()).unwrap();

    assert_eq!(first.join().unwrap(), Ok(OpenOutcome::Superseded));
    assert_eq!(second.join().unwrap(), Ok(OpenOutcome::Created));

    assert_eq!(rig.registry.state("bt-1"), Some(EntryState::Live));
    assert!(
        !last_call_closes(&rig, "browser-bt-1"),
        "the newer open's webview must stay open"
    );
}

#[test]
fn a_failed_superseded_create_leaves_the_newer_entry() {
    let rig = rig();
    let (env, host) = scripted(&rig);
    let (entered, release) = host.block_next_create();
    host.fail_next_create.store(true, Ordering::SeqCst);
    let first = {
        let (env, db, dir, request) = (
            env.clone(),
            rig.db.clone(),
            rig.platform_data_dir(),
            rig.request("s1", "bt-1", "https://a.test/"),
        );
        thread::spawn(move || open_tab(&env, &db, dir, request))
    };
    entered.recv().unwrap();
    close_all(&env).unwrap();
    let second = {
        let (env, db, dir, request) = (
            env.clone(),
            rig.db.clone(),
            rig.platform_data_dir(),
            rig.request("s1", "bt-1", "https://a.test/"),
        );
        thread::spawn(move || open_tab(&env, &db, dir, request))
    };
    settle();
    release.send(()).unwrap();

    assert!(first.join().unwrap().is_err());
    assert_eq!(second.join().unwrap(), Ok(OpenOutcome::Created));
    assert_eq!(rig.registry.state("bt-1"), Some(EntryState::Live));
}

#[test]
fn concurrent_applies_end_with_the_newest_state() {
    let rig = rig();
    let (env, host) = scripted(&rig);
    assert_eq!(open_on(&env, &rig, "bt-1"), Ok(OpenOutcome::Created));
    let (entered, release) = host.block_next_apply();
    let older = {
        let env = env.clone();
        thread::spawn(move || set_state(&env, state("bt-1", SLOT, true, 7)))
    };
    entered.recv().unwrap();
    let newer = {
        let env = env.clone();
        thread::spawn(move || set_state(&env, state("bt-1", SLOT, false, 8)))
    };
    settle();
    release.send(()).unwrap();
    older.join().unwrap().unwrap();
    newer.join().unwrap().unwrap();

    let last = rig.host.applies().last().cloned().unwrap();
    assert_eq!(last.1, Visibility::Hidden, "the page must end hidden");
}

#[test]
fn a_failed_victim_close_does_not_strand_a_pending_entry() {
    let rig = rig();
    let (env, host) = scripted(&rig);
    for index in 1..=12 {
        let tab = format!("bt-{index}");
        assert_eq!(open_on(&env, &rig, &tab), Ok(OpenOutcome::Created));
        set_state(&env, state(&tab, SLOT, false, 2)).unwrap();
    }
    host.fail_close.store(true, Ordering::SeqCst);

    assert!(open_on(&env, &rig, "bt-13").is_err());

    assert_eq!(rig.registry.state("bt-13"), None);
    assert_eq!(rig.registry.live_count(), 12);
    host.fail_close.store(false, Ordering::SeqCst);
    assert_eq!(open_on(&env, &rig, "bt-13"), Ok(OpenOutcome::Created));
}

#[test]
fn a_failed_apply_after_creation_leaves_no_live_child() {
    let rig = rig();
    let (env, host) = scripted(&rig);
    host.fail_apply.store(true, Ordering::SeqCst);

    assert!(open_on(&env, &rig, "bt-1").is_err());

    assert_eq!(rig.registry.state("bt-1"), None);
    assert!(last_call_closes(&rig, "browser-bt-1"));
}

#[test]
fn a_failed_recreation_keeps_the_dormant_entry() {
    let rig = rig();
    let (env, host) = scripted(&rig);
    assert_eq!(open_on(&env, &rig, "bt-1"), Ok(OpenOutcome::Created));
    rig.registry
        .set_current_url("bt-1", "https://a.test/deep/page");
    assert!(rig.registry.mark_dormant("bt-1"));
    host.fail_next_create.store(true, Ordering::SeqCst);

    assert!(set_state(&env, state("bt-1", SLOT, true, 2)).is_err());

    assert_eq!(rig.registry.state("bt-1"), Some(EntryState::Dormant));
    assert_eq!(
        rig.registry.url("bt-1").as_deref(),
        Some("https://a.test/deep/page")
    );
    assert_eq!(rig.registry.load_state("bt-1").unwrap().url_seq, 1);
    set_state(&env, state("bt-1", SLOT, true, 3)).unwrap();
    assert_eq!(rig.registry.state("bt-1"), Some(EntryState::Live));
}

#[test]
fn a_recreation_to_an_app_origin_url_is_refused() {
    let rig = rig();
    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));
    rig.registry
        .set_current_url("bt-1", "http://localhost:1420/");
    assert!(rig.registry.mark_dormant("bt-1"));

    assert!(set_state(&rig.env, state("bt-1", SLOT, true, 2)).is_err());

    assert_eq!(rig.host.creates().len(), 1);
    assert_eq!(rig.registry.state("bt-1"), Some(EntryState::Dormant));
}

#[test]
fn navigating_a_live_tab_waits_for_the_engine_to_move_the_tracked_url() {
    let rig = rig();
    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));
    rig.registry.set_current_url("bt-1", "https://a.test/a");
    assert_eq!(rig.registry.load_state("bt-1").unwrap().url_seq, 1);

    navigate_tab(&rig.env, "bt-1", "https://a.test/b").unwrap();

    assert_eq!(rig.registry.load_state("bt-1").unwrap().url_seq, 1);
    assert_eq!(
        rig.registry.current_url("bt-1").as_deref(),
        Some("https://a.test/a")
    );
    rig.host
        .fire_page_event(page_event("https://a.test/b", false));
    assert_eq!(rig.registry.load_state("bt-1").unwrap().url_seq, 2);
}

#[test]
fn navigating_a_dormant_tab_moves_the_tracked_url_once() {
    let rig = rig();
    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));
    rig.registry.set_current_url("bt-1", "https://a.test/a");
    assert!(rig.registry.mark_dormant("bt-1"));

    navigate_tab(&rig.env, "bt-1", "https://a.test/b").unwrap();

    assert_eq!(
        rig.registry.current_url("bt-1").as_deref(),
        Some("https://a.test/b")
    );
    assert_eq!(rig.registry.load_state("bt-1").unwrap().url_seq, 2);
}

#[test]
fn navigating_to_the_app_origin_is_refused_and_never_tracked() {
    let rig = rig();
    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));
    assert!(rig.registry.mark_dormant("bt-1"));

    assert!(navigate_tab(&rig.env, "bt-1", "http://localhost:1420/").is_err());

    assert_eq!(
        rig.registry.current_url("bt-1").as_deref(),
        Some("https://a.test/")
    );
    assert_eq!(rig.registry.load_state("bt-1").unwrap().url_seq, 0);
}

fn page_event(url: &str, loading: bool) -> PageEvent {
    PageEvent {
        tab_id: "bt-1".into(),
        url: url.into(),
        title: None,
        loading,
        can_back: false,
        can_forward: false,
    }
}

fn emitted_urls(rig: &Rig) -> Vec<String> {
    rig.emitter
        .events_named("browser:page-event")
        .iter()
        .filter_map(|payload| payload["url"].as_str().map(str::to_string))
        .collect()
}

#[test]
fn only_the_generated_crash_page_is_masked_in_page_events() {
    let rig = rig();
    assert_eq!(rig.open("s1", "bt-1"), Ok(OpenOutcome::Created));
    rig.registry.set_current_url("bt-1", "https://bank.test/");

    rig.host
        .fire_page_event(page_event("data:text/html,fake-login", false));
    rig.host
        .fire_page_event(page_event(&crash_page_url(), false));

    assert_eq!(
        emitted_urls(&rig),
        ["data:text/html,fake-login", "data:text/html,fake-login"]
    );
}

fn keymap_codes() -> Vec<String> {
    let source = include_str!("../../../src/lib/keymap.ts");
    let start = source.find("export const KEY_TO_CODE").unwrap();
    let block = &source[start..];
    let block = &block[..block.find("\n};").unwrap()];
    let mut codes = Vec::new();
    for line in block
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
    {
        let mut rest = line;
        while let Some(colon) = rest.find(": \"") {
            let tail = &rest[colon + 3..];
            let end = tail.find('"').unwrap();
            codes.push(tail[..end].to_string());
            rest = &tail[end..];
        }
    }
    codes
}

#[test]
fn every_key_the_keymap_can_produce_is_interceptable() {
    let codes = keymap_codes();
    assert!(
        codes.len() > 60,
        "the keymap scan found {} codes",
        codes.len()
    );
    let missing: Vec<_> = codes
        .iter()
        .filter(|code| static_code(code).is_none())
        .collect();
    assert!(
        missing.is_empty(),
        "keys missing from the table: {missing:?}"
    );
}

#[test]
fn navigation_keys_map_from_their_hardware_codes() {
    for (evdev, code) in [
        (102, "Home"),
        (104, "PageUp"),
        (107, "End"),
        (109, "PageDown"),
    ] {
        assert_eq!(code_from_evdev(evdev + 8), Some(code));
    }
}

#[test]
fn closing_a_session_drops_leftover_placeholders() {
    let rig = rig();
    assert!(
        rig.registry
            .upsert_desired("bt-late", 3, Default::default(), true)
    );

    close_session(&rig.env, "s1").unwrap();

    assert_eq!(rig.registry.state("bt-late"), None);
}
