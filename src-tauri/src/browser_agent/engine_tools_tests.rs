use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use tokio::time::Instant;

use super::dialogs::{DialogAnswer, DialogKind};
use super::engine_host::{EngineRig, engine_rig, opaque_white};
use super::fake_host::{Load, Recorded, ScriptedCall};
use super::host::{BrowserAgentHost, HostError, SnapshotRegion};
use super::stop::apply_tick;
use super::uploads::{ChooserDecision, chooser_decision};

const MIB: u64 = 1024 * 1024;
const OK: &str = r#"{"ok":true}"#;

fn rect_call(width: u32, height: u32, ratio: f64, scroll_height: f64) -> ScriptedCall {
    ScriptedCall::json(
        &json!({
            "ok": true,
            "x": 0.0,
            "y": 0.0,
            "width": width,
            "height": height,
            "devicePixelRatio": ratio,
            "scrollHeight": scroll_height,
        })
        .to_string(),
    )
}

fn upload_rig() -> EngineRig {
    let engine = engine_rig();
    engine
        .host
        .files()
        .file("/work/report.pdf", vec![7; 20 * 1024]);
    engine.host.files().file("/work/notes.txt", vec![1; 64]);
    engine
        .host
        .files()
        .file("/u/tester/.ssh/id_ed25519", vec![1]);
    engine
}

fn raise_on_click(
    engine: &EngineRig,
    kind: DialogKind,
    message: &'static str,
    default: Option<&'static str>,
) {
    let shared = engine.fake.shared_arc();
    engine
        .fake
        .script(ScriptedCall::json(OK).with_effect(move || {
            let now = shared.access.now();
            shared.on_script_dialog("bt-1", kind, message, default, now);
        }));
}

fn held_id(engine: &EngineRig) -> u64 {
    engine
        .host
        .shared()
        .dialogs
        .info("bt-1")
        .map_or(u64::MAX, |info| info.id)
}

#[tokio::test(start_paused = true)]
async fn screenshot_of_a_hidden_tab() {
    let engine = engine_rig();
    engine.fake.script(rect_call(1000, 700, 1.0, 700.0));
    engine.host.script_snapshot(Ok(opaque_white(1000, 700)));

    let reply = engine.tool("browser_screenshot", json!({})).await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.content[1]["type"], "image");
    assert!(engine.fake.log().contains(&Recorded::HoldLease {
        session: "s1".into(),
        tab: "bt-1".into(),
    }));
    tokio::time::advance(Duration::from_secs(61)).await;
    apply_tick(&*engine.host, engine.host.access().now());
    assert!(engine.fake.held_leases().is_empty());
}

#[tokio::test(start_paused = true)]
async fn visible_area_screenshot() {
    let engine = engine_rig();
    engine.fake.script(rect_call(1000, 700, 1.0, 700.0));
    engine.host.script_snapshot(Ok(opaque_white(1000, 700)));

    let reply = engine.tool("browser_screenshot", json!({})).await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.content.len(), 2, "{:?}", reply.content);
    assert_eq!(reply.body["untrusted"], true);
    assert_eq!(reply.body["width"], 1000);
    assert_eq!(reply.body["height"], 700);
    assert_eq!(reply.content[1]["type"], "image");
    assert_eq!(reply.content[1]["mimeType"], "image/png");
    let png = STANDARD
        .decode(reply.content[1]["data"].as_str().unwrap_or_default())
        .expect("base64 image data");
    let decoded = image::load_from_memory(&png).expect("a PNG");
    assert_eq!((decoded.width(), decoded.height()), (1000, 700));
    assert_eq!(engine.host.regions(), vec![SnapshotRegion::Visible]);
}

#[tokio::test(start_paused = true)]
async fn engine_snapshot_fails() {
    let engine = engine_rig();
    engine.fake.script(rect_call(1000, 700, 1.0, 700.0));
    engine
        .host
        .script_snapshot(Err(HostError::Engine("surface lost".into())));

    let reply = engine.tool("browser_screenshot", json!({})).await;

    assert!(reply.is_error);
    assert_eq!(reply.reason(), "snapshot_failed");
    assert!(
        reply.message().contains("surface lost"),
        "{}",
        reply.message()
    );
}

