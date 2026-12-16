use std::sync::Arc;
use std::time::Duration;

use serde_json::json;

use super::activity::record_call;
use super::fake_host::{HOME_URL, RecordingEmitter, Rig, rig_on};
use super::hooks::BrowserAgentHooks;
use super::host::BrowserAgentHost;
use super::redact::args_summary;
use super::runner::ToolOutput;
use super::staged_host::{StagedHost, rig_with_host};
use crate::browser_webview::hooks::ChildHooks;
use crate::mcp::CallerInfo;

#[tokio::test]
async fn a_malformed_fill_is_logged_by_its_keys_only() {
    let rig = rig_on();

    rig.tool(
        "browser_fill",
        json!({"fields": {"password": "hunter2hunter2"}}),
    )
    .await;

    let rows = rig.env.rows();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(
        !rows[0].args_summary.contains("hunter2"),
        "{}",
        rows[0].args_summary
    );
    assert!(rows[0].args_summary.contains("fields"));
}

#[tokio::test]
async fn a_misspelled_text_key_does_not_leak_its_value() {
    let rig = rig_on();

    rig.tool("browser_type", json!({"ref": "e1", "txt": "s3cretpw"}))
        .await;

    let rows = rig.env.rows();
    assert!(!rows[0].args_summary.contains("s3cretpw"), "{rows:?}");
}

#[tokio::test]
async fn a_refused_call_with_bad_arguments_is_logged_by_its_keys_only() {
    let rig = super::fake_host::rig();

    rig.tool("browser_fill", json!({"fields": "hunter2hunter2"}))
        .await;

    let rows = rig.env.rows();
    assert!(!rows[0].args_summary.contains("hunter2"), "{rows:?}");
}

#[test]
fn a_valid_fill_still_hides_its_values_and_keeps_its_refs() {
    let summary = args_summary(
        "browser_fill",
        &json!({"fields": [{"ref": "e1", "value": "hunter2hunter2"}]}),
    );

    assert!(!summary.contains("hunter2"), "{summary}");
    assert!(summary.contains("e1"), "{summary}");
}

#[test]
fn the_row_of_a_browser_call_keeps_the_peer_of_the_connection() {
    let rig = rig_on();
    let caller = CallerInfo::new(Some("s1".into()), "api-fix", Some(std::process::id()));
    let result = Ok(ToolOutput {
        json: json!({"ok": true}),
        image: None,
    });

    let id = record_call(
        &rig.ctx,
        &caller,
        "browser_tabs",
        &json!({"action": "list"}),
        &result,
        Duration::ZERO,
    )
    .expect("the row is recorded");

    let peer = rig
        .ctx
        .with_db(|db| db.agent_activity_peer(id))
        .expect("the row exists");
    assert!(peer.is_some_and(|peer| !peer.is_empty()));
}

fn hooks_of(rig: &Rig) -> (BrowserAgentHooks, Arc<RecordingEmitter>) {
    let emitter = Arc::new(RecordingEmitter::default());
    (
        BrowserAgentHooks::new(rig.fake.shared_arc(), emitter.clone()),
        emitter,
    )
}

#[test]
fn only_one_popup_per_action_reaches_the_panel() {
    let rig = rig_on();
    let (hooks, emitter) = hooks_of(&rig);
    let _guard = rig.fake.access().begin("s1", Some("bt-1"));

    let results: Vec<bool> = (0..5)
        .map(|n| hooks.on_new_window("bt-1", &format!("https://example.com/{n}")))
        .collect();

    assert!(results.iter().all(|handled| *handled), "{results:?}");
    assert_eq!(emitter.events_named("browser:agent-new-window").len(), 1);
}

#[test]
fn a_new_action_may_receive_a_popup_again() {
    let rig = rig_on();
    let (hooks, emitter) = hooks_of(&rig);
    let first = rig.fake.access().begin("s1", Some("bt-1"));
    hooks.on_new_window("bt-1", "https://example.com/a");
    drop(first);
    rig.fake.shared().clear_popup("s1");
    let _second = rig.fake.access().begin("s1", Some("bt-1"));

    hooks.on_new_window("bt-1", "https://example.com/b");

    assert_eq!(emitter.events_named("browser:agent-new-window").len(), 2);
}

fn eight_agent_tabs(rig: &Rig) {
    for n in 2..=9 {
        let tab = format!("bt-{n}");
        rig.fake.add_tab("s1", &tab, HOME_URL, &tab, false);
        rig.fake.shared().set_target("s1", &tab, true);
    }
}

#[test]
fn a_popup_past_the_tab_cap_is_swallowed_without_a_tab() {
    let rig = rig_on();
    eight_agent_tabs(&rig);
    let (hooks, emitter) = hooks_of(&rig);
    let _guard = rig.fake.access().begin("s1", Some("bt-1"));

    let handled = hooks.on_new_window("bt-1", "https://example.com/a");

    assert!(handled);
    assert!(emitter.events_named("browser:agent-new-window").is_empty());
}

#[tokio::test]
async fn opening_a_tab_past_the_cap_is_a_clear_error() {
    let rig = rig_on();
    eight_agent_tabs(&rig);

    let reply = rig
        .tool(
            "browser_tabs",
            json!({"action": "open", "url": "http://localhost:8765/x"}),
        )
        .await;

    assert!(reply.is_error);
    assert_eq!(reply.reason(), "browser_unavailable");
    assert!(reply.message().contains('8'), "{}", reply.message());
    assert!(!reply.hint().is_empty());
    assert!(
        !rig.fake
            .log()
            .iter()
            .any(|entry| matches!(entry, super::fake_host::Recorded::TabOpen { .. }))
    );
}

#[tokio::test(start_paused = true)]
async fn a_stop_during_tab_open_closes_the_tab_the_frontend_still_opened() {
    let rig = rig_on();
    let host = StagedHost::new(rig.fake.clone());
    host.stop_during_tab_open();
    let rig = rig_with_host(rig, host);

    let reply = rig
        .tool(
            "browser_tabs",
            json!({"action": "open", "url": "http://localhost:8765/x"}),
        )
        .await;

    assert!(reply.is_error);
    assert_eq!(reply.reason(), "stopped");
    let closed: Vec<_> = rig
        .fake
        .log()
        .into_iter()
        .filter_map(|entry| match entry {
            super::fake_host::Recorded::TabClose { tab, .. } => Some(tab),
            _ => None,
        })
        .collect();
    assert_eq!(closed.len(), 1, "{closed:?}");
    assert!(!rig.fake.tab_exists(&closed[0]));
    assert!(
        !rig.fake
            .view("s1")
            .tabs
            .iter()
            .any(|t| t.tab_id == closed[0])
    );
}
