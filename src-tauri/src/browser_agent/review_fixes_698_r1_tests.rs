use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::json;

use super::dialogs::{DialogAnswer, DialogKind, DialogSink, expire_dialogs};
use super::engine_host::{EngineRig, engine_rig, opaque_white};
use super::fake_host::ScriptedCall;
use super::host::BrowserAgentHost;
use super::patch_host::{PatchHost, patch_rig};
use super::shared::BrowserAgentShared;

const OK: &str = r#"{"ok":true}"#;

fn raise_on_click(engine: &EngineRig, kind: DialogKind) {
    let shared = engine.fake.shared_arc();
    engine
        .fake
        .script(ScriptedCall::json(OK).with_effect(move || {
            let now = shared.access.now();
            shared.on_script_dialog("bt-1", kind, "Delete?", None, now);
        }));
}

#[derive(Default)]
struct RecordingSink {
    answered: Mutex<Vec<(u64, DialogAnswer)>>,
    forgotten: Mutex<Vec<u64>>,
}

impl DialogSink for RecordingSink {
    fn answer(&self, id: u64, answer: DialogAnswer) {
        self.answered.lock().unwrap().push((id, answer));
    }

    fn forget(&self, id: u64) {
        self.forgotten.lock().unwrap().push(id);
    }
}

fn shared_with_sink() -> (BrowserAgentShared, Arc<RecordingSink>) {
    let shared = BrowserAgentShared::new();
    let sink = Arc::new(RecordingSink::default());
    shared.attach_dialog_sink(sink.clone());
    (shared, sink)
}

#[tokio::test(start_paused = true)]
async fn dialog_raised_in_response_to_an_answer_is_held() {
    let engine = engine_rig();
    raise_on_click(&engine, DialogKind::Confirm);
    engine.tool("browser_click", json!({"ref": "e2"})).await;
    tokio::time::advance(Duration::from_secs(5)).await;

    let accept = engine
        .tool("browser_dialog", json!({"action": "accept"}))
        .await;
    let shared = engine.host.shared();
    let chained = shared.on_script_dialog(
        "bt-1",
        DialogKind::Alert,
        "Deleted",
        None,
        shared.access.now(),
    );

    assert!(!accept.is_error, "{:?}", accept.body);
    assert!(chained, "the dialog the answer caused is the agent's");
    assert_eq!(
        shared.dialogs.info("bt-1").map(|info| info.message),
        Some("Deleted".to_string())
    );
}

#[tokio::test(start_paused = true)]
async fn the_window_after_an_answer_is_the_indicator_tail() {
    let engine = engine_rig();
    raise_on_click(&engine, DialogKind::Confirm);
    engine.tool("browser_click", json!({"ref": "e2"})).await;
    engine
        .tool("browser_dialog", json!({"action": "dismiss"}))
        .await;
    tokio::time::advance(Duration::from_secs(4)).await;

    let shared = engine.host.shared();
    let late = shared.on_script_dialog(
        "bt-1",
        DialogKind::Alert,
        "Timer",
        None,
        shared.access.now(),
    );

    assert!(!late, "an idle agent lets a later dialog show natively");
}

#[tokio::test(start_paused = true)]
async fn answering_when_nothing_is_held_does_not_mark_the_agent_as_acting() {
    let engine = engine_rig();

    let reply = engine
        .tool("browser_dialog", json!({"action": "accept"}))
        .await;
    let shared = engine.host.shared();
    let held = shared.on_script_dialog(
        "bt-1",
        DialogKind::Alert,
        "Timer",
        None,
        shared.access.now(),
    );

    assert_eq!(reply.reason(), "no_dialog");
    assert!(!held);
}

#[tokio::test(start_paused = true)]
async fn dialog_held_while_the_tab_is_prepared() {
    let raised = Arc::new(AtomicBool::new(false));
    let flag = raised.clone();
    let patched = patch_rig(|engine| {
        let shared = engine.inner.shared_arc();
        PatchHost::raising_while_the_tab_goes_live(engine, move || {
            let now = shared.access.now();
            flag.store(
                shared.on_script_dialog("bt-1", DialogKind::Alert, "Timer", None, now),
                Ordering::SeqCst,
            );
        })
    });

    let click = patched.tool("browser_click", json!({"ref": "e2"})).await;

    assert!(raised.load(Ordering::SeqCst), "the dialog was held");
    assert!(click.is_error, "{:?}", click.body);
    assert_eq!(click.reason(), "dialog_open");
    assert!(
        patched.fake.engine_calls().is_empty(),
        "no click reached the page"
    );
}