#[tokio::test(start_paused = true)]
async fn chooser_answered_with_paths() {
    let engine = upload_rig();
    let answered: Arc<Mutex<Option<Vec<PathBuf>>>> = Arc::new(Mutex::new(None));
    let shared = engine.fake.shared_arc();
    let slot = answered.clone();
    engine
        .fake
        .script(ScriptedCall::json(OK).with_effect(move || {
            *slot.lock().unwrap() = shared.on_file_chooser("bt-1", shared.access.now());
        }));

    let reply = engine
        .tool(
            "browser_upload",
            json!({"ref": "e7", "paths": ["/work/report.pdf"]}),
        )
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.body["attached"], 1);
    assert_eq!(reply.body["names"], json!(["report.pdf"]));
    assert_eq!(
        answered.lock().unwrap().clone(),
        Some(vec![PathBuf::from("/work/report.pdf")])
    );
    assert_eq!(
        engine.fake.engine_calls().len(),
        1,
        "no fallback was needed"
    );
    assert!(
        !engine
            .host
            .shared()
            .arms
            .is_armed("bt-1", engine.host.access().now())
    );
}

#[tokio::test(start_paused = true)]
async fn several_files_are_attached_together() {
    let engine = upload_rig();
    let shared = engine.fake.shared_arc();
    engine
        .fake
        .script(ScriptedCall::json(OK).with_effect(move || {
            shared.on_file_chooser("bt-1", shared.access.now());
        }));

    let reply = engine
        .tool(
            "browser_upload",
            json!({"ref": "e7", "paths": ["/work/report.pdf", "/work/notes.txt"]}),
        )
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.body["attached"], 2);
    assert_eq!(reply.body["names"], json!(["report.pdf", "notes.txt"]));
}

async fn run_fallback(engine: &EngineRig) -> (super::fake_host::Reply, Duration) {
    engine.fake.script(ScriptedCall::json(OK));
    engine.fake.script(ScriptedCall::json(
        r#"{"ok":true,"attached":1,"names":["report.pdf"]}"#,
    ));
    let started = Instant::now();
    let reply = engine
        .tool(
            "browser_upload",
            json!({"ref": "e7", "paths": ["/work/report.pdf"]}),
        )
        .await;
    (reply, started.elapsed())
}

#[tokio::test(start_paused = true)]
async fn fallback_when_no_chooser_opens() {
    let engine = upload_rig();

    let (reply, waited) = run_fallback(&engine).await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.body["attached"], 1);
    assert!(waited >= Duration::from_millis(1500), "{waited:?}");
    let calls = engine.fake.engine_calls();
    assert_eq!(calls.len(), 2, "{calls:?}");
    let (_, fallback) = &calls[1];
    assert!(fallback.body.contains("attachFiles"), "{}", fallback.body);
    assert_eq!(fallback.args["ref"], "e7");
    let file = &fallback.args["files"][0];
    assert_eq!(file["name"], "report.pdf");
    assert_eq!(file["mime"], "application/pdf");
    let bytes = STANDARD
        .decode(file["b64"].as_str().unwrap_or_default())
        .expect("base64 file bytes");
    assert_eq!(bytes.len(), 20 * 1024);
}

#[tokio::test(start_paused = true)]
async fn late_chooser_stays_native() {
    let engine = upload_rig();

    let (reply, _) = run_fallback(&engine).await;
    tokio::time::sleep(Duration::from_secs(2)).await;

    assert!(!reply.is_error, "{:?}", reply.body);
    let now = engine.host.access().now();
    assert_eq!(
        chooser_decision(&engine.host.shared().arms, "bt-1", true, now),
        ChooserDecision::Native
    );
}

