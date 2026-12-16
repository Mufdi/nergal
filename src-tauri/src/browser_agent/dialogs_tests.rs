use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::commands::{access_set, session_closed, stop};
use super::dialogs::{
    DIALOG_TTL, DialogAnswer, DialogDecision, DialogInfo, DialogKind, DialogSlot, dialog_decision,
    dismiss_if_held, dismisses_dialog, expire_dialogs, needs_page,
};
use super::engine_host::{EngineRig, engine_rig};
use super::fake_host::{Load, ManualClock, ScriptedCall};
use super::host::BrowserAgentHost;
use super::shared::BrowserAgentShared;
use super::stop::stop_all_active;
use super::tabs::{Mirror, MirrorTab, Render};

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

fn tab(id: &str) -> MirrorTab {
    MirrorTab {
        tab_id: id.to_string(),
        url: "http://localhost:8765/".to_string(),
        title: String::new(),
        render: Render::Webview,
    }
}

fn shared_with_clock() -> (Arc<ManualClock>, BrowserAgentShared) {
    let clock = ManualClock::new();
    let shared = BrowserAgentShared::with_clock(clock.clone());
    shared.set_mirror(
        "s1",
        Mirror {
            active_tab_id: Some("bt-1".into()),
            tabs: vec![tab("bt-1")],
        },
    );
    shared.access.grant("s1");
    (clock, shared)
}

fn hold(engine: &EngineRig, tab: &str, kind: DialogKind, message: &str) -> u64 {
    let now = engine.host.access().now();
    engine
        .host
        .shared()
        .dialogs
        .hold(tab, kind, message, None, now)
}

#[test]
fn the_slot_holds_one_dialog_per_tab_and_reports_its_info() {
    let slot = DialogSlot::new();
    let now = Instant::now();

    let id = slot.hold("bt-1", DialogKind::Prompt, "Name?", Some("Ada"), now);
    slot.hold("bt-2", DialogKind::Alert, "Saved", None, now);

    assert_eq!(
        slot.info("bt-1"),
        Some(DialogInfo {
            id,
            kind: DialogKind::Prompt,
            message: "Name?".into(),
            default_text: Some("Ada".into()),
        })
    );
    assert_eq!(
        slot.info("bt-2").map(|info| info.kind),
        Some(DialogKind::Alert)
    );
    assert_eq!(slot.info("bt-3"), None);
}

#[test]
fn every_held_dialog_gets_its_own_id() {
    let slot = DialogSlot::new();
    let now = Instant::now();

    let first = slot.hold("bt-1", DialogKind::Alert, "a", None, now);
    let second = slot.hold("bt-2", DialogKind::Alert, "b", None, now);

    assert_ne!(first, second);
}

#[test]
fn status_reads_the_dialog() {
    let slot = DialogSlot::new();
    slot.hold("bt-1", DialogKind::Confirm, "Delete?", None, Instant::now());

    assert_eq!(
        slot.status("bt-1"),
        json!({"type": "confirm", "message": "Delete?", "default_text": null})
    );
    assert_eq!(slot.status("bt-9"), Value::Null);
}

#[test]
fn taking_the_dialog_empties_the_slot() {
    let slot = DialogSlot::new();
    let id = slot.hold("bt-1", DialogKind::Alert, "Saved", None, Instant::now());

    let taken = slot.take("bt-1").expect("the held dialog");

    assert_eq!(taken.id, id);
    assert_eq!(slot.info("bt-1"), None);
}

#[test]
fn taking_a_dialog_when_none_is_held_is_no_dialog() {
    let slot = DialogSlot::new();

    let error = slot.take("bt-1").expect_err("nothing is held");

    assert_eq!(error.reason, "no_dialog");
}

#[test]
fn a_held_dialog_expires_after_sixty_seconds() {
    let slot = DialogSlot::new();
    let start = Instant::now();
    let id = slot.hold("bt-1", DialogKind::Confirm, "Delete?", None, start);

    assert!(slot.expire(start + DIALOG_TTL - secs(1)).is_empty());
    assert_eq!(slot.info("bt-1").map(|info| info.id), Some(id));
    assert_eq!(
        slot.expire(start + DIALOG_TTL),
        vec![("bt-1".to_string(), id)]
    );
    assert_eq!(slot.info("bt-1"), None);
}

#[test]
fn the_second_dialog_keeps_its_own_timer() {
    let slot = DialogSlot::new();
    let start = Instant::now();
    let first = slot.hold("bt-1", DialogKind::Alert, "one", None, start);
    slot.take("bt-1").expect("the first dialog was answered");
    let second = slot.hold("bt-1", DialogKind::Alert, "two", None, start + secs(50));

    assert!(!slot.release_if("bt-1", first));
    assert!(slot.expire(start + secs(60)).is_empty());
    assert_eq!(slot.info("bt-1").map(|info| info.id), Some(second));
    assert_eq!(
        slot.expire(start + secs(110)),
        vec![("bt-1".to_string(), second)]
    );
}

