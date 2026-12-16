use std::time::Duration;

use serde_json::{Value, json};

use super::access::INDICATOR_TAIL;
use super::commands::{access_grant, access_set, session_closed, stop};
use super::fake_host::{Recorded, ScriptedCall, rig, rig_on, rig_with};
use super::hooks::BrowserAgentHooks;
use super::host::BrowserAgentHost;
use super::recording_host::{Hold, RecordingHost};
use super::redact::args_summary;
use super::stop::stop_all_active;
use crate::browser_webview::hooks::ChildHooks;
use crate::config::AgentControlConfig;

fn held_then_revoked(session: &str) -> Vec<Hold> {
    vec![
        Hold::Dialogs(session.into()),
        Hold::Choosers(session.into()),
        Hold::Revoke(session.into()),
    ]
}

#[test]
fn the_stop_button_and_leader_k_release_dialogs_and_choosers_before_revoking() {
    let rig = rig_on();
    let host = RecordingHost::new(rig.fake.clone());

    stop(&*host, "s1");

    assert_eq!(host.holds(), held_then_revoked("s1"));
}

#[test]
fn toggling_the_permission_off_releases_dialogs_and_choosers() {
    let rig = rig_on();
    let host = RecordingHost::new(rig.fake.clone());

    access_set(&*host, "s1", false);

    assert_eq!(host.holds(), held_then_revoked("s1"));
}

#[test]
fn toggling_the_permission_on_releases_nothing() {
    let rig = rig();
    let host = RecordingHost::new(rig.fake.clone());

    access_set(&*host, "s1", true);

    assert!(host.holds().is_empty());
}

#[test]
fn the_os_chord_releases_dialogs_and_choosers_of_every_active_session() {
    let rig = rig_on();
    let host = RecordingHost::new(rig.fake.clone());
    let _guard = host.access().begin("s1", Some("bt-1"));

    let stopped = stop_all_active(&*host, host.access().now());

    assert_eq!(stopped, vec!["s1".to_string()]);
    assert_eq!(host.holds(), held_then_revoked("s1"));
}

#[test]
fn closing_the_session_releases_dialogs_and_choosers() {
    let rig = rig_on();
    let host = RecordingHost::new(rig.fake.clone());

    session_closed(&*host, "s1");

    assert_eq!(host.holds(), held_then_revoked("s1"));
}

#[test]
fn a_number_typed_as_text_is_not_logged() {
    let summary = args_summary("browser_type", &json!({"ref": "e1", "text": 123456}));

    assert!(!summary.contains("123456"), "{summary}");
    assert!(summary.contains("<6 chars>"), "{summary}");
}

#[test]
fn secret_bearing_values_are_hidden_whatever_their_type() {
    let array = args_summary("browser_type", &json!({"text": ["hunter2", 4411]}));
    let object = args_summary("browser_dialog", &json!({"text": {"pin": "4411"}}));
    let fill = args_summary(
        "browser_fill",
        &json!({"fields": [{"ref": "e1", "value": 98765}]}),
    );
    let select = args_summary("browser_select", &json!({"values": "hunter2"}));

    for summary in [&array, &object, &fill, &select] {
        for secret in ["hunter2", "4411", "98765"] {
            assert!(!summary.contains(secret), "{summary}");
        }
    }
}

#[test]
fn a_key_that_fails_validation_is_not_logged_in_clear() {
    let word = args_summary("browser_press_key", &json!({"key": "hunter2"}));
    let number = args_summary("browser_press_key", &json!({"key": 4411}));

    assert!(!word.contains("hunter2"), "{word}");
    assert!(word.contains("<7 chars>"), "{word}");
    assert!(!number.contains("4411"), "{number}");
}

#[test]
fn a_long_hidden_text_keeps_its_true_length() {
    let summary = args_summary("browser_type", &json!({"text": "p".repeat(200)}));

    assert!(summary.contains("<200 chars>"), "{summary}");
}

#[test]
fn the_summary_is_bounded_whatever_the_tool_and_the_key() {
    let huge = "x".repeat(2 * 1024 * 1024);

    for tool in ["browser_click", "browser_wait", "browser_snapshot"] {
        for key in ["url", "code", "key", "paths", "other"] {
            let summary = args_summary(tool, &json!({ key: huge.clone() }));
            assert!(summary.chars().count() <= 400, "{tool} {key}");
        }
    }
    let many = args_summary("browser_click", &json!({"paths": [huge.clone(), huge]}));
    assert!(many.chars().count() <= 400);
}

#[test]
fn bidi_and_control_characters_are_spelled_out_in_the_summary() {
    let summary = args_summary("browser_wait", &json!({"text": "a\u{202E}b\u{7}c"}));

    assert!(!summary.contains('\u{202E}'), "{summary}");
    assert!(!summary.contains('\u{7}'), "{summary}");
}

