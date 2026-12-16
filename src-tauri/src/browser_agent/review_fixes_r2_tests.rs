use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::time::Instant;

use super::fake_host::{HOME_URL, Load, Rig, ScriptedCall, rig, rig_on};
use super::host::{BrowserAgentHost, HostError};
use super::redact::args_summary;
use super::shared::state_payload;
use super::staged_host::{StagedHost, rig_with_host};
use crate::mcp::{JsonRpcRequest, METHOD_NOT_FOUND};

const SLOW: Duration = Duration::from_millis(400);

fn staged_rig(title: &str) -> (Rig, Arc<StagedHost>) {
    let rig = rig_on();
    let host = StagedHost::new(rig.fake.clone());
    host.stage_loads(SLOW, title);
    (rig_with_host(rig, host.clone()), host)
}

#[tokio::test(start_paused = true)]
async fn navigate_is_not_loaded_while_the_new_page_has_only_started() {
    let (rig, _host) = staged_rig("Fixture");

    let started = Instant::now();
    let reply = rig
        .tool(
            "browser_navigate",
            json!({"url": "http://localhost:8765/b"}),
        )
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.body["loaded"], true);
    assert_eq!(reply.body["url"], "http://localhost:8765/b");
    assert_eq!(reply.body["title"], "Fixture");
    assert!(started.elapsed() >= SLOW, "{:?}", started.elapsed());
}

#[tokio::test(start_paused = true)]
async fn history_is_not_loaded_while_the_previous_page_has_only_started() {
    let (rig, host) = staged_rig("Back page");
    host.script_history_urls(&["http://localhost:8765/a"]);

    let started = Instant::now();
    let reply = rig.tool("browser_history", json!({"action": "back"})).await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.body["loaded"], true);
    assert_eq!(reply.body["url"], "http://localhost:8765/a");
    assert_eq!(reply.body["title"], "Back page");
    assert!(started.elapsed() >= SLOW, "{:?}", started.elapsed());
}

#[tokio::test(start_paused = true)]
async fn a_new_tab_is_not_loaded_until_its_own_page_finished() {
    let (rig, _host) = staged_rig("Opened");

    let started = Instant::now();
    let reply = rig
        .tool(
            "browser_tabs",
            json!({"action": "open", "url": "http://localhost:8765/new"}),
        )
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.body["loaded"], true);
    assert_eq!(reply.body["url"], "http://localhost:8765/new");
    assert_eq!(reply.body["title"], "Opened");
    assert!(started.elapsed() >= SLOW, "{:?}", started.elapsed());
}

#[tokio::test(start_paused = true)]
async fn a_fragment_navigation_still_returns_without_a_commit() {
    let rig = rig_on();
    rig.fake.set_load(Load::Fragment);

    let reply = rig
        .tool(
            "browser_navigate",
            json!({"url": "http://localhost:8765/#section"}),
        )
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.body["loaded"], true);
    assert_eq!(reply.body["url"], "http://localhost:8765/#section");
}

#[tokio::test(start_paused = true)]
async fn the_crash_flag_going_down_during_an_action_is_not_a_crash() {
    let rig = rig_on();
    let host = StagedHost::new(rig.fake.clone());
    host.set_crash("bt-1", 1);
    let rig = rig_with_host(rig, host.clone());
    let cleared = host.clone();
    rig.fake.script(
        ScriptedCall::fail(HostError::DocumentGone).with_effect(move || {
            cleared.set_crash("bt-1", 0);
        }),
    );

    let reply = rig.tool("browser_click", json!({"ref": "e1"})).await;

    assert!(reply.is_error);
    assert_eq!(reply.reason(), "page_unresponsive");
    assert!(reply.message().contains("navigated"), "{}", reply.message());
}

#[tokio::test(start_paused = true)]
async fn the_crash_flag_going_up_during_an_action_is_reported() {
    let rig = rig_on();
    let host = StagedHost::new(rig.fake.clone());
    let rig = rig_with_host(rig, host.clone());
    let raised = host.clone();
    rig.fake.script(
        ScriptedCall::fail(HostError::DocumentGone).with_effect(move || {
            raised.set_crash("bt-1", 1);
        }),
    );

    let reply = rig.tool("browser_click", json!({"ref": "e1"})).await;

    assert_eq!(reply.reason(), "page_unresponsive");
    assert!(reply.message().contains("crashed"), "{}", reply.message());
}