#[tokio::test(start_paused = true)]
async fn fallback_is_bounded() {
    let engine = upload_rig();
    engine.host.files().sized_file("/work/a.bin", 4 * MIB);
    engine.host.files().sized_file("/work/b.bin", 4 * MIB);
    engine.fake.script(ScriptedCall::json(OK));

    let reply = engine
        .tool(
            "browser_upload",
            json!({"ref": "e7", "paths": ["/work/a.bin", "/work/b.bin"]}),
        )
        .await;

    assert!(reply.is_error);
    assert_eq!(reply.reason(), "no_file_chooser");
    assert_eq!(
        engine.fake.engine_calls().len(),
        1,
        "no file reached the page"
    );
}

#[tokio::test(start_paused = true)]
async fn no_chooser_and_no_input() {
    let engine = upload_rig();
    engine.fake.script(ScriptedCall::json(OK));
    engine.fake.script(ScriptedCall::json(
        r#"{"ok":false,"error":"no_file_chooser","message":"e2 is not a file input"}"#,
    ));

    let reply = engine
        .tool(
            "browser_upload",
            json!({"ref": "e2", "paths": ["/work/report.pdf"]}),
        )
        .await;

    assert!(reply.is_error);
    assert_eq!(reply.reason(), "no_file_chooser");
}

#[tokio::test(start_paused = true)]
async fn invalid_and_protected_paths_arm_no_chooser_and_reach_no_page() {
    let engine = upload_rig();
    let cases = [
        ("reports/a.pdf", "invalid_args"),
        ("/work/missing.pdf", "invalid_args"),
        ("/u/tester/.ssh/id_ed25519", "path_not_allowed"),
    ];

    for (path, reason) in cases {
        let reply = engine
            .tool("browser_upload", json!({"ref": "e7", "paths": [path]}))
            .await;

        assert!(reply.is_error, "{path}");
        assert_eq!(reply.reason(), reason, "{path}");
        assert!(
            !engine
                .host
                .shared()
                .arms
                .is_armed("bt-1", engine.host.access().now())
        );
    }
    assert!(engine.fake.engine_calls().is_empty());
}

#[tokio::test(start_paused = true)]
async fn alert_is_held_and_accepted() {
    let engine = engine_rig();
    raise_on_click(&engine, DialogKind::Alert, "Saved", None);

    let click = engine.tool("browser_click", json!({"ref": "e2"})).await;
    let id = held_id(&engine);
    let accept = engine
        .tool("browser_dialog", json!({"action": "accept"}))
        .await;

    assert!(!click.is_error, "{:?}", click.body);
    assert_eq!(click.body["dialog"]["type"], "alert");
    assert_eq!(click.body["dialog"]["message"], "Saved");
    assert!(!accept.is_error, "{:?}", accept.body);
    assert_eq!(
        engine.host.answers(),
        vec![("bt-1".to_string(), id, DialogAnswer::Accept { text: None })]
    );
    assert_eq!(engine.host.shared().dialogs.info("bt-1"), None);
}

#[tokio::test(start_paused = true)]
async fn a_confirm_is_dismissed() {
    let engine = engine_rig();
    raise_on_click(&engine, DialogKind::Confirm, "Delete?", None);
    engine.tool("browser_click", json!({"ref": "e2"})).await;
    let id = held_id(&engine);

    let reply = engine
        .tool("browser_dialog", json!({"action": "dismiss"}))
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(
        engine.host.answers(),
        vec![("bt-1".to_string(), id, DialogAnswer::Dismiss)]
    );
}

#[tokio::test(start_paused = true)]
async fn prompt_receives_text() {
    for (args, expected) in [
        (json!({"action": "accept", "text": "Grace"}), "Grace"),
        (json!({"action": "accept"}), "Ada"),
    ] {
        let engine = engine_rig();
        raise_on_click(&engine, DialogKind::Prompt, "Name?", Some("Ada"));
        engine.tool("browser_click", json!({"ref": "e2"})).await;
        let id = held_id(&engine);

        let reply = engine.tool("browser_dialog", args).await;

        assert!(!reply.is_error, "{:?}", reply.body);
        assert_eq!(
            engine.host.answers(),
            vec![(
                "bt-1".to_string(),
                id,
                DialogAnswer::Accept {
                    text: Some(expected.to_string())
                }
            )]
        );
    }
}

