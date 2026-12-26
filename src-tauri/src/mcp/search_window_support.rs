use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use super::{DaemonContext, JsonRpcRequest, JsonRpcResponse, dispatch};
use crate::config::{Config, SummaryConfig};
use crate::ctl::fake_host::{TestEnv, session_row};

pub(crate) const MINUTE: u64 = 60;
pub(crate) const HOUR: u64 = 3600;
pub(crate) const DAY: u64 = 86_400;

pub(crate) fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// A context whose configuration file is temporary, so no test reads or writes the one of the
/// installed app.
pub(crate) fn env_with_window(window_days: u64) -> TestEnv {
    let env = TestEnv::with_config(Config {
        summary: SummaryConfig {
            history_window_days: window_days,
            ..SummaryConfig::default()
        },
        ..Config::default()
    });
    env.ctx
        .with_db(|db| db.create_workspace("ws1", "ws", "/tmp/repo"))
        .unwrap();
    env
}

pub(crate) struct Past<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub summary: Option<&'a str>,
    /// Age of the transcript marker, the end of the last turn.
    pub stopped_ago: u64,
    pub updated_ago: u64,
    pub created_at: u64,
}

pub(crate) fn past<'a>(id: &'a str, summary: Option<&'a str>, stopped_ago: u64) -> Past<'a> {
    Past {
        id,
        name: id,
        summary,
        stopped_ago,
        updated_ago: stopped_ago,
        created_at: 0,
    }
}

pub(crate) fn add(ctx: &DaemonContext, past: Past<'_>) {
    let now = now_secs();
    let mut session = session_row(past.id, "ws1", past.name);
    session.created_at = past.created_at;
    session.updated_at = now - past.updated_ago;
    ctx.with_db(|db| {
        db.create_session(&session)?;
        if let Some(summary) = past.summary {
            db.set_session_summary(past.id, summary, None, None, now)?;
        }
        db.set_session_transcript(
            past.id,
            &format!("/nonexistent/{}.jsonl", past.id),
            now - past.stopped_ago,
        )
    })
    .unwrap();
}

pub(crate) fn ids(response: &Value) -> Vec<String> {
    response["results"]
        .as_array()
        .expect("a results list")
        .iter()
        .map(|r| r["session_id"].as_str().unwrap().to_string())
        .collect()
}

pub(crate) async fn call_tool(
    ctx: &DaemonContext,
    tool: &str,
    arguments: Value,
) -> JsonRpcResponse {
    dispatch(
        ctx,
        None,
        true,
        &JsonRpcRequest {
            id: Some(json!(1)),
            method: "tools/call".into(),
            params: json!({ "name": tool, "arguments": arguments }),
        },
    )
    .await
}

pub(crate) fn tool_value(response: &JsonRpcResponse) -> Value {
    let result = response.result.as_ref().unwrap_or_else(|| {
        panic!(
            "tool failed: {:?}",
            response.error.as_ref().map(|e| &e.message)
        )
    });
    serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap()
}

pub(crate) const BAD_DAYS_BACK: &str = "`days_back` must be an integer from 1 to 365";

pub(crate) fn bad_days_back_values() -> [Value; 5] {
    [json!(0), json!(-1), json!(366), json!(1.5), json!("30")]
}