#[tokio::test(start_paused = true)]
async fn a_screenshot_that_times_out_after_a_crash_says_the_page_crashed() {
    let patched = patch_rig(PatchHost::crashing_snapshot);
    patched.fake.script(ScriptedCall::json(
        &json!({
            "ok": true, "x": 0.0, "y": 0.0, "width": 1000, "height": 700,
            "devicePixelRatio": 1.0, "scrollHeight": 700.0, "scrollWidth": 1000.0,
        })
        .to_string(),
    ));
    patched.engine.script_snapshot(Ok(opaque_white(10, 10)));

    let reply = patched.tool("browser_screenshot", json!({})).await;

    assert_eq!(reply.reason(), "page_unresponsive");
    assert!(reply.message().contains("crashed"), "{}", reply.message());
}

#[test]
fn clear_all_dismisses_every_held_dialog_before_forgetting_it() {
    let (shared, sink) = shared_with_sink();
    let now = shared.access.now();
    let first = shared
        .dialogs
        .hold("bt-1", DialogKind::Confirm, "A", None, now);
    let second = shared
        .dialogs
        .hold("bt-2", DialogKind::Prompt, "B", Some("x"), now);

    shared.clear_all();

    let mut answered = sink.answered.lock().unwrap().clone();
    answered.sort_by_key(|(id, _)| *id);
    assert_eq!(
        answered,
        vec![
            (first, DialogAnswer::Dismiss),
            (second, DialogAnswer::Dismiss)
        ]
    );
    assert!(!shared.dialogs.any_held());
}

#[cfg(target_os = "linux")]
#[test]
fn a_crash_clears_that_tabs_dialog_and_forgets_it() {
    let (shared, sink) = shared_with_sink();
    let now = shared.access.now();
    let crashed = shared
        .dialogs
        .hold("bt-1", DialogKind::Alert, "A", None, now);
    shared
        .dialogs
        .hold("bt-2", DialogKind::Alert, "B", None, now);

    shared.record_crash("bt-1");

    assert_eq!(shared.dialogs.info("bt-1"), None);
    assert!(shared.dialogs.info("bt-2").is_some());
    assert_eq!(*sink.forgotten.lock().unwrap(), vec![crashed]);
    assert!(sink.answered.lock().unwrap().is_empty());
}

#[test]
fn closing_a_tab_forgets_its_dialog() {
    let (shared, sink) = shared_with_sink();
    let now = shared.access.now();
    let id = shared
        .dialogs
        .hold("bt-1", DialogKind::Alert, "A", None, now);

    shared.forget_tab("s1", "bt-1");

    assert_eq!(shared.dialogs.info("bt-1"), None);
    assert_eq!(*sink.forgotten.lock().unwrap(), vec![id]);
}

#[cfg(target_os = "linux")]
#[test]
fn held_dialog_is_released_with_its_page() {
    let (shared, _sink) = shared_with_sink();
    let now = shared.access.now();
    for tab in ["bt-1", "bt-2", "bt-3"] {
        shared.dialogs.hold(tab, DialogKind::Alert, "A", None, now);
    }

    shared.record_crash("bt-1");
    shared.forget_tab("s1", "bt-2");
    shared.clear_all();

    for tab in ["bt-1", "bt-2", "bt-3"] {
        assert_eq!(shared.dialogs.info(tab), None, "{tab}");
    }
}

#[tokio::test(start_paused = true)]
async fn the_sweep_forgets_the_dialog_of_a_tab_the_user_closed() {
    let engine = engine_rig();
    let sink = Arc::new(RecordingSink::default());
    engine.host.shared().attach_dialog_sink(sink.clone());
    let now = engine.host.access().now();
    let orphan = engine
        .host
        .shared()
        .dialogs
        .hold("bt-gone", DialogKind::Alert, "A", None, now);
    let live = engine
        .host
        .shared()
        .dialogs
        .hold("bt-1", DialogKind::Alert, "B", None, now);

    let swept = expire_dialogs(&*engine.host, now);

    assert_eq!(swept, 1);
    assert_eq!(*sink.forgotten.lock().unwrap(), vec![orphan]);
    assert_eq!(
        engine.host.shared().dialogs.info("bt-1").map(|i| i.id),
        Some(live)
    );
}

#[test]
fn a_dialog_message_is_cut_before_it_is_stored() {
    let shared = BrowserAgentShared::new();
    let huge = "m".repeat(2_000_000);
    let default = "d".repeat(2_000_000);

    shared.dialogs.hold(
        "bt-1",
        DialogKind::Prompt,
        &huge,
        Some(&default),
        shared.access.now(),
    );

    let stored = shared.dialogs.info("bt-1").expect("held");
    assert_eq!(stored.message.chars().count(), 500);
    assert_eq!(
        stored.default_text.map(|text| text.chars().count()),
        Some(500)
    );
}