#[tokio::test(start_paused = true)]
async fn navigate_dismisses_a_held_dialog() {
    let engine = engine_rig();
    let now = engine.host.access().now();
    let id = engine
        .host
        .shared()
        .dialogs
        .hold("bt-1", DialogKind::Confirm, "Delete?", None, now);

    let reply = engine
        .tool("browser_navigate", json!({"url": "http://localhost:8765/"}))
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(
        reply.body["dismissed_dialog"],
        json!({"type": "confirm", "message": "Delete?"})
    );
    assert_eq!(
        engine.host.answers(),
        vec![("bt-1".to_string(), id, DialogAnswer::Dismiss)]
    );
    assert!(
        engine
            .fake
            .log()
            .iter()
            .any(|entry| matches!(entry, Recorded::Navigate { .. }))
    );
}

#[tokio::test(start_paused = true)]
async fn navigation_raises_a_beforeunload_dialog() {
    let engine = engine_rig();
    engine.fake.set_load(Load::Never);
    let shared = engine.fake.shared_arc();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let now = shared.access.now();
        shared.on_script_dialog("bt-1", DialogKind::BeforeUnload, "Leave?", None, now);
    });
    let started = Instant::now();

    let reply = engine
        .tool(
            "browser_navigate",
            json!({"url": "http://localhost:8765/b"}),
        )
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.body["ok"], true);
    assert_eq!(reply.body["loaded"], false);
    assert_eq!(reply.body["dialog"]["type"], "beforeunload");
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "{:?}",
        started.elapsed()
    );
}

#[tokio::test(start_paused = true)]
async fn history_across_pushstate_entries() {
    let engine = engine_rig();
    engine.fake.set_load(Load::Fragment);
    engine
        .fake
        .script_history_urls(&["http://localhost:8765/a"]);
    let started = Instant::now();

    let reply = engine
        .tool("browser_history", json!({"action": "back"}))
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.body["url"], "http://localhost:8765/a");
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "{:?}",
        started.elapsed()
    );
}

#[tokio::test(start_paused = true)]
async fn navigate_to_a_fragment() {
    let engine = engine_rig();
    engine.fake.set_load(Load::Fragment);
    let started = Instant::now();

    let reply = engine
        .tool(
            "browser_navigate",
            json!({"url": "http://localhost:8765/a#b"}),
        )
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.body["ok"], true);
    assert_eq!(reply.body["url"], "http://localhost:8765/a#b");
    assert_eq!(reply.body["loaded"], true);
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "{:?}",
        started.elapsed()
    );
}

#[tokio::test(start_paused = true)]
async fn slow_subresource_does_not_block_navigate() {
    let engine = engine_rig();
    engine.fake.set_load(Load::CommitOnly);
    let started = Instant::now();

    let reply = engine
        .tool("browser_navigate", json!({"url": "http://localhost:8765/"}))
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.body["ok"], true);
    assert_eq!(reply.body["loaded"], false);
    let took = started.elapsed();
    assert!(
        took >= Duration::from_secs(20) && took < Duration::from_secs(21),
        "{took:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn native_dialog_explains_a_timeout() {
    let engine = engine_rig();
    let now = engine.host.access().now();
    assert!(
        !engine
            .host
            .shared()
            .on_script_dialog("bt-1", DialogKind::Alert, "Timer", None, now),
        "an idle agent lets the dialog show"
    );
    engine.fake.script(ScriptedCall::hangs());

    let reply = engine.tool("browser_snapshot", json!({})).await;

    assert!(reply.is_error);
    assert_eq!(reply.reason(), "page_unresponsive");
    let said = format!("{} {}", reply.message(), reply.hint());
    assert!(
        said.contains("a native page dialog may be waiting for the user"),
        "{said}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_timeout_with_no_native_dialog_does_not_mention_one() {
    let engine = engine_rig();
    engine.fake.script(ScriptedCall::hangs());

    let reply = engine.tool("browser_snapshot", json!({})).await;

    assert_eq!(reply.reason(), "page_unresponsive");
    let said = format!("{} {}", reply.message(), reply.hint());
    assert!(!said.contains("native page dialog"), "{said}");
    assert_eq!(reply.body["ok"], Value::Bool(false));
}
