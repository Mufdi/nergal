use serde_json::{Value, json};

use super::util::*;
use crate::commands::git as core;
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
        "git.status" => status(ctx, caller, args, pin).await,
        "git.info" => info(ctx, caller, args, pin).await,
        "git.changed-files" => changed_files(ctx, caller, args, pin).await,
        "git.diff" => diff(ctx, caller, args, pin).await,
        "git.stage" => stage(ctx, caller, args, pin, true).await,
        "git.unstage" => stage(ctx, caller, args, pin, false).await,
        "git.commit" => commit(ctx, caller, args, pin).await,
        "git.rename-branch" => rename_branch(ctx, caller, args, pin).await,
        "git.commits" => commits(ctx, caller, args, pin).await,
        "git.branches" => branches(ctx, args).await,
        "git.pull-target" => pull_target(ctx, caller, args, pin).await,
        "git.push" => push(ctx, caller, args, pin).await,
        _ => return None,
    })
}

async fn status(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let (db, id) = (db(ctx), target.id.clone());
    let status = read(ctx, Some(&target.cwd), move || {
        core::git_status_core(&db, &id)
    })
    .await?;
    Ok(with_session(json_of(&status)?, &target.id))
}

async fn info(ctx: &DaemonContext, caller: &CallerInfo, args: &Value, pin: Option<&Value>) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let (db, id) = (db(ctx), target.id.clone());
    let info = read(ctx, Some(&target.cwd), move || {
        core::get_session_git_info_blocking(&db, id)
    })
    .await?;
    Ok(with_session(json_of(&info)?, &target.id))
}

async fn changed_files(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let (db, id) = (db(ctx), target.id.clone());
    let files = read(ctx, Some(&target.cwd), move || {
        core::changed_files_core(&db, &id)
    })
    .await?;
    let files: Vec<Value> = files
        .iter()
        .map(|f| {
            let relative = |path: &str| {
                let path = std::path::Path::new(path);
                let rel = path.strip_prefix(&target.cwd).unwrap_or(path);
                rel.to_string_lossy().into_owned()
            };
            let mut file = json!({"path": relative(&f.path), "status": f.status});
            if let Some(old) = &f.old_path {
                file["old_path"] = json!(relative(old));
            }
            file
        })
        .collect();
    Ok(json!({"session_id": target.id, "files": files}))
}

async fn diff(ctx: &DaemonContext, caller: &CallerInfo, args: &Value, pin: Option<&Value>) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let file = need(args, "file_path")?;
    let (_, relative) = confine_relative(ctx, &target.cwd, file, Mode::Read).await?;
    let (db, id) = (db(ctx), target.id.clone());
    let response = read(ctx, Some(&target.cwd), move || {
        core::file_diff_core(&db, &id, &relative)
    })
    .await?;
    let (diff_text, truncated) = cut_output(&response.diff_text);
    Ok(json!({
        "session_id": target.id,
        "file_path": response.file_path,
        "is_new": response.is_new,
        "diff_text": diff_text,
        "truncated": truncated,
    }))
}

async fn stage(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
    staging: bool,
) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let path = arg_str(args, "path").map(str::to_string);
    let all = args.get("all") == Some(&Value::Bool(true));
    if path.is_some() == all {
        return Err(invalid("pass exactly one of `path` or `all: true`"));
    }
    let (db, id) = (db(ctx), target.id.clone());
    effect(Some(&target.cwd), move || {
        if staging {
            core::stage_core(&db, &id, path.as_deref(), all)
        } else {
            core::unstage_core(&db, &id, path.as_deref(), all)
        }
    })
    .await?;
    changed(ctx, "git", &target.id);
    Ok(json!({"session_id": target.id}))
}

async fn commit(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let message = need(args, "message")?.trim().to_string();
    if message.is_empty() {
        return Err(invalid("`message` must not be blank"));
    }
    let (db, id) = (db(ctx), target.id.clone());
    let hash = effect(Some(&target.cwd), move || {
        core::git_commit_blocking(&db, id, message)
    })
    .await?;
    changed(ctx, "git", &target.id);
    Ok(json!({"session_id": target.id, "hash": hash}))
}

async fn rename_branch(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let new_name = need(args, "new_name")?.to_string();
    crate::ctl::commands::refs::validate_ref(&new_name)?;
    let (db, id, name) = (db(ctx), target.id.clone(), new_name.clone());
    effect(Some(&target.cwd), move || {
        core::rename_branch_core(&db, &id, &name)
    })
    .await?;
    changed(ctx, "git", &target.id);
    Ok(json!({"session_id": target.id, "branch": new_name}))
}

async fn commits(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let count = need_u32(args, "count")?;
    let (db, id) = (db(ctx), target.id.clone());
    let commits = read(ctx, Some(&target.cwd), move || {
        core::get_recent_commits_blocking(&db, id, count)
    })
    .await?;
    Ok(json!({"session_id": target.id, "commits": commits}))
}

async fn branches(ctx: &DaemonContext, args: &Value) -> Out {
    let workspace = need(args, "workspace_id")?.to_string();
    let (db, ws) = (db(ctx), workspace.clone());
    let branches = read(ctx, None, move || core::branches_core(&db, &ws)).await?;
    Ok(json!({"workspace_id": workspace, "branches": branches}))
}

async fn pull_target(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let branch = need(args, "target")?.to_string();
    let (db, id) = (db(ctx), target.id.clone());
    let conflicted = effect(Some(&target.cwd), move || {
        core::pull_target_core(&db, &id, &branch)
    })
    .await?;
    changed(ctx, "git", &target.id);
    Ok(json!({"session_id": target.id, "conflicted_files": conflicted}))
}

async fn push(ctx: &DaemonContext, caller: &CallerInfo, args: &Value, pin: Option<&Value>) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    super::pins::check_publish(ctx, &target, args, pin).await?;
    let (db, id) = (db(ctx), target.id.clone());
    let pushed = effect(Some(&target.cwd), move || core::git_push_blocking(&db, id)).await?;
    changed(ctx, "git", &target.id);
    Ok(json!({"session_id": target.id, "pushed": pushed}))
}
