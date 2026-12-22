use serde_json::{Value, json};

use super::common::session_row;
use super::resolve::session_id_of;
use crate::ctl::CtlError;
use crate::mcp::{CallerInfo, DaemonContext};

pub fn set(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    confirmed: bool,
) -> Result<Value, CtlError> {
    let session = session_row(ctx, &session_id_of(caller, args)?)?;
    let enabled = args.get("enabled") == Some(&Value::Bool(true));
    let host = &*ctx.ctl.browser;
    if enabled {
        if !crate::browser_agent::commands::access_grant(host, &session.id, confirmed) {
            return Err(CtlError::new(
                "invalid_state",
                "the browser permission was not confirmed by the user",
            ));
        }
    } else {
        crate::browser_agent::commands::access_set(host, &session.id, false);
    }
    Ok(json!({"session_id": session.id, "enabled": enabled}))
}
