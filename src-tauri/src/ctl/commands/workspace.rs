use std::collections::HashSet;
use std::path::Path;

use serde_json::{Value, json};

use super::common::{
    FRONTEND_WAIT, failed, pending_deletes, pending_error, require_window, required_str,
    workspace_row,
};
use super::session_ops::parse_shells;
use crate::ctl::CtlError;
use crate::mcp::DaemonContext;
use crate::models::EnvShellDef;

pub fn list(ctx: &DaemonContext) -> Result<Value, CtlError> {
    let workspaces = ctx
        .with_db(|db| db.get_workspaces())
        .map_err(|e| CtlError::new("failed", format!("{e:#}")))?;
    let entries: Vec<Value> = workspaces
        .iter()
        .map(|workspace| {
            json!({
                "id": workspace.id,
                "name": workspace.name,
                "repo_path": workspace.repo_path,
                "is_git": crate::worktree::is_git_repo(&workspace.repo_path),
            })
        })
        .collect();
    Ok(Value::Array(entries))
}

pub fn get(ctx: &DaemonContext, args: &Value) -> Result<Value, CtlError> {
    let workspace = workspace_row(ctx, required_str(args, "workspace_id")?)?;
    let live = ctx.agents.live_session_ids();
    let suggestions = ctx
        .with_db(|db| db.get_workspace_env_shell_suggestions(&workspace.id))
        .map_err(failed)?;
    let sessions: Vec<Value> = workspace
        .sessions
        .iter()
        .map(|session| {
            json!({
                "id": session.id,
                "name": session.name,
                "agent": session.agent_id,
                "worktree_path": session.worktree_path,
                "is_live": live.contains(&session.id),
            })
        })
        .collect();
    Ok(json!({
        "id": workspace.id,
        "name": workspace.name,
        "repo_path": workspace.repo_path,
        "is_git": crate::worktree::is_git_repo(&workspace.repo_path),
        "sessions": sessions,
        "env_shell_suggestions": suggestions,
    }))
}

pub async fn upsert_shown(ctx: &DaemonContext, workspace: &crate::models::Workspace) -> bool {
    let host = &*ctx.ctl.host;
    if !host.frontend_ready() {
        return false;
    }
    let mut shown = workspace.clone();
    crate::commands::fill_runtime_fields(&ctx.agents, &mut shown);
    host.frontend_call(
        "ui.workspace-upsert",
        json!({"workspace": shown}),
        FRONTEND_WAIT,
    )
    .await
    .is_ok()
}

pub async fn create(ctx: &DaemonContext, args: &Value) -> Result<Value, CtlError> {
    let path = Path::new(required_str(args, "path")?);
    if !path.is_dir() {
        return Err(CtlError::new(
            "invalid_args",
            "`path` is not an existing directory",
        ));
    }
    let made = ctx
        .with_db(|db| crate::commands::create_workspace_core(db, path).map_err(anyhow::Error::msg))
        .map_err(failed)?;
    if !made.created
        && pending_deletes(ctx)
            .await?
            .workspaces
            .contains(&made.workspace.id)
    {
        return Err(pending_error("workspace"));
    }
    let shown = upsert_shown(ctx, &made.workspace).await;
    Ok(json!({
        "workspace": made.workspace,
        "created": made.created,
        "shown": shown,
    }))
}

pub async fn plan_delete(
    ctx: &DaemonContext,
    workspace_id: &str,
) -> Result<crate::models::Workspace, CtlError> {
    let workspace = workspace_row(ctx, workspace_id)?;
    require_window(ctx)?;
    if pending_deletes(ctx)
        .await?
        .workspaces
        .contains(workspace_id)
    {
        return Err(pending_error("workspace"));
    }
    Ok(workspace)
}

/// `accepted` holds the sessions the user saw at risk in the dialog and allowed.
pub async fn delete(
    ctx: &DaemonContext,
    args: &Value,
    accepted: Option<&Value>,
) -> Result<Value, CtlError> {
    let workspace_id = required_str(args, "workspace_id")?;
    plan_delete(ctx, workspace_id).await?;
    ctx.ctl
        .host
        .frontend_call(
            "ui.workspace-delete",
            json!({
                "workspace_id": workspace_id,
                "accepted_loss_session_ids": accepted.cloned().unwrap_or_else(|| json!([])),
            }),
            FRONTEND_WAIT,
        )
        .await
}

