use std::time::Duration;

use serde_json::Value;

use super::error::ToolError;
use super::redact::args_summary;
use super::runner::ToolOutput;
use crate::ctl::auto_approve::now_ms;
use crate::db::ActivityEntry;
use crate::mcp::{CallerInfo, CallerKind, DaemonContext};

/// `ok`, `error`, `refused` (permission off) or `cancelled` (stopped), as the ctl log spells them.
pub fn outcome_for(reason: &str) -> &'static str {
    match reason {
        "browser_access_disabled" => "refused",
        "stopped" => "cancelled",
        _ => "error",
    }
}

pub fn record_call(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    tool: &str,
    args: &Value,
    result: &Result<ToolOutput, ToolError>,
    duration: Duration,
) -> Option<i64> {
    let (outcome, error_reason) = match result {
        Ok(_) => ("ok", None),
        Err(error) => (outcome_for(error.reason), Some(error.reason.to_string())),
    };
    let entry = ActivityEntry {
        id: 0,
        ts_ms: now_ms(),
        transport: "mcp".into(),
        caller_kind: match caller.kind() {
            CallerKind::Session => "session",
            CallerKind::External => "external",
        }
        .into(),
        caller_session_id: caller.session.clone(),
        caller_label: crate::ctl::redact::bounded_label(&caller.label),
        command: crate::ctl::redact::visible(&crate::ctl::redact::bounded_command(tool)),
        args_summary: args_summary(tool, args),
        destructive: false,
        confirmation: "not_needed".into(),
        outcome: outcome.into(),
        error_reason,
        duration_ms: i64::try_from(duration.as_millis()).unwrap_or(i64::MAX),
    };
    let id = crate::ctl::activity::record(&ctx.db, &*ctx.ctl.host, entry)?;
    if let Some(pid) = caller.peer_pid {
        let peer = crate::ctl::caller::peer_description(pid, &*ctx.ctl.proc_info);
        if let Err(e) = ctx.with_db(|db| db.set_agent_activity_peer(id, &peer)) {
            tracing::warn!("agent activity peer not recorded: {e:#}");
        }
    }
    Some(id)
}
