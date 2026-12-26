//! One gate for every command, so that a new command cannot forget the check.

use serde_json::Value;

use super::CtlError;
use super::commands::common::{failed, unknown_session, unknown_workspace};
use crate::mcp::DaemonContext;

pub(super) fn refuse(ctx: &DaemonContext, args: &Value) -> Result<(), CtlError> {
    if let Some(id) = args.get("session_id").and_then(Value::as_str)
        && ctx.with_db(|db| db.session_archived(id)).map_err(failed)?
    {
        return Err(unknown_session(id));
    }
    if let Some(id) = args.get("workspace_id").and_then(Value::as_str)
        && ctx
            .with_db(|db| db.workspace_archived(id))
            .map_err(failed)?
    {
        return Err(unknown_workspace(id));
    }
    Ok(())
}
