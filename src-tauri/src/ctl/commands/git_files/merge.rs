use serde_json::{Value, json};

use super::util::*;
use crate::commands::{branches, git as git_core, ship_pr};
use crate::ctl::CtlError;
use crate::mcp::{CallerInfo, DaemonContext};

pub(super) async fn run(
    name: &str,
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Option<Out> {
    Some(match name {
        "git.merge" => merge(ctx, caller, args, pin).await,
        "git.pending-merge" => pending(ctx, caller, args, pin).await,
        "git.complete-merge" => complete(ctx, caller, args, pin).await,
        "git.commit-files" => commit_files(ctx, args).await,
        "git.commit-diff" => commit_diff(ctx, args).await,
        _ => return None,
    })
}

async fn merge(ctx: &DaemonContext, caller: &CallerInfo, args: &Value, pin: Option<&Value>) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    super::pins::check_publish(ctx, &target, args, pin).await?;
    let into = need(args, "target_branch")?.to_string();
    let (db, id) = (db(ctx), target.id.clone());
    let outcome = effect(Some(&target.cwd), move || {
        crate::commands::workspaces_sessions::merge_session_core(&db, &id, &into)
    })
    .await?;
    if !outcome.success && !outcome.conflict {
        return Err(CtlError::new("failed", outcome.message));
    }
    changed(ctx, "git", &target.id);
    Ok(json!({
        "session_id": target.id,
        "success": outcome.success,
        "conflict": outcome.conflict,
        "message": outcome.message,
    }))
}

async fn pending(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let (db, id) = (db(ctx), target.id.clone());
    let pending = read(ctx, Some(&target.cwd), move || {
        ship_pr::has_pending_merge_blocking(&db, id)
    })
    .await?;
    Ok(json!({"session_id": target.id, "pending": pending}))
}

async fn complete(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    super::pins::check_publish(ctx, &target, args, pin).await?;
    let (db, id) = (db(ctx), target.id.clone());
    let hash = effect(Some(&target.cwd), move || {
        ship_pr::complete_pending_merge_core(&db, &id)
    })
    .await?;
    changed(ctx, "git", &target.id);
    Ok(json!({"session_id": target.id, "hash": hash}))
}

fn scope_of(args: &Value) -> Result<branches::CommitScope, CtlError> {
    let scope = args.get("scope").unwrap_or(&Value::Null);
    match (arg_str(scope, "session_id"), arg_str(scope, "workspace_id")) {
        (Some(id), None) => Ok(branches::CommitScope::Session {
            session_id: id.to_string(),
        }),
        (None, Some(id)) => Ok(branches::CommitScope::Workspace {
            workspace_id: id.to_string(),
        }),
        _ => Err(invalid(
            "`scope` needs exactly one of `session_id` or `workspace_id`",
        )),
    }
}

async fn commit_files(ctx: &DaemonContext, args: &Value) -> Out {
    let scope = scope_of(args)?;
    let hash = need(args, "hash")?.to_string();
    let db = db(ctx);
    let files = read(ctx, None, move || {
        branches::scoped_commit_files_core(&db, &scope, &hash)
    })
    .await?;
    Ok(json!({"files": files}))
}

async fn commit_diff(ctx: &DaemonContext, args: &Value) -> Out {
    let scope = scope_of(args)?;
    let hash = need(args, "hash")?.to_string();
    let file = need(args, "file_path")?.to_string();
    let db = db(ctx);
    let response: git_core::DiffResponse = read(ctx, None, move || {
        branches::commit_file_diff_core(&db, &scope, &hash, &file)
    })
    .await?;
    let (diff_text, truncated) = cut_output(&response.diff_text);
    Ok(json!({
        "file_path": response.file_path,
        "is_new": response.is_new,
        "diff_text": diff_text,
        "truncated": truncated,
    }))
}
