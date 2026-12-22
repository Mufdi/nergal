use serde_json::{Value, json};

use super::util::*;
use crate::commands::git as core;
use crate::ctl::commands::refs::validate_ref;
use crate::mcp::{CallerInfo, DaemonContext};

pub(super) async fn run(
    name: &str,
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Option<Out> {
    let kind = name.strip_prefix("git.stash.")?;
    let known = ["list", "create", "apply", "pop", "drop", "show", "branch"];
    if !known.contains(&kind) {
        return None;
    }
    Some(stash(kind, ctx, caller, args, pin).await)
}

async fn stash(
    kind: &str,
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let (db, id) = (db(ctx), target.id.clone());
    let cwd = Some(target.cwd.as_path());
    let index = || {
        arg_u64(args, "index")
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| invalid("`index` must be a non-negative integer"))
    };
    let result = match kind {
        "list" => {
            let stashes = read(ctx, cwd, move || core::stash_list_core(&db, &id)).await?;
            json!({"stashes": stashes})
        }
        "show" => {
            let index = index()?;
            let files = read(ctx, cwd, move || core::stash_show_core(&db, &id, index)).await?;
            json!({"files": files})
        }
        "create" => {
            let message = need(args, "message")?.to_string();
            effect(cwd, move || core::stash_create_core(&db, &id, &message)).await?;
            json!({})
        }
        "apply" | "pop" => {
            let index = index()?;
            let popping = kind == "pop";
            let outcome = effect(cwd, move || {
                if popping {
                    core::stash_pop_core(&db, &id, index)
                } else {
                    core::stash_apply_core(&db, &id, index)
                }
            })
            .await?;
            json!({"conflicted_files": outcome.conflicted_files, "stash_kept": outcome.stash_kept})
        }
        "drop" => {
            let index = index()?;
            super::pins::check_stash(ctx, &target, index, pin).await?;
            effect(cwd, move || core::stash_drop_core(&db, &id, index)).await?;
            json!({})
        }
        _ => {
            let index = index()?;
            let branch = need(args, "branch_name")?.to_string();
            validate_ref(&branch)?;
            effect(cwd, move || {
                core::stash_branch_core(&db, &id, index, &branch)
            })
            .await?;
            json!({})
        }
    };
    if !matches!(kind, "list" | "show") {
        changed(ctx, "git", &target.id);
    }
    Ok(with_session(result, &target.id))
}
