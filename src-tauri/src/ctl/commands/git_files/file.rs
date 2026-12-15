use serde_json::{Value, json};

use super::util::*;
use crate::commands::files as core;
use crate::ctl::confine::Mode;
use crate::mcp::{CallerInfo, DaemonContext};

const READ_CHUNK: u64 = 1024 * 1024;

pub(super) async fn run(
    name: &str,
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Option<Out> {
    let result = match name {
        "file.list" => list(ctx, caller, args, pin).await,
        "file.search" => search(ctx, caller, args, pin).await,
        "file.read" => read_file(ctx, caller, args, pin).await,
        "file.write" => write(ctx, caller, args, pin).await,
        "file.editors" => json_of(&json!({"editors": core::detect_editors()})),
        "file.open-in-editor" => open(ctx, caller, args, pin).await,
        _ => return None,
    };
    Some(result.map_err(retag))
}

async fn relative_arg(
    ctx: &DaemonContext,
    cwd: &std::path::Path,
    path: &str,
    mode: Mode,
) -> Result<String, crate::ctl::CtlError> {
    let (_, relative) = confine_relative(ctx, cwd, path, mode).await?;
    Ok(if relative.is_empty() {
        ".".into()
    } else {
        relative
    })
}

async fn list(ctx: &DaemonContext, caller: &CallerInfo, args: &Value, pin: Option<&Value>) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let relative = relative_arg(
        ctx,
        &target.cwd,
        arg_str(args, "path").unwrap_or("."),
        Mode::Read,
    )
    .await?;
    let root = target.cwd.clone();
    let entries = read(ctx, Some(&target.cwd), move || {
        core::list_directory_core(&root, &relative)
    })
    .await?;
    Ok(json!({"session_id": target.id, "entries": json_of(&entries)?}))
}

async fn search(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let query = need(args, "query")?.to_string();
    let root = target.cwd.clone();
    let hits = read(ctx, Some(&target.cwd), move || {
        core::search_files_core(&root, &query)
    })
    .await?;
    Ok(json!({"session_id": target.id, "entries": json_of(&hits)?}))
}

async fn read_file(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let relative = relative_arg(ctx, &target.cwd, need(args, "path")?, Mode::Read).await?;
    let offset = arg_u64(args, "offset").unwrap_or(0);
    let limit = arg_u64(args, "limit")
        .unwrap_or(READ_CHUNK)
        .clamp(1, READ_CHUNK);
    let (root, path) = (target.cwd.clone(), relative.clone());
    let chunk = read(ctx, Some(&target.cwd), move || {
        core::read_file_core(&root, &path, offset, limit as usize)
    })
    .await?;
    Ok(json!({
        "session_id": target.id,
        "path": relative,
        "content": chunk.content,
        "truncated": chunk.truncated,
        "next_offset": chunk.next_offset,
    }))
}

async fn write(ctx: &DaemonContext, caller: &CallerInfo, args: &Value, pin: Option<&Value>) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let relative = relative_arg(ctx, &target.cwd, need(args, "path")?, Mode::Write).await?;
    let content = need(args, "content")?.to_string();
    let (root, path) = (target.cwd.clone(), relative.clone());
    effect(Some(&target.cwd), move || {
        core::write_file_core(&root, &path, &content)
    })
    .await?;
    changed(ctx, "git", &target.id);
    Ok(json!({"session_id": target.id, "path": relative}))
}

async fn open(ctx: &DaemonContext, caller: &CallerInfo, args: &Value, pin: Option<&Value>) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let editor = need(args, "editor_id")?.to_string();
    let file = match arg_str(args, "path") {
        Some(path) => Some(confine_path(ctx, &target.cwd, path, Mode::Read).await?),
        None => None,
    };
    let cwd = target.cwd.clone();
    let hooks = ctx.ctl.editors.clone();
    effect(Some(&target.cwd), move || {
        core::open_in_editor_core(
            &cwd,
            &editor,
            file.as_deref(),
            &|command| (hooks.which)(command),
            &|command, dir, file| (hooks.spawn)(command, dir, file),
        )
    })
    .await?;
    Ok(json!({"session_id": target.id, "opened": true}))
}