#[test]
fn releasing_by_id_removes_only_the_matching_dialog() {
    let slot = DialogSlot::new();
    let id = slot.hold("bt-1", DialogKind::Alert, "one", None, Instant::now());

    assert!(!slot.release_if("bt-1", id + 1));
    assert!(slot.info("bt-1").is_some());
    assert!(slot.release_if("bt-1", id));
    assert_eq!(slot.info("bt-1"), None);
}

#[test]
fn the_tools_that_need_the_page_are_the_ones_a_dialog_blocks() {
    for tool in [
        "browser_snapshot",
        "browser_click",
        "browser_type",
        "browser_fill",
        "browser_select",
        "browser_press_key",
        "browser_scroll",
        "browser_wait",
        "browser_hover",
        "browser_drag",
        "browser_console",
        "browser_evaluate",
        "browser_screenshot",
        "browser_upload",
    ] {
        assert!(needs_page(tool), "{tool} needs the page");
    }
    for tool in [
        "browser_dialog",
        "browser_tabs",
        "browser_history",
        "browser_navigate",
    ] {
        assert!(!needs_page(tool), "{tool} does not need the page");
    }
}

#[test]
fn navigate_history_and_closing_a_tab_dismiss_a_held_dialog() {
    assert!(dismisses_dialog(
        "browser_navigate",
        &json!({"url": "http://localhost:8765/"})
    ));
    assert!(dismisses_dialog(
        "browser_history",
        &json!({"action": "back"})
    ));
    assert!(dismisses_dialog(
        "browser_tabs",
        &json!({"action": "close", "tab_id": "bt-1"})
    ));
    assert!(!dismisses_dialog(
        "browser_tabs",
        &json!({"action": "list"})
    ));
    assert!(!dismisses_dialog("browser_click", &json!({"ref": "e1"})));
}

#[test]
fn a_dialog_is_handled_only_while_the_permission_is_on_and_the_agent_acts_on_that_tab() {
    assert_eq!(dialog_decision(true, true), DialogDecision::Handled);
    assert_eq!(dialog_decision(true, false), DialogDecision::Native);
    assert_eq!(dialog_decision(false, true), DialogDecision::Native);
    assert_eq!(dialog_decision(false, false), DialogDecision::Native);
}

#[test]
fn a_dialog_raised_during_an_agent_action_is_held() {
    let (clock, shared) = shared_with_clock();
    let _guard = shared.access.begin("s1", Some("bt-1"));

    let handled = shared.on_script_dialog(
        "bt-1",
        DialogKind::Alert,
        "Saved",
        None,
        clock.now_for_test(),
    );

    assert!(handled);
    assert_eq!(
        shared.dialogs.info("bt-1").map(|info| info.message),
        Some("Saved".to_string())
    );
}

#[test]
fn a_dialog_in_the_indicator_tail_is_still_held() {
    let (clock, shared) = shared_with_clock();
    drop(shared.access.begin("s1", Some("bt-1")));
    clock.advance(secs(2));

    let handled = shared.on_script_dialog(
        "bt-1",
        DialogKind::Confirm,
        "Delete?",
        None,
        clock.now_for_test(),
    );

    assert!(handled);
}

#[test]
fn a_user_dialog_while_the_agent_is_idle_stays_native() {
    let (clock, shared) = shared_with_clock();
    drop(shared.access.begin("s1", Some("bt-1")));
    clock.advance(secs(10));

    let handled = shared.on_script_dialog(
        "bt-1",
        DialogKind::Alert,
        "Timer",
        None,
        clock.now_for_test(),
    );

    assert!(!handled);
    assert_eq!(shared.dialogs.info("bt-1"), None);
    assert!(shared.native_dialog_recent("bt-1", clock.now_for_test()));
}

#[test]
fn a_dialog_while_the_permission_is_off_stays_native() {
    let (clock, shared) = shared_with_clock();
    let _guard = shared.access.begin("s1", Some("bt-1"));
    shared.access.revoke("s1");

    let handled =
        shared.on_script_dialog("bt-1", DialogKind::Alert, "Hi", None, clock.now_for_test());

    assert!(!handled);
    assert_eq!(shared.dialogs.info("bt-1"), None);
    assert!(shared.native_dialog_recent("bt-1", clock.now_for_test()));
}

