use serde_json::{Value, json};

use super::util::*;
use crate::commands::conflicts as core;
use crate::ctl::confine::Mode;
use crate::mcp::{CallerInfo, DaemonContext};

pub(super) async fn run(
    name: &str,
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Option<Out> {
    Some(match name {
        "conflict.list" => list(ctx, caller, args, pin).await,
        "conflict.versions" => versions(ctx, caller, args, pin).await,
        "conflict.resolve" => resolve(ctx, caller, args, pin).await,
        "conflict.prompt" => prompt(ctx, caller, args, pin).await,
        _ => return None,
    })
}

async fn list(ctx: &DaemonContext, caller: &CallerInfo, args: &Value, pin: Option<&Value>) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let (db, id) = (db(ctx), target.id.clone());
    let files = read(ctx, Some(&target.cwd), move || {
        core::get_conflicted_files_blocking(&db, id)
    })
    .await?;
    Ok(json!({"session_id": target.id, "files": files}))
}

async fn versions(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let (_, relative) = confine_relative(ctx, &target.cwd, need(args, "path")?, Mode::Read).await?;
    let (db, id) = (db(ctx), target.id.clone());
    let versions = read(ctx, Some(&target.cwd), move || {
        core::conflict_versions_core(&db, &id, &relative)
    })
    .await?;
    Ok(with_session(json_of(&versions)?, &target.id))
}

async fn resolve(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let confined = confine_path(ctx, &target.cwd, need(args, "path")?, Mode::Write).await?;
    let relative = relative_to(&target.cwd, &confined);
    super::pins::check_path(&relative, pin)?;
    let merged = need(args, "merged")?.to_string();
    let (db, id) = (db(ctx), target.id.clone());
    let remaining = effect(Some(&target.cwd), move || {
        core::conflict_resolve_with(&db, &id, &relative, &merged, true)
    })
    .await?;
    changed(ctx, "git", &target.id);
    Ok(json!({"session_id": target.id, "remaining": remaining}))
}

async fn prompt(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let (path, ours, theirs, merged) = (
        need(args, "path")?.to_string(),
        need(args, "ours")?.to_string(),
        need(args, "theirs")?.to_string(),
        need(args, "original_merged")?.to_string(),
    );
    let intent = arg_str(args, "intent").map(str::to_string);
    let (db, id) = (db(ctx), target.id.clone());
    let prompt = read(ctx, Some(&target.cwd), move || {
        core::build_conflict_prompt_core(
            &db,
            &id,
            &path,
            &ours,
            &theirs,
            &merged,
            intent.as_deref(),
        )
    })
    .await?;
    Ok(json!({"session_id": target.id, "prompt": prompt}))
}
