use serde_json::{Value, json};

use super::util::*;
use super::{cleanup, emit_domain};
use crate::commands::branches;
use crate::ctl::CtlError;
use crate::ctl::auto_approve::activate_placed;
use crate::ctl::commands::common::failed;
use crate::ctl::commands::session::{acquire_ticket, placement};
use crate::ctl::host::{Activation, ActivationKind};
use crate::ctl::spawn_guard::SpawnKind;
use crate::mcp::{CallerInfo, DaemonContext};

pub(super) async fn run(
    name: &str,
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
    confirmed: bool,
) -> Option<Out> {
    Some(match name {
        "branch.list" => list(ctx, args).await,
        "branch.commits" => commits(ctx, args).await,
        "branch.open-session" => open_session(ctx, caller, args, confirmed).await,
        "branch.delete" => delete(ctx, args).await,
        "session.cleanup-merged" => cleanup::cleanup(ctx, args, pin).await,
        _ => return None,
    })
}

async fn list(ctx: &DaemonContext, args: &Value) -> Out {
    let workspace = need(args, "workspace_id")?.to_string();
    let (db, ws) = (db(ctx), workspace.clone());
    let rows = read(ctx, None, move || {
        branches::list_local_branches_core(&db, &ws)
    })
    .await?;
    Ok(json!({"workspace_id": workspace, "branches": rows}))
}

async fn commits(ctx: &DaemonContext, args: &Value) -> Out {
    let workspace = need(args, "workspace_id")?.to_string();
    let branch = need(args, "branch")?.to_string();
    let (db, ws, name) = (db(ctx), workspace.clone(), branch.clone());
    let commits = read(ctx, None, move || {
        branches::branch_commits_core(&db, &ws, &name)
    })
    .await?;
    Ok(json!({"workspace_id": workspace, "branch": branch, "commits": commits}))
}

pub(super) async fn workspace_repo(
    ctx: &DaemonContext,
    workspace_id: &str,
) -> Result<std::path::PathBuf, CtlError> {
    let id = workspace_id.to_string();
    db_read(ctx, move |db| db.workspace_repo_path(&id))
        .await?
        .ok_or_else(|| {
            CtlError::new(
                "unknown_workspace",
                format!("no workspace `{workspace_id}`"),
            )
        })
}

async fn open_session(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    confirmed: bool,
) -> Out {
    let workspace = need(args, "workspace_id")?.to_string();
    let branch = need(args, "branch")?.to_string();
    let repo = workspace_repo(ctx, &workspace).await?;
    let ticket =
        acquire_ticket(ctx, caller, &workspace, &repo, SpawnKind::Create, confirmed).await?;
    let opened = ctx
        .ctl
        .host
        .open_branch_session(workspace.clone(), branch)
        .await
        .map_err(failed)?;
    ticket.register_session(&opened.id);
    drop(ticket);
    emit_domain(&*ctx.ctl.host, "branches", None, Some(&workspace), None);

    let activation = activate_placed(
        &*ctx.ctl.host,
        &opened,
        ActivationKind::Create,
        placement(args),
    )
    .await;
    let is_open = activation == Activation::Opened;
    Ok(json!({
        "session_id": opened.id,
        "name": opened.name,
        "workspace_id": opened.workspace_id,
        "worktree_path": opened.worktree_path,
        "opened": is_open,
        "activation": if is_open { "opened" } else { "deferred" },
    }))
}

async fn delete(ctx: &DaemonContext, args: &Value) -> Out {
    let workspace = need(args, "workspace_id")?.to_string();
    let branch = need(args, "branch")?.to_string();
    let sha = need(args, "expected_sha")?.to_string();
    let (db, ws) = (db(ctx), workspace.clone());
    let record = restore_record(&ctx.ctl.confinement.data_dir);
    let deleted = effect(None, move || {
        branches::delete_local_branch_core(&db, &ws, &branch, &sha, &record)
    })
    .await?;
    emit_domain(&*ctx.ctl.host, "branches", None, Some(&workspace), None);
    Ok(with_workspace(json_of(&deleted)?, &workspace))
}

/// An empty path makes the write-ahead append fail, so a missing data directory keeps the branch
/// instead of deleting it without a restore record (same rule as `deleted_branches_record`).
fn restore_record(data_dir: &std::path::Path) -> std::path::PathBuf {
    if data_dir.is_absolute() {
        data_dir.join("deleted-branches.log")
    } else {
        std::path::PathBuf::new()
    }
}

fn with_workspace(mut value: Value, workspace: &str) -> Value {
    if let Some(map) = value.as_object_mut() {
        map.insert("workspace_id".into(), json!(workspace));
        return value;
    }
    json!({"workspace_id": workspace, "value": value})
}