#[test]
fn a_held_dialog_is_dismissed_by_the_timer_task_when_no_call_arrives() {
    let engine = engine_rig();
    let start = engine.host.access().now();
    let id = engine
        .host
        .shared()
        .dialogs
        .hold("bt-1", DialogKind::Confirm, "Delete?", None, start);

    assert_eq!(expire_dialogs(&*engine.host, start + secs(59)), 0);
    assert!(engine.host.answers().is_empty());
    assert_eq!(expire_dialogs(&*engine.host, start + DIALOG_TTL), 1);

    assert_eq!(
        engine.host.answers(),
        vec![("bt-1".to_string(), id, DialogAnswer::Dismiss)]
    );
    assert_eq!(engine.host.shared().dialogs.info("bt-1"), None);
}

#[test]
fn the_timer_of_an_answered_dialog_does_not_dismiss_the_newer_one() {
    let engine = engine_rig();
    let dialogs = &engine.host.shared().dialogs;
    let start = engine.host.access().now();
    let first = dialogs.hold("bt-1", DialogKind::Alert, "one", None, start);
    dialogs.take("bt-1").expect("the first dialog was answered");
    let second = dialogs.hold("bt-1", DialogKind::Alert, "two", None, start + secs(50));

    assert!(!dismiss_if_held(&*engine.host, "bt-1", first));
    assert!(engine.host.answers().is_empty());
    assert_eq!(dialogs.info("bt-1").map(|info| info.id), Some(second));

    assert!(dismiss_if_held(&*engine.host, "bt-1", second));
    assert_eq!(
        engine.host.answers(),
        vec![("bt-1".to_string(), second, DialogAnswer::Dismiss)]
    );
}

type StopPath = fn(&dyn BrowserAgentHost);

fn stop_paths() -> Vec<(&'static str, StopPath)> {
    vec![
        ("the stop button and leader k", |host| stop(host, "s1")),
        ("the toolbar toggle", |host| access_set(host, "s1", false)),
        ("the prune hook", |host| session_closed(host, "s1")),
        ("the OS chord", |host| {
            stop_all_active(host, host.access().now());
        }),
    ]
}

#[test]
fn every_way_of_stopping_dismisses_the_held_dialog_once() {
    for (label, path) in stop_paths() {
        let engine = engine_rig();
        let id = hold(&engine, "bt-1", DialogKind::Confirm, "Delete?");
        drop(engine.host.access().begin("s1", Some("bt-1")));

        path(&*engine.host);

        assert_eq!(
            engine.host.answers(),
            vec![("bt-1".to_string(), id, DialogAnswer::Dismiss)],
            "{label}"
        );
        assert_eq!(engine.host.shared().dialogs.info("bt-1"), None, "{label}");
    }
}

#[test]
fn stopping_dismisses_one_dialog_per_tab_of_the_session_and_no_other() {
    let engine = engine_rig();
    engine
        .fake
        .add_tab("s1", "bt-2", "http://localhost:8765/b", "B", false);
    engine
        .fake
        .add_tab("s2", "bt-5", "http://localhost:8765/c", "C", true);
    let first = hold(&engine, "bt-1", DialogKind::Alert, "one");
    let second = hold(&engine, "bt-2", DialogKind::Alert, "two");
    let other = hold(&engine, "bt-5", DialogKind::Alert, "three");

    stop(&*engine.host, "s1");

    let mut answered = engine.host.answers();
    answered.sort_by_key(|(_, id, _)| *id);
    assert_eq!(
        answered,
        vec![
            ("bt-1".to_string(), first, DialogAnswer::Dismiss),
            ("bt-2".to_string(), second, DialogAnswer::Dismiss),
        ]
    );
    assert_eq!(
        engine
            .host
            .shared()
            .dialogs
            .info("bt-5")
            .map(|info| info.id),
        Some(other)
    );
}

#[tokio::test(start_paused = true)]
async fn a_call_that_needs_the_page_returns_dialog_open_at_once() {
    let engine = engine_rig();
    hold(&engine, "bt-1", DialogKind::Confirm, "Delete?");
    let calls = [
        ("browser_snapshot", json!({})),
        ("browser_click", json!({"ref": "e1"})),
        ("browser_type", json!({"ref": "e1", "text": "x"})),
        (
            "browser_fill",
            json!({"fields": [{"ref": "e1", "value": "x"}]}),
        ),
        ("browser_select", json!({"ref": "e1", "value": "a"})),
        ("browser_press_key", json!({"key": "Enter"})),
        ("browser_scroll", json!({"direction": "down"})),
        ("browser_wait", json!({"text": "Done", "ms": 5000})),
        ("browser_hover", json!({"ref": "e1"})),
        ("browser_drag", json!({"from_ref": "e1", "to_ref": "e2"})),
        ("browser_console", json!({})),
        ("browser_evaluate", json!({"code": "return 1"})),
        ("browser_screenshot", json!({})),
        (
            "browser_upload",
            json!({"ref": "e1", "paths": ["/work/report.pdf"]}),
        ),
    ];

    for (tool, args) in calls {
        let started = tokio::time::Instant::now();
        let reply = engine.tool(tool, args).await;

        assert!(reply.is_error, "{tool}: {:?}", reply.body);
        assert_eq!(reply.reason(), "dialog_open", "{tool}");
        assert!(reply.message().contains("Delete?"), "{tool}");
        assert!(started.elapsed() < Duration::from_millis(200), "{tool}");
    }
    assert!(engine.fake.engine_calls().is_empty());
}