#[tokio::test(start_paused = true)]
async fn a_stop_between_ensure_live_and_the_lease_leaves_no_lease_behind() {
    let rig = rig_on();
    let host = StagedHost::new(rig.fake.clone());
    host.stop_during_ensure_live();
    let rig = rig_with_host(rig, host);

    let reply = rig.tool("browser_snapshot", json!({})).await;

    assert!(reply.is_error);
    assert!(
        rig.fake.held_leases().is_empty(),
        "{:?}",
        rig.fake.held_leases()
    );
    assert!(!rig.fake.is_on("s1"));
}

#[test]
fn a_scheme_less_url_loses_its_userinfo_in_the_log() {
    for raw in ["//u:secret@host/path?q=1", "//u:secret@host"] {
        let summary = args_summary("browser_tabs", &json!({"action": "list", "url": raw}));

        assert!(!summary.contains("secret"), "{raw} -> {summary}");
        assert!(summary.contains("host"), "{raw} -> {summary}");
    }
}

fn request(name: &str) -> JsonRpcRequest {
    JsonRpcRequest {
        id: Some(json!(1)),
        method: "tools/call".into(),
        params: json!({"name": name, "arguments": {}}),
    }
}

#[tokio::test]
async fn an_unknown_browser_tool_answers_like_any_unknown_tool_in_every_state() {
    let off = rig();
    let on = rig_on();

    for rig in [&off, &on] {
        let response =
            crate::mcp::dispatch(&rig.ctx, Some("s1"), true, &request("browser_eval")).await;

        let error = response.error.expect("an unknown tool is a JSON-RPC error");
        assert_eq!(error.code, METHOD_NOT_FOUND);
        assert!(error.message.contains("browser_eval"), "{}", error.message);
    }
}

#[tokio::test]
async fn the_dispatch_path_labels_the_caller_like_the_connection_path() {
    let rig = rig_on();

    rig.tool("browser_tabs", json!({"action": "list"})).await;

    let rows = rig.env.rows();
    assert_eq!(rows.len(), 1, "{rows:?}");
    let caller = crate::mcp::browser_caller(&rig.ctx, Some("s1"), None, None);
    assert_eq!(rows[0].caller_label, caller.label);
    assert_eq!(rows[0].caller_session_id, caller.session);
}

fn two_tab_rig() -> Rig {
    let rig = rig_on();
    rig.fake.add_tab("s1", "bt-2", HOME_URL, "Second", false);
    rig
}

fn tab_ids(payload: &Value) -> Option<&str> {
    payload["tab_id"].as_str()
}

#[tokio::test(start_paused = true)]
async fn closing_a_tab_does_not_leave_it_acting_or_leased() {
    let rig = two_tab_rig();
    rig.tool(
        "browser_tabs",
        json!({"action": "switch", "tab_id": "bt-2"}),
    )
    .await;
    rig.tool("browser_snapshot", json!({})).await;
    assert!(
        rig.fake
            .held_leases()
            .contains(&("s1".to_string(), "bt-2".to_string()))
    );

    let reply = rig
        .tool("browser_tabs", json!({"action": "close", "tab_id": "bt-2"}))
        .await;

    assert_eq!(reply.body["ok"], true, "{:?}", reply.body);
    let shared = rig.fake.shared_arc();
    let payload = state_payload(&shared, "s1", shared.access.now());
    assert_ne!(tab_ids(&payload), Some("bt-2"), "{payload}");
    assert!(
        rig.fake.held_leases().iter().all(|(_, tab)| tab != "bt-2"),
        "{:?}",
        rig.fake.held_leases()
    );
}

mod pins {
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use serde_json::json;

