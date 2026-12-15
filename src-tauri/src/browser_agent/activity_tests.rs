use std::time::Duration;

use serde_json::json;

use super::activity::outcome_for;
use super::fake_host::{Load, ScriptedCall, rig, rig_on, rig_with, snapshot_raw};
use super::host::BrowserAgentHost;
use crate::config::AgentControlConfig;
use crate::db::ActivityEntry;

fn only_row(rig: &super::fake_host::Rig) -> ActivityEntry {
    let rows = rig.env.rows();
    assert_eq!(rows.len(), 1, "{rows:?}");
    rows.into_iter().next().unwrap()
}

#[tokio::test]
async fn a_refused_call_is_logged() {
    let rig = rig();

    rig.tool("browser_click", json!({"ref": "e1"})).await;

    let row = only_row(&rig);
    assert_eq!(row.command, "browser_click");
    assert_eq!(row.outcome, "refused");
    assert_eq!(row.error_reason.as_deref(), Some("browser_access_disabled"));
    assert_eq!(row.transport, "mcp");
    assert_eq!(row.caller_kind, "session");
    assert_eq!(row.caller_session_id.as_deref(), Some("s1"));
}

#[tokio::test]
async fn no_approval_is_recorded_for_a_snapshot_and_a_submit_click() {
    let rig = rig_on();
    rig.fake.script(ScriptedCall::json(&snapshot_raw()));

    rig.tool("browser_snapshot", json!({})).await;
    rig.tool("browser_click", json!({"ref": "e2"})).await;

    let rows = rig.env.rows();
    assert_eq!(rows.len(), 2, "{rows:?}");
    for row in &rows {
        assert_eq!(row.outcome, "ok", "{row:?}");
        assert_eq!(row.confirmation, "not_needed");
        assert!(!row.destructive);
        assert_eq!(row.error_reason, None);
    }
    let mut commands: Vec<&str> = rows.iter().map(|r| r.command.as_str()).collect();
    commands.sort_unstable();
    assert_eq!(commands, vec!["browser_click", "browser_snapshot"]);
}

#[tokio::test]
async fn the_row_holds_the_redacted_arguments() {
    let rig = rig_on();

    rig.tool("browser_type", json!({"ref": "e3", "text": "hunter2"}))
        .await;

    let row = only_row(&rig);
    assert!(
        row.args_summary.contains("<7 chars>"),
        "{}",
        row.args_summary
    );
    assert!(
        !row.args_summary.contains("hunter2"),
        "{}",
        row.args_summary
    );
}

#[tokio::test]
async fn a_failed_call_is_an_error_row_with_its_reason() {
    let rig = rig_on();

    rig.tool(
        "browser_tabs",
        json!({"action": "switch", "tab_id": "bt-99"}),
    )
    .await;

    let row = only_row(&rig);
    assert_eq!(row.outcome, "error");
    assert_eq!(row.error_reason.as_deref(), Some("tab_not_found"));
}

#[tokio::test(start_paused = true)]
async fn a_stopped_call_is_logged_as_cancelled() {
    let rig = rig_on();
    rig.fake.set_load(Load::Never);

    let running = rig.tool(
        "browser_navigate",
        json!({"url": "https://example.com/slow"}),
    );
    let stopping = async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        rig.fake.revoke("s1");
    };
    tokio::join!(running, stopping);

    let row = only_row(&rig);
    assert_eq!(row.outcome, "cancelled");
    assert_eq!(row.error_reason.as_deref(), Some("stopped"));
}

#[tokio::test]
async fn the_activity_event_carries_the_browser_source_so_no_toast_shows() {
    let rig = rig_on();

    rig.tool("browser_snapshot", json!({})).await;
    rig.tool("browser_click", json!({"ref": "e1"})).await;

    let events = rig.env.host.emitted("ctl:activity");
    assert_eq!(events.len(), 2, "{events:?}");
    for event in events {
        assert_eq!(event["source"], "browser", "{event}");
    }
}

#[tokio::test]
async fn the_log_works_while_agent_control_is_off() {
    let rig = rig_with(AgentControlConfig::default());
    rig.fake.set_on("s1", true);
    rig.fake
        .add_tab("s1", "bt-1", "http://localhost:8765/", "Home", true);

    let reply = rig.tool("browser_snapshot", json!({})).await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(only_row(&rig).command, "browser_snapshot");
}

#[test]
fn outcomes_map_from_the_error_reason() {
    assert_eq!(outcome_for("browser_access_disabled"), "refused");
    assert_eq!(outcome_for("stopped"), "cancelled");
    for reason in [
        "busy",
        "page_unresponsive",
        "invalid_args",
        "stale_ref",
        "script_error",
    ] {
        assert_eq!(outcome_for(reason), "error", "{reason}");
    }
}

#[tokio::test]
async fn browser_rows_never_evict_ctl_rows() {
    let rig = rig();
    let entry = |command: &str, confirmation: &str, destructive: bool| ActivityEntry {
        id: 0,
        ts_ms: 1_700_000_000_000,
        transport: "mcp".into(),
        caller_kind: "session".into(),
        caller_session_id: Some("s1".into()),
        caller_label: "api-fix".into(),
        command: command.into(),
        args_summary: "{}".into(),
        destructive,
        confirmation: confirmation.into(),
        outcome: "ok".into(),
        error_reason: None,
        duration_ms: 1,
    };
    rig.env
        .ctx
        .with_db(|db| {
            for _ in 0..10 {
                db.insert_agent_activity(&entry("theme.set", "confirmed", true))?;
            }
            for _ in 0..5100 {
                db.insert_agent_activity(&entry("browser_click", "not_needed", false))?;
            }
            Ok(())
        })
        .unwrap();

    let total = rig
        .env
        .ctx
        .with_db(|db| db.list_agent_activity(6000, None))
        .unwrap();

    assert!(total.len() <= 5000, "{}", total.len());
    assert_eq!(
        total
            .iter()
            .filter(|row| row.command == "theme.set")
            .count(),
        10
    );
}