#[tokio::test]
async fn a_made_up_browser_tool_name_is_logged_bounded_even_with_the_permission_off() {
    let rig = rig();
    let name = format!("browser_{}\u{202E}", "n".repeat(2 * 1024 * 1024));

    rig.tool(&name, json!({"url": "u".repeat(2 * 1024 * 1024)}))
        .await;

    let rows = rig.env.rows();
    assert_eq!(rows.len(), 1, "{}", rows.len());
    assert!(
        rows[0].command.chars().count() <= 64 * 6,
        "{}",
        rows[0].command.len()
    );
    assert!(!rows[0].command.contains('\u{202E}'));
    assert!(rows[0].args_summary.chars().count() <= 400);
}

#[tokio::test]
async fn a_huge_url_argument_on_any_tool_is_cut_in_the_log() {
    let rig = rig_on();

    rig.tool(
        "browser_click",
        json!({"ref": "e1", "url": "u".repeat(5 * 1024 * 1024)}),
    )
    .await;

    let rows = rig.env.rows();
    assert!(
        rows.iter()
            .all(|row| row.args_summary.chars().count() <= 400)
    );
}

fn assert_untrusted_and_capped(reply: &super::fake_host::Reply) {
    assert_eq!(reply.body["untrusted"], true, "{:?}", reply.body);
    let title = reply.body["title"].as_str().unwrap_or_default();
    assert!(title.chars().count() <= 512, "{}", title.chars().count());
    assert!(reply.body.to_string().len() < 64 * 1024);
}

#[tokio::test]
async fn navigate_and_history_results_are_untrusted_with_a_capped_title() {
    let rig = rig_on();
    rig.fake.set_loaded_title(&"t".repeat(100 * 1024));

    let navigate = rig
        .tool(
            "browser_navigate",
            json!({"url": "http://localhost:8765/a"}),
        )
        .await;
    let history = rig
        .tool("browser_history", json!({"action": "reload"}))
        .await;

    assert_untrusted_and_capped(&navigate);
    assert_untrusted_and_capped(&history);
}

#[tokio::test]
async fn the_tab_list_is_untrusted_and_caps_each_title() {
    let rig = rig();
    rig.fake.set_on("s1", true);
    rig.fake.add_tab(
        "s1",
        "bt-1",
        "http://localhost:8765/",
        &"T".repeat(100 * 1024),
        true,
    );

    let reply = rig.tool("browser_tabs", json!({"action": "list"})).await;

    assert_eq!(reply.body["untrusted"], true);
    let title = reply.body["tabs"][0]["title"].as_str().unwrap();
    assert!(title.chars().count() <= 512);
}

#[tokio::test]
async fn a_snapshot_with_a_huge_title_stays_under_64_kib() {
    let rig = rig();
    rig.fake.set_on("s1", true);
    rig.fake.add_tab(
        "s1",
        "bt-1",
        "http://localhost:8765/",
        &"T".repeat(100 * 1024),
        true,
    );
    let nodes: Vec<Value> = (0..300)
        .map(|n| {
            json!({"ref": format!("e{n}"), "role": "link", "name": "a".repeat(80),
                   "value": "v".repeat(200), "href": format!("https://example.com/{}", "h".repeat(120))})
        })
        .collect();
    let raw = json!({"ok": true, "nodes": nodes, "text": "t".repeat(6000)}).to_string();
    rig.fake.script(ScriptedCall::json(&raw));

    let reply = rig.tool("browser_snapshot", json!({})).await;

    assert_untrusted_and_capped(&reply);
}

#[test]
fn a_popup_in_the_indicator_tail_is_not_the_agents() {
    let rig = rig_on();
    let hooks = BrowserAgentHooks::new(
        rig.fake.shared_arc(),
        std::sync::Arc::new(super::fake_host::RecordingEmitter::default()),
    );

    let guard = rig.fake.access().begin("s1", Some("bt-1"));
    let during = hooks.on_new_window("bt-1", "https://example.com/a");
    drop(guard);
    let in_tail = hooks.on_new_window("bt-1", "https://example.com/b");

    assert!(during, "a popup during the action is the agent's");
    assert!(!in_tail, "the 3 s tail is not an action");
    assert!(INDICATOR_TAIL > Duration::ZERO);
}

#[test]
fn the_grant_is_one_atomic_check_and_set() {
    let access = super::access::BrowserAgentAccess::new();

    assert!(!access.grant_if("s1", false));
    assert!(!access.is_on("s1"));
    assert!(access.grant_if("s1", true));
    assert!(access.grant_if("s1", false), "already on stays on");
    access.revoke("s1");
    assert!(
        !access.grant_if("s1", false),
        "a Stop is not undone without a confirmation"
    );
    assert!(!access.is_on("s1"));
}