#[tokio::test(start_paused = true)]
async fn the_dialog_tool_and_the_tab_list_still_run_while_a_dialog_is_held() {
    let engine = engine_rig();
    hold(&engine, "bt-1", DialogKind::Confirm, "Delete?");

    let status = engine
        .tool("browser_dialog", json!({"action": "status"}))
        .await;
    let tabs = engine.tool("browser_tabs", json!({"action": "list"})).await;

    assert!(!status.is_error, "{:?}", status.body);
    assert_eq!(status.body["ok"], true);
    assert_eq!(
        status.body["dialog"],
        json!({"type": "confirm", "message": "Delete?", "default_text": null})
    );
    assert!(!tabs.is_error, "{:?}", tabs.body);
}

#[tokio::test(start_paused = true)]
async fn status_is_null_when_no_dialog_is_held() {
    let engine = engine_rig();

    let status = engine
        .tool("browser_dialog", json!({"action": "status"}))
        .await;

    assert!(!status.is_error, "{:?}", status.body);
    assert_eq!(status.body["ok"], true);
    assert_eq!(status.body["dialog"], Value::Null);
}

#[tokio::test(start_paused = true)]
async fn accepting_with_no_held_dialog_is_no_dialog() {
    let engine = engine_rig();

    let reply = engine
        .tool("browser_dialog", json!({"action": "accept"}))
        .await;

    assert!(reply.is_error);
    assert_eq!(reply.reason(), "no_dialog");
}

#[tokio::test(start_paused = true)]
async fn the_first_click_on_a_tab_with_no_earlier_action_holds_its_dialog() {
    let engine = engine_rig();
    let shared = engine.fake.shared_arc();
    engine
        .fake
        .script(ScriptedCall::json(r#"{"ok":true}"#).with_effect(move || {
            let now = shared.access.now();
            shared.on_script_dialog("bt-1", DialogKind::Alert, "Saved", None, now);
        }));

    let reply = engine.tool("browser_click", json!({"ref": "e2"})).await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.body["ok"], true);
    assert_eq!(reply.body["dialog"]["type"], "alert");
    assert_eq!(reply.body["dialog"]["message"], "Saved");
    assert!(engine.fake.shared_arc().dialogs.info("bt-1").is_some());
}

#[tokio::test(start_paused = true)]
async fn a_dialog_raised_at_second_five_of_a_ten_second_wait_is_held() {
    let engine = engine_rig();
    for _ in 0..60 {
        engine
            .fake
            .script(ScriptedCall::json(r#"{"ok":true,"met":false}"#));
    }
    let shared = engine.fake.shared_arc();
    let raised = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag = raised.clone();
    tokio::spawn(async move {
        tokio::time::sleep(secs(5)).await;
        let now = shared.access.now();
        let handled = shared.on_script_dialog("bt-1", DialogKind::Confirm, "Late?", None, now);
        flag.store(handled, std::sync::atomic::Ordering::SeqCst);
    });

    engine
        .tool("browser_wait", json!({"text": "Done", "ms": 10000}))
        .await;

    assert!(raised.load(std::sync::atomic::Ordering::SeqCst));
    assert!(engine.fake.shared_arc().dialogs.info("bt-1").is_some());
}

#[tokio::test(start_paused = true)]
async fn a_dialog_raised_by_the_page_of_a_new_tab_during_its_load_is_held() {
    let engine = engine_rig();
    engine.fake.set_load(Load::After(secs(2)));
    let shared = engine.fake.shared_arc();
    let raised = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag = raised.clone();
    tokio::spawn(async move {
        tokio::time::sleep(secs(1)).await;
        let tab = shared.mirror("s1").tabs.last().map(|t| t.tab_id.clone());
        let now = shared.access.now();
        let handled = tab.is_some_and(|tab| {
            shared.on_script_dialog(&tab, DialogKind::Alert, "Hello", None, now)
        });
        flag.store(handled, std::sync::atomic::Ordering::SeqCst);
    });

    engine
        .tool(
            "browser_navigate",
            json!({"url": "http://localhost:8765/new", "new_tab": true}),
        )
        .await;

    assert!(raised.load(std::sync::atomic::Ordering::SeqCst));
}
