use std::sync::Arc;
use std::time::Duration;

use serde_json::json;

use super::calls::{CONSOLE_NAME, evaluate_call, evaluate_script};
use super::engine_error::classify_failure;
use super::fake_host::{RecordingEmitter, ScriptedCall, rig_on};
use super::hooks::BrowserAgentHooks;
use super::host::HostError;
use super::shared::BrowserAgentShared;
use super::staged_host::{StagedHost, rig_with_host};
use crate::browser_webview::hooks::ChildHooks;

const GONE: &str = "Completion handler for function call is no longer reachable";

fn hooks() -> (Arc<BrowserAgentShared>, BrowserAgentHooks) {
    let shared = Arc::new(BrowserAgentShared::new());
    let hooks = BrowserAgentHooks::new(shared.clone(), Arc::new(RecordingEmitter::default()));
    (shared, hooks)
}

#[test]
fn every_view_uses_the_same_recorder_name() {
    let (shared, hooks) = hooks();

    let first = hooks.user_scripts("bt-1", "s1");
    let second = hooks.user_scripts("bt-2", "s1");

    for scripts in [&first, &second] {
        let console = scripts
            .iter()
            .find(|script| script.world.is_none())
            .expect("main-world script");
        assert!(console.source.contains(CONSOLE_NAME), "{}", console.source);
    }
    assert_eq!(shared.console_name("bt-1").as_deref(), Some(CONSOLE_NAME));
    assert_eq!(shared.console_name("bt-2").as_deref(), Some(CONSOLE_NAME));
}

#[test]
fn the_recorder_is_defined_frozen_and_non_configurable() {
    let source = include_str!("console.js");

    for part in [
        "freeze({",
        "writable: false",
        "configurable: false",
        "enumerable: false",
    ] {
        assert!(source.contains(part), "console.js lost `{part}`");
    }
}

#[test]
fn one_runtime_world_constant_serves_the_install_and_the_calls() {
    let hooks_source = include_str!("hooks.rs");

    assert!(!hooks_source.contains("pub const RUNTIME_WORLD"));
    assert!(!hooks_source.contains("const RUNTIME_WORLD: &str"));
    let (_, hooks) = hooks();
    let scripts = hooks.user_scripts("bt-1", "s1");
    assert!(
        scripts
            .iter()
            .any(|script| script.world.as_deref() == Some(super::calls::RUNTIME_WORLD))
    );
}

#[test]
fn the_host_level_evaluate_call_still_carries_the_agent_code_untouched() {
    let call = evaluate_call("return 1 // c");

    assert_eq!(call.body, "return 1 // c");
    assert_eq!(call.args, json!({}));
    assert_eq!(call.world, None);
}

#[test]
fn the_evaluate_script_returns_only_what_the_recorder_captured() {
    let script = evaluate_script("return document.title // note");

    assert!(
        script.contains("return document.title // note\n})()"),
        "{script}"
    );
    assert!(script.ends_with(&format!(
        "return window.{CONSOLE_NAME}.capture(__nergalValue);"
    )));
    assert!(!script.contains("JSON.stringify"));
}

#[test]
fn the_evaluate_script_checks_for_the_recorder_before_the_agent_code_runs() {
    let script = evaluate_script("return 1");

    let guard = script.find("undefined").expect("a recorder check");
    let code = script.find("return 1").expect("the code");
    assert!(guard < code);
}

#[test]
fn only_the_engines_own_message_is_a_vanished_document() {
    assert!(matches!(classify_failure(GONE), HostError::DocumentGone));
    assert!(matches!(
        classify_failure(&format!("{GONE}\n")),
        HostError::DocumentGone
    ));
}

#[test]
fn a_page_that_throws_the_sentence_gets_a_script_error() {
    for message in [
        format!("Error: {GONE}"),
        format!("{GONE} (from the page)"),
        format!("TypeError: {GONE}"),
        "no longer reachable".to_string(),
    ] {
        assert!(
            matches!(classify_failure(&message), HostError::Engine(ref text) if *text == message),
            "{message}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn a_crash_signal_that_arrives_after_the_failed_call_is_still_a_crash() {
    let rig = rig_on();
    let host = StagedHost::new(rig.fake.clone());
    let rig = rig_with_host(rig, host.clone());
    rig.fake
        .script(ScriptedCall::fail(HostError::DocumentGone).after(Duration::from_millis(50)));
    let late = host.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(150)).await;
        late.set_crash("bt-1", 1);
    });

    let reply = rig.tool("browser_click", json!({"ref": "e1"})).await;

    assert_eq!(reply.reason(), "page_unresponsive");
    assert!(reply.message().contains("crashed"), "{}", reply.message());
}

#[tokio::test(start_paused = true)]
async fn a_navigation_with_no_crash_still_reports_navigated_after_the_grace() {
    let rig = rig_on();
    rig.fake.script(ScriptedCall::fail(HostError::DocumentGone));

    let reply = rig.tool("browser_click", json!({"ref": "e1"})).await;

    assert_eq!(reply.reason(), "page_unresponsive");
    assert!(reply.message().contains("navigated"), "{}", reply.message());
}

#[test]
fn the_console_body_reads_through_the_capped_entry() {
    let call = super::calls::console_call(CONSOLE_NAME, &json!({}));

    assert!(call.body.contains(".readCapped("), "{}", call.body);
}

#[test]
fn a_cut_console_read_reports_truncated() {
    let raw = r#"{"ok":true,"entries":[],"next":0,"truncated":true}"#;

    let shaped = super::shape::shape_console(raw).expect("shapes");

    assert_eq!(shaped["truncated"], true);
}
