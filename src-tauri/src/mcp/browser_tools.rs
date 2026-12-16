use std::time::Instant;

use serde_json::Value;

use super::{
    CallerInfo, DaemonContext, INVALID_PARAMS, JsonRpcResponse, UNIDENTIFIED_MESSAGE, err,
    tool_ok_with_image, tool_result,
};
use crate::browser_agent::{activity, runner, tools};
use crate::ctl::cancel::CancelToken;

/// The eighteen `browser_*` tool definitions, in the order of the spec.
pub fn browser_tool_definitions() -> Vec<Value> {
    tools::definitions().to_vec()
}

pub(crate) fn is_browser_call(name: Option<&str>) -> bool {
    name.is_some_and(|name| name.starts_with("browser_"))
}

/// One browser tool call: identity, the runner, the activity row and the MCP result shape.
pub(crate) async fn call(
    id: Option<Value>,
    ctx: &DaemonContext,
    identity: Option<&str>,
    caller: &CallerInfo,
    name: &str,
    args: &Value,
    mut cancel: CancelToken,
) -> JsonRpcResponse {
    let Some(session) = identity else {
        return err(id, INVALID_PARAMS, UNIDENTIFIED_MESSAGE, None);
    };
    let started = Instant::now();
    let result = runner::run_tool(&*ctx.ctl.browser, session, name, args, &mut cancel).await;
    activity::record_call(ctx, caller, name, args, &result, started.elapsed());
    match result {
        Ok(output) => match output.image {
            Some(image) => tool_ok_with_image(id, output.json, &image.mime, &image.data_b64),
            None => tool_result(id, output.json, false),
        },
        Err(error) => tool_result(id, error.to_value(), true),
    }
}