    use super::super::commands::stop;
    use super::super::fake_host::{HOME_URL, Rig, rig_on};
    use super::super::hooks::BrowserAgentHooks;
    use super::super::host::BrowserAgentHost;
    use crate::browser_webview::bounds::Rect;
    use crate::browser_webview::hooks::ChildHooks;
    use crate::browser_webview::registry::{BrowserWebviewRegistry, Desired, NewEntry};

    fn entry(tab: &str) -> NewEntry {
        NewEntry {
            tab_id: tab.to_string(),
            label: format!("browser-{tab}"),
            session_id: "s1".to_string(),
            workspace_id: "ws-1".to_string(),
            url: HOME_URL.to_string(),
            seq: 1,
            desired: Desired {
                rect: Rect::default(),
                visible: false,
            },
        }
    }

    fn twelve_live_tabs() -> Arc<BrowserWebviewRegistry> {
        let registry = Arc::new(BrowserWebviewRegistry::new());
        let base = Instant::now();
        for index in 1..=12u64 {
            let tab = format!("bt-{index}");
            registry.insert_pending(entry(&tab));
            assert!(registry.mark_live(&tab));
            registry.mark_shown(&tab, base + Duration::from_secs(index));
        }
        registry
    }

    fn rig_with_registry() -> (Rig, Arc<BrowserWebviewRegistry>) {
        let rig = rig_on();
        for tab in ["bt-2", "bt-3"] {
            rig.fake.add_tab("s1", tab, HOME_URL, tab, false);
        }
        let registry = twelve_live_tabs();
        rig.fake.shared().attach_pins(registry.clone());
        (rig, registry)
    }

    #[test]
    fn the_cap_never_evicts_the_agent_target() {
        let (rig, registry) = rig_with_registry();
        assert_eq!(registry.evict_candidate().as_deref(), Some("bt-1"));

        rig.fake.shared().set_target("s1", "bt-1", false);

        assert_eq!(registry.evict_candidate().as_deref(), Some("bt-2"));
        rig.fake.shared().set_target("s1", "bt-3", false);
        assert_eq!(registry.evict_candidate().as_deref(), Some("bt-1"));
    }

    #[tokio::test]
    async fn switching_the_target_pins_it_in_the_registry() {
        let (rig, registry) = rig_with_registry();

        rig.tool(
            "browser_tabs",
            json!({"action": "switch", "tab_id": "bt-1"}),
        )
        .await;

        assert_eq!(registry.agent_pinned_tabs(), vec!["bt-1".to_string()]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_tab_that_entered_the_registry_late_is_pinned_before_the_action() {
        let rig = rig_on();
        rig.fake.add_tab("s1", "bt-2", HOME_URL, "bt-2", false);
        let registry = Arc::new(BrowserWebviewRegistry::new());
        rig.fake.shared().attach_pins(registry.clone());
        rig.fake.shared().set_target("s1", "bt-2", true);
        registry.insert_pending(entry("bt-2"));
        assert!(registry.mark_live("bt-2"));
        assert!(registry.agent_pinned_tabs().is_empty());

        rig.tool("browser_snapshot", json!({})).await;

        assert_eq!(registry.agent_pinned_tabs(), vec!["bt-2".to_string()]);
    }

    #[test]
    fn stop_clears_the_pin_in_the_registry() {
        let (rig, registry) = rig_with_registry();
        rig.fake.shared().set_target("s1", "bt-1", false);
        assert_eq!(registry.agent_pinned_tabs().len(), 1);

        stop(&*rig.fake, "s1");

        assert!(registry.agent_pinned_tabs().is_empty());
        assert_eq!(registry.evict_candidate().as_deref(), Some("bt-1"));
    }

    #[test]
    fn a_frontend_reload_clears_the_pins_in_the_registry() {
        let (rig, registry) = rig_with_registry();
        rig.fake.shared().set_target("s1", "bt-2", false);
        let hooks = BrowserAgentHooks::new(
            rig.fake.shared_arc(),
            Arc::new(super::super::fake_host::RecordingEmitter::default()),
        );

        hooks.on_close_all();

        assert!(registry.agent_pinned_tabs().is_empty());
    }
}