#[test]
fn access_grant_emits_state_only_when_it_granted() {
    let rig = rig();

    assert!(!access_grant(&*rig.fake, "s1", false));
    assert!(rig.fake.emitted_states().is_empty());
    assert!(access_grant(&*rig.fake, "s1", true));
    assert_eq!(rig.fake.emitted_states().len(), 1);
}

#[tokio::test]
async fn a_request_for_another_session_names_both_in_the_dialog() {
    use crate::ctl::precheck;
    use crate::ctl::registry::Precheck;
    use crate::mcp::CallerInfo;

    let rig = rig_with(AgentControlConfig {
        enabled: true,
        free_mode: false,
    });
    rig.env.seed_workspace("W1");
    rig.env.seed_session("api-fix-id", "W1", "api-fix");
    rig.env.seed_session("web-ui-id", "W1", "web-ui");
    let caller = CallerInfo {
        session: Some("api-fix-id".into()),
        label: "api-fix".into(),
        peer_pid: None,
    };

    let cross = precheck::run(
        &rig.ctx,
        &caller,
        Precheck::BrowserAccess,
        &json!({"enabled": true, "session_id": "web-ui-id"}),
    )
    .await
    .expect("precheck passes");
    let own = precheck::run(
        &rig.ctx,
        &caller,
        Precheck::BrowserAccess,
        &json!({"enabled": true}),
    )
    .await
    .expect("precheck passes");

    let reason = cross.force_destructive.unwrap();
    assert!(reason.contains("another session"), "{reason}");
    let requested_by = cross
        .details
        .iter()
        .find(|line| line.label == "Requested by")
        .expect("Requested by line");
    assert_eq!(requested_by.value, "api-fix (api-fix-id)");
    assert!(own.details.iter().all(|line| line.label != "Requested by"));
    assert!(!own.force_destructive.unwrap().contains("another session"));
}

#[tokio::test]
async fn closing_a_tab_lights_the_indicator_and_registers_the_stop_chord() {
    let rig = rig_on();
    rig.fake
        .add_tab("s1", "bt-2", "http://localhost:8765/two", "Two", false);

    let reply = rig
        .tool("browser_tabs", json!({"action": "close", "tab_id": "bt-2"}))
        .await;

    assert_eq!(reply.body["ok"], true, "{:?}", reply.body);
    assert_eq!(rig.fake.chord_registers(), 1);
    assert!(
        rig.fake
            .emitted_states()
            .iter()
            .any(|state| state["state"] == "active")
    );
}

#[tokio::test]
async fn a_new_tab_that_cannot_go_live_is_closed_and_the_previous_target_returns() {
    let rig = rig_on();
    rig.fake.shared().set_target("s1", "bt-1", false);
    rig.fake.fail_ensure_live("every live webview is protected");

    let reply = rig
        .tool(
            "browser_navigate",
            json!({"url": "http://localhost:8765/new", "new_tab": true}),
        )
        .await;

    assert_eq!(reply.reason(), "browser_unavailable");
    assert!(
        rig.fake
            .log()
            .iter()
            .any(|entry| matches!(entry, Recorded::TabClose { .. })),
        "the orphan tab was left open"
    );
    assert_eq!(rig.fake.view("s1").tabs.len(), 1);
    assert_eq!(
        rig.fake.shared().agent_tabs("s1").target.as_deref(),
        Some("bt-1")
    );
    assert!(rig.fake.shared().agent_tabs("s1").opened.is_empty());
}

#[tokio::test(start_paused = true)]
async fn evaluate_gets_its_own_timeout_plus_two_seconds() {
    let rig = rig_on();
    rig.fake
        .script(ScriptedCall::json("{\"ok\":true}").after(Duration::from_millis(2500)));

    let reply = rig
        .tool(
            "browser_evaluate",
            json!({"code": "return 1", "timeout_ms": 1000}),
        )
        .await;

    assert_eq!(reply.body["ok"], true, "{:?}", reply.body);
}

#[tokio::test(start_paused = true)]
async fn evaluate_still_times_out_after_the_two_extra_seconds() {
    let rig = rig_on();
    rig.fake
        .script(ScriptedCall::json("{\"ok\":true}").after(Duration::from_millis(3500)));

    let reply = rig
        .tool(
            "browser_evaluate",
            json!({"code": "return 1", "timeout_ms": 1000}),
        )
        .await;

    assert_eq!(reply.reason(), "page_unresponsive", "{:?}", reply.body);
}

#[tokio::test(start_paused = true)]
async fn wait_is_not_cut_at_ten_seconds_by_one_slow_find() {
    let rig = rig_on();
    rig.fake
        .script(ScriptedCall::json("{\"ok\":true,\"met\":true}").after(Duration::from_secs(12)));

    let reply = rig
        .tool("browser_wait", json!({"text": "Done", "ms": 30000}))
        .await;

    assert_eq!(reply.body["ok"], true, "{:?}", reply.body);
}
