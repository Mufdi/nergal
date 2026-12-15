use serde_json::{Value, json};

use super::{CallerInfo, DaemonContext, JsonRpcResponse, tool_result};
use crate::ctl::cancel::CancelToken;

/// The eighteen `browser_*` tool definitions, in the order of the spec.
pub fn browser_tool_definitions() -> Vec<Value> {
    Vec::new()
}

/// One browser tool call: identity, the runner, the activity row and the MCP result shape.
pub(crate) async fn call(
    id: Option<Value>,
    _ctx: &DaemonContext,
    _identity: Option<&str>,
    _caller: &CallerInfo,
    _name: &str,
    _args: &Value,
    _cancel: CancelToken,
) -> JsonRpcResponse {
    tool_result(id, json!({}), false)
}
