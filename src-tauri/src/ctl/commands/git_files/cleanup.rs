use serde_json::{Value, json};

use super::emit_domain;
use super::util::*;
use crate::ctl::commands::common::{FRONTEND_WAIT, session_row};
use crate::mcp::DaemonContext;

pub(super) async fn cleanup(ctx: &DaemonContext, args: &Value) -> Out {
    let id = need(args, "session_id")?.to_string();
    let session = session_row(ctx, &id)?;
    let result = ctx
        .ctl
        .host
        .cleanup_merged_session(id.clone())
        .await
        .map_err(|e| crate::ctl::CtlError::new("failed", e))?;
    let removed = ctx
        .ctl
        .host
        .frontend_call(
            "session.removed",
            json!({"session_id": id, "workspace_id": session.workspace_id}),
            FRONTEND_WAIT,
        )
        .await;
    emit_domain(
        &*ctx.ctl.host,
        "branches",
        None,
        Some(&session.workspace_id),
        None,
    );
    Ok(json!({
        "session_id": id,
        "workspace_id": session.workspace_id,
        "deleted": result.deleted,
        "warnings": result.warnings,
        "archived_plans_path": result.archived_plans_path,
        "ui": if removed.is_ok() { "updated" } else { "stale" },
    }))
}
