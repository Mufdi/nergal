use serde_json::{Value, json};

use super::util::*;
use crate::commands::openspec as core;
use crate::ctl::CtlError;
use crate::ctl::confine::Mode;
use crate::mcp::{CallerInfo, DaemonContext};

pub(super) async fn run(
    name: &str,
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Option<Out> {
    let result = match name {
        "openspec.list" => list(ctx, caller, args, pin).await,
        "openspec.read" => read_artifact(ctx, caller, args, pin).await,
        "openspec.write" => write(ctx, caller, args, pin).await,
        "openspec.dirs" => dirs(ctx, args).await,
        _ => return None,
    };
    Some(result.map_err(retag))
}

async fn list(ctx: &DaemonContext, caller: &CallerInfo, args: &Value, pin: Option<&Value>) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let (db, id) = (db(ctx), target.id.clone());
    let changes = read(ctx, Some(&target.cwd), move || {
        core::openspec_list_core(&db, &id)
    })
    .await?;
    Ok(json!({"session_id": target.id, "changes": json_of(&changes)?}))
}

async fn read_artifact(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let (change, path) = (
        need(args, "change")?.to_string(),
        need(args, "path")?.to_string(),
    );
    let (db, id, dirs) = (db(ctx), target.id.clone(), ctx.ctl.confinement.clone());
    let (change_name, path_name) = (change.clone(), path.clone());
    let text = read_ctl(ctx, None, move || {
        let dir = core::openspec_dir_of(&db, &id).map_err(|e| CtlError::new("failed", e))?;
        confine_blocking(&dirs, &dir, ".", Mode::Read)?;
        let file = core::read_artifact_path(&dir, &change_name, &path_name)
            .map_err(|e| CtlError::new("failed", e))?;
        confine_blocking(&dirs, &dir, &file.to_string_lossy(), Mode::Read)?;
        std::fs::read_to_string(&file)
            .map_err(|e| CtlError::new("failed", format!("failed to read the artifact: {e}")))
    })
    .await?;
    let (content, truncated) = cut_output(&text);
    Ok(json!({
        "session_id": target.id,
        "change": change,
        "path": path,
        "content": content,
        "truncated": truncated,
    }))
}

pub(super) async fn vet_write(
    ctx: &DaemonContext,
    session_id: &str,
    change: &str,
    path: &str,
) -> Result<std::path::PathBuf, CtlError> {
    let (db, id, dirs) = (db(ctx), session_id.to_string(), ctx.ctl.confinement.clone());
    let (change, path) = (change.to_string(), path.to_string());
    read_ctl(ctx, None, move || {
        let dir = core::openspec_dir_of(&db, &id).map_err(|e| CtlError::new("failed", e))?;
        confine_blocking(&dirs, &dir, ".", Mode::Write)?;
        let file = if core::is_archived_change(&change) {
            Err(CtlError::new("failed", "change not found or is archived"))
        } else {
            core::writable_artifact_path(&dir, &change, &path)
                .map_err(|e| CtlError::new("failed", e))
        }?;
        confine_blocking(&dirs, &dir, &file.to_string_lossy(), Mode::Write)
    })
    .await
}

async fn write(ctx: &DaemonContext, caller: &CallerInfo, args: &Value, pin: Option<&Value>) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let (change, path, content) = (
        need(args, "change")?.to_string(),
        need(args, "path")?.to_string(),
        need(args, "content")?.to_string(),
    );
    let file = vet_write(ctx, &target.id, &change, &path).await?;
    super::pins::check_path(&file.to_string_lossy(), pin)?;
    effect(None, move || {
        core::write_artifact_with(&file, &content, true)
    })
    .await?;
    Ok(json!({"session_id": target.id, "change": change, "path": path}))
}

async fn dirs(ctx: &DaemonContext, args: &Value) -> Out {
    let workspace = need(args, "workspace_id")?.to_string();
    let (db, ws) = (db(ctx), workspace.clone());
    let info = read(ctx, None, move || core::openspec_dirs_core(&db, &ws)).await?;
    Ok(json!({
        "workspace_id": workspace,
        "configured": info.configured,
        "default_dir": info.default_dir,
    }))
}
