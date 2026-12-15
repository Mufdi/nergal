use std::time::Duration;

use serde_json::Value;

use super::error::ToolError;
use super::runner::ToolOutput;
use crate::mcp::{CallerInfo, DaemonContext};

/// `ok`, `error`, `refused` (permission off) or `cancelled` (stopped), as the ctl log spells them.
pub fn outcome_for(_reason: &str) -> &'static str {
    ""
}

pub fn record_call(
    _ctx: &DaemonContext,
    _caller: &CallerInfo,
    _tool: &str,
    _args: &Value,
    _result: &Result<ToolOutput, ToolError>,
    _duration: Duration,
) -> Option<i64> {
    None
}