pub async fn reorder(ctx: &DaemonContext, args: &Value) -> Result<Value, CtlError> {
    let ordered: Vec<String> = args
        .get("ordered_ids")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    let current: Vec<String> = ctx
        .with_db(|db| Ok(db.get_workspaces()?.into_iter().map(|w| w.id).collect()))
        .map_err(failed)?;
    let wanted: HashSet<&String> = ordered.iter().collect();
    let known: HashSet<&String> = current.iter().collect();
    if ordered.len() != current.len() || wanted != known {
        return Err(CtlError::new(
            "invalid_order",
            "`ordered_ids` must list every workspace exactly once",
        )
        .with_hint("run `workspace.list` and reorder that list"));
    }
    ctx.with_db(|db| db.set_workspace_order(&ordered))
        .map_err(failed)?;
    let host = &*ctx.ctl.host;
    let shown = host.frontend_ready()
        && host
            .frontend_call(
                "ui.workspaces-reordered",
                json!({"ordered_ids": ordered}),
                FRONTEND_WAIT,
            )
            .await
            .is_ok();
    Ok(json!({"ordered_ids": ordered, "shown": shown}))
}

fn normalized_dir(args: &Value) -> Option<String> {
    args.get("dir")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|dir| !dir.is_empty())
        .map(str::to_string)
}

pub async fn set_openspec_dir(ctx: &DaemonContext, args: &Value) -> Result<Value, CtlError> {
    let workspace_id = required_str(args, "workspace_id")?;
    workspace_row(ctx, workspace_id)?;
    let dir = normalized_dir(args);
    ctx.with_db(|db| db.set_workspace_openspec_dir(workspace_id, dir.as_deref()))
        .map_err(failed)?;
    let host = &*ctx.ctl.host;
    let retargeted = host.frontend_ready()
        && host
            .frontend_call(
                "ui.openspec-retarget",
                json!({"workspace_id": workspace_id}),
                FRONTEND_WAIT,
            )
            .await
            .is_ok();
    Ok(json!({"workspace_id": workspace_id, "dir": dir, "retargeted": retargeted}))
}

pub fn set_plans_dir(ctx: &DaemonContext, args: &Value) -> Result<Value, CtlError> {
    let workspace_id = required_str(args, "workspace_id")?;
    workspace_row(ctx, workspace_id)?;
    let dir = normalized_dir(args);
    ctx.with_db(|db| db.set_workspace_plans_dir(workspace_id, dir.as_deref()))
        .map_err(failed)?;
    Ok(json!({"workspace_id": workspace_id, "dir": dir}))
}

pub fn set_env_shells(ctx: &DaemonContext, args: &Value) -> Result<Value, CtlError> {
    let workspace_id = required_str(args, "workspace_id")?;
    workspace_row(ctx, workspace_id)?;
    let suggestions: Vec<EnvShellDef> = parse_shells(
        args.get("suggestions")
            .ok_or_else(|| CtlError::new("invalid_args", "`suggestions` is required"))?,
        "suggestions",
    )?
    .into_iter()
    .filter(|shell| !shell.command.trim().is_empty())
    .collect();
    ctx.with_db(|db| db.set_workspace_env_shell_suggestions(workspace_id, &suggestions))
        .map_err(failed)?;
    Ok(json!({"workspace_id": workspace_id, "count": suggestions.len()}))
}

pub async fn init_git(ctx: &DaemonContext, args: &Value) -> Result<Value, CtlError> {
    let workspace_id = required_str(args, "workspace_id")?;
    let workspace = workspace_row(ctx, workspace_id)?;
    if crate::worktree::is_git_repo(&workspace.repo_path) {
        return Ok(json!({"workspace_id": workspace_id, "initialized": false, "shown": false}));
    }
    let repo = workspace.repo_path.clone();
    tokio::task::spawn_blocking(move || crate::worktree::init_repo(&repo))
        .await
        .map_err(failed)?
        .map_err(failed)?;
    let mut refreshed = workspace;
    refreshed.is_git = true;
    let shown = upsert_shown(ctx, &refreshed).await;
    Ok(json!({"workspace_id": workspace_id, "initialized": true, "shown": shown}))
}

#[cfg(test)]
#[path = "workspace_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "workspace_delete_loss_tests.rs"]
mod delete_loss_tests;

#[cfg(test)]
#[path = "workspace_delete_review_tests.rs"]
mod delete_round1_tests;

#[cfg(test)]
#[path = "workspace_vault_tests.rs"]
mod vault_tests;
