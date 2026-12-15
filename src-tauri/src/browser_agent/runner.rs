use serde_json::Value;

use super::error::ToolError;
use super::host::BrowserAgentHost;
use crate::ctl::cancel::CancelToken;

#[derive(Debug, Clone, PartialEq)]
pub struct ImagePart {
    pub mime: String,
    pub data_b64: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolOutput {
    pub json: Value,
    pub image: Option<ImagePart>,
}

/// One tool call: permission, per-session lock, validation, target tab, the action and its
/// timeouts. Every await ends early on Stop (the generation watch) and on `cancel`.
pub async fn run_tool(
    _host: &dyn BrowserAgentHost,
    _session: &str,
    _name: &str,
    _args: &Value,
    _cancel: &mut CancelToken,
) -> Result<ToolOutput, ToolError> {
    Err(ToolError::new("", ""))
}
