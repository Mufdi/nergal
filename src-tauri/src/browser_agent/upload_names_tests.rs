use std::sync::Arc;

use serde_json::json;

use super::fake_host::ScriptedCall;
use super::host::BrowserAgentHost;
use super::patch_host::{PatchHost, patch_rig};
use super::uploads::PassThrough;

const OK: &str = r#"{"ok":true}"#;

fn two_files_rig() -> super::patch_host::PatchRig {
    patch_rig(|engine| {
        engine.files().file("/work/first.txt", b"one".to_vec());
        engine.files().file("/work/second.txt", b"two".to_vec());
        let probe = engine.file_probe();
        PatchHost::with_files(engine, probe, Arc::new(PassThrough))
    })
}

fn names_of(body: &serde_json::Value) -> Vec<String> {
    body["names"]
        .as_array()
        .map(|names| {
            names
                .iter()
                .filter_map(|n| n.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

#[tokio::test(start_paused = true)]
async fn an_input_without_multiple_names_only_the_attached_file_through_the_chooser() {
    let patched = two_files_rig();
    let shared = patched.fake.shared_arc();
    patched
        .fake
        .script(ScriptedCall::json(OK).with_effect(move || {
            shared.on_file_chooser_selecting("bt-1", shared.access.now(), false);
        }));

    let reply = patched
        .tool(
            "browser_upload",
            json!({"ref": "e7", "paths": ["/work/first.txt", "/work/second.txt"]}),
        )
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.body["attached"], 1, "{:?}", reply.body);
    assert_eq!(names_of(&reply.body), vec!["first.txt".to_string()]);
}

#[tokio::test(start_paused = true)]
async fn an_input_without_multiple_names_only_the_attached_file_through_the_fallback() {
    let patched = two_files_rig();
    patched.fake.script(ScriptedCall::json(OK));
    patched.fake.script(ScriptedCall::json(
        r#"{"ok":true,"attached":1,"names":["first.txt"]}"#,
    ));

    let reply = patched
        .tool(
            "browser_upload",
            json!({"ref": "e7", "paths": ["/work/first.txt", "/work/second.txt"]}),
        )
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.body["attached"], 1, "{:?}", reply.body);
    assert_eq!(names_of(&reply.body), vec!["first.txt".to_string()]);
}
