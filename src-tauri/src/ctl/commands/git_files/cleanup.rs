use serde_json::{Value, json};

use super::emit_domain;
use super::util::*;
use crate::ctl::commands::common::FRONTEND_WAIT;
use crate::mcp::DaemonContext;

/// The dialog showed the branch, the unmerged-commit count and the dirty flag; deleting after either
/// changed would destroy work the user never saw.
async fn refuse_when_changed(
    ctx: &DaemonContext,
    id: &str,
    cwd: Option<&std::path::Path>,
    pin: Option<&Value>,
) -> Result<(), crate::ctl::CtlError> {
    let Some(pin) = pin.filter(|pin| pin.get("commits").is_some()) else {
        return Ok(());
    };
    let (db, sid) = (db(ctx), id.to_string());
    let now = read(ctx, cwd, move || {
        crate::commands::workspaces_sessions::cleanup_preview_core(&db, &sid)
    })
    .await?;
    let same = pin["commits"] == json!(now.commits_not_in_target)
        && pin["dirty"] == json!(now.dirty)
        && pin["branch"] == json!(now.branch);
    if same {
        return Ok(());
    }
    Err(crate::ctl::CtlError::new(
        "target_changed",
        "the session changed after the dialog was shown",
    ))
}

pub(super) async fn cleanup(ctx: &DaemonContext, args: &Value, pin: Option<&Value>) -> Out {
    let id = need(args, "session_id")?.to_string();
    let session = session_row_pooled(ctx, &id).await?;
    refuse_when_changed(ctx, &id, session.worktree_path.as_deref(), pin).await?;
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
            json!({
                "session_id": id,
                "workspace_id": session.workspace_id,
                "warnings": result.warnings,
                "archived_plans_path": result.archived_plans_path,
            }),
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
