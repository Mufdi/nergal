use std::time::Duration;

use serde_json::json;

use super::fake_host::{Load, ScriptedCall, rig_on};

fn failure(reason: &str) -> String {
    format!(r#"{{"ok":false,"error":"{reason}","message":"runtime says {reason}"}}"#)
}

#[tokio::test(start_paused = true)]
async fn every_reason_the_runtime_returns_keeps_its_own_name() {
    for (reason, expected) in [
        ("stale_ref", "stale_ref"),
        ("not_actionable", "not_actionable"),
        ("invalid_args", "invalid_args"),
        ("no_file_chooser", "no_file_chooser"),
        ("script_error", "script_error"),
    ] {
        let rig = rig_on();
        rig.fake.script(ScriptedCall::json(&failure(reason)));

        let reply = rig.tool("browser_click", json!({"ref": "e1"})).await;

        assert!(reply.is_error, "{reason}");
        assert_eq!(reply.reason(), expected, "{reason}");
        assert!(reply.message().contains(reason), "{}", reply.message());
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_crash_counts_per_tab_and_is_never_reset_by_a_read() {
    let shared = super::shared::BrowserAgentShared::new();

    assert_eq!(shared.crash_seq("bt-1"), 0);
    shared.record_crash("bt-1");
    shared.record_crash("bt-1");
    shared.record_crash("bt-2");

    assert_eq!(shared.crash_seq("bt-1"), 2);
    assert_eq!(shared.crash_seq("bt-2"), 1);
    assert_eq!(shared.crash_seq("bt-1"), 2);
}

#[tokio::test(start_paused = true)]
async fn a_crash_during_a_navigation_is_not_reported_as_loaded() {
    let rig = rig_on();
    rig.fake.set_load(Load::Never);

    let running = rig.tool(
        "browser_navigate",
        json!({"url": "https://example.com/slow"}),
    );
    let crashing = async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        rig.fake.bump_crash("bt-1");
        rig.fake.bump_load("bt-1");
    };
    let (reply, ()) = tokio::join!(running, crashing);

    assert!(reply.is_error, "{:?}", reply.body);
    assert_eq!(reply.reason(), "page_unresponsive");
    assert!(reply.message().contains("crashed"), "{}", reply.message());
}
