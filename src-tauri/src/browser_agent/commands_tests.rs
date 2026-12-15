use std::sync::Arc;
use std::time::Duration;

use serde_json::json;

use super::commands::{access_get, access_set, session_closed, stop, tab_opened, view_set};
use super::fake_host::{Load, RecordingEmitter, rig, rig_on};
use super::hooks::BrowserAgentHooks;
use super::host::BrowserAgentHost;
use super::shared::BrowserAgentShared;
use super::tabs::{Mirror, MirrorTab, Render};
use crate::browser_webview::hooks::ChildHooks;

fn mirror_of(active: &str, tab_ids: &[&str]) -> Mirror {
    Mirror {
        active_tab_id: Some(active.into()),
        tabs: tab_ids
            .iter()
            .map(|id| MirrorTab {
                tab_id: id.to_string(),
                url: format!("http://localhost:8765/{id}"),
                title: String::new(),
                render: Render::Webview,
            })
            .collect(),
    }
}

#[test]
fn the_toolbar_toggle_turns_it_on_without_a_dialog() {
    let rig = rig();

    access_set(&*rig.fake, "s1", true);

    assert!(rig.fake.is_on("s1"));
    let states = rig.fake.emitted_states();
    assert_eq!(states.len(), 1, "{states:?}");
    assert_eq!(states[0]["enabled"], true);
    assert_eq!(states[0]["session_id"], "s1");
    assert!(rig.env.host.confirm_prompts().is_empty());
}

#[test]
fn turning_the_toggle_off_goes_through_the_host_revoke() {
    let rig = rig();
    access_set(&*rig.fake, "s1", true);

    access_set(&*rig.fake, "s1", false);

    assert!(!rig.fake.is_on("s1"));
    assert_eq!(rig.fake.revoked(), vec!["s1".to_string()]);
    let last = rig.fake.emitted_states().pop().unwrap();
    assert_eq!(last["enabled"], false);
}

#[test]
fn access_get_reports_the_backend_state() {
    let rig = rig();
    rig.fake.set_on("s1", true);

    assert_eq!(
        access_get(&*rig.fake, "s1"),
        json!({"enabled": true, "state": "idle"})
    );
    assert_eq!(
        access_get(&*rig.fake, "s2"),
        json!({"enabled": false, "state": "idle"})
    );
}

#[tokio::test(start_paused = true)]
async fn stop_returns_stopped_to_the_running_call() {
    let rig = rig_on();
    rig.fake.set_load(Load::Never);

    let running = rig.tool(
        "browser_navigate",
        json!({"url": "https://example.com/slow"}),
    );
    let stopping = async {
        tokio::time::sleep(Duration::from_millis(500)).await;
        stop(&*rig.fake, "s1");
    };
    let (reply, ()) = tokio::join!(running, stopping);

    assert_eq!(reply.reason(), "stopped", "{:?}", reply.body);
    assert!(!rig.fake.is_on("s1"));
}

#[test]
fn view_set_replaces_the_mirror_of_that_session_only() {
    let rig = rig();
    view_set(&*rig.fake, "s1", mirror_of("bt-1", &["bt-1"]));
    view_set(&*rig.fake, "s2", mirror_of("bt-7", &["bt-7"]));

    view_set(&*rig.fake, "s1", mirror_of("bt-3", &["bt-3", "bt-4"]));

    assert_eq!(rig.fake.view("s1"), mirror_of("bt-3", &["bt-3", "bt-4"]));
    assert_eq!(rig.fake.view("s2"), mirror_of("bt-7", &["bt-7"]));
}

#[test]
fn the_frontend_report_of_an_agent_popup_makes_it_the_target() {
    let rig = rig_on();

    tab_opened(
        &*rig.fake,
        "s1",
        "bt-1",
        "bt-5",
        "https://example.com/popup",
    );

    let tabs = rig.fake.shared().agent_tabs("s1");
    assert_eq!(tabs.target.as_deref(), Some("bt-5"));
    assert!(tabs.opened.contains("bt-5"));
}

#[test]
fn closing_the_session_for_good_revokes_and_forgets_it() {
    let rig = rig_on();

    session_closed(&*rig.fake, "s1");

    assert_eq!(rig.fake.revoked(), vec!["s1".to_string()]);
    assert!(!rig.fake.is_on("s1"));
    assert!(rig.fake.access().admit("s1").is_none());
    assert_eq!(rig.fake.view("s1"), Mirror::default());
}

#[test]
fn a_frontend_reload_clears_every_mirror_agent_tab_and_pin() {
    let shared = Arc::new(BrowserAgentShared::new());
    shared.set_mirror("s1", mirror_of("bt-1", &["bt-1", "bt-9"]));
    shared.set_mirror("s2", mirror_of("bt-2", &["bt-2"]));
    shared.set_target("s1", "bt-9", true);
    shared.pin("bt-9");
    let hooks = BrowserAgentHooks::new(shared.clone(), Arc::new(RecordingEmitter::default()));

    hooks.on_close_all();

    assert_eq!(shared.mirror("s1"), Mirror::default());
    assert_eq!(shared.mirror("s2"), Mirror::default());
    assert_eq!(shared.agent_tabs("s1").target, None);
    assert!(shared.agent_tabs("s1").opened.is_empty());
    assert!(shared.pinned().is_empty());
}
