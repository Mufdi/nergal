use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::util::*;
use crate::commands::ship_pr::{self, ShipArgs};
use crate::mcp::{CallerInfo, DaemonContext};
use crate::worktree::{GhBin, ReadBudget};

const AUTH_TTL: Duration = Duration::from_secs(30);
const READ_BUDGET: Duration = Duration::from_secs(55);

pub(super) async fn run(
    name: &str,
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Option<Out> {
    let result = match name {
        "ship.run" => ship(ctx, caller, args, pin).await,
        "ship.preview" => preview(ctx, caller, args, pin).await,
        "pr.create" => create(ctx, caller, args, pin).await,
        "pr.status" => status(ctx, caller, args, pin).await,
        "pr.list" => list(ctx, args).await,
        "pr.diff" => diff(ctx, args).await,
        "pr.checks" => checks(ctx, caller, args, pin).await,
        "pr.merge" => merge(ctx, args, pin).await,
        "pr.auto-merge" => auto_merge(ctx, caller, args, pin).await,
        _ => return None,
    };
    let is_read = matches!(
        name,
        "ship.preview" | "pr.status" | "pr.list" | "pr.diff" | "pr.checks"
    );
    Some(result.map_err(if is_read { retag_read } else { retag }))
}

pub(super) fn read_gh(ctx: &DaemonContext) -> GhBin {
    let budget = (ctx.ctl.pools.read_limit * 11 / 12).min(READ_BUDGET);
    ctx.ctl
        .gh
        .clone()
        .with_deadline(ReadBudget::start(budget).deadline())
}

async fn ship(ctx: &DaemonContext, caller: &CallerInfo, args: &Value, pin: Option<&Value>) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    super::pins::check_publish(ctx, &target, args, pin).await?;
    let message = arg_str(args, "message").map(str::to_string);
    let title = need(args, "pr_title")?.to_string();
    let body = need(args, "pr_body")?.to_string();
    let auto_merge = args.get("auto_merge") == Some(&Value::Bool(true));
    let target_branch = arg_str(args, "target_branch").map(str::to_string);
    let (db, id, gh) = (db(ctx), target.id.clone(), ctx.ctl.gh.clone());
    let host = ctx.ctl.host.clone();
    let result = effect(Some(&target.cwd), move || {
        let progress = |stage: &str, ok: bool| {
            host.emit(
                "ship:progress",
                json!({"session_id": id, "stage": stage, "ok": ok}),
            );
        };
        ship_pr::git_ship_core(
            &db,
            &id,
            &ShipArgs {
                message: message.as_deref(),
                pr_title: &title,
                pr_body: &body,
                auto_merge,
                target_branch: target_branch.as_deref(),
            },
            &gh,
            &|stage, ok| progress(stage.as_str(), ok),
            &|ok| progress("auto-merge", ok),
        )
    })
    .await?;
    changed(ctx, "git", &target.id);
    Ok(with_session(json_of(&result)?, &target.id))
}

async fn preview(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let (db, id) = (db(ctx), target.id.clone());
    let data = read(ctx, Some(&target.cwd), move || {
        ship_pr::get_pr_preview_data_blocking(&db, id)
    })
    .await?;
    Ok(with_session(json_of(&data)?, &target.id))
}

async fn create(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    super::pins::check_publish(ctx, &target, args, pin).await?;
    let title = need(args, "title")?.to_string();
    let body = need(args, "body")?.to_string();
    let (db, id, gh) = (db(ctx), target.id.clone(), ctx.ctl.gh.clone());
    let info = effect(Some(&target.cwd), move || {
        ship_pr::create_pr_core(&db, &id, &title, &body, &gh)
    })
    .await?;
    Ok(with_session(json_of(&info)?, &target.id))
}

fn cached_auth(ctx: &DaemonContext, gh: &GhBin) -> Option<bool> {
    let cache = ctx.ctl.gh_auth_cache.lock().ok()?;
    let (at, ok) = cache.get(&gh.program)?;
    (at.elapsed() < AUTH_TTL).then_some(*ok)
}

async fn status(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let unavailable = || json!({"session_id": target.id, "gh_available": false, "pr": null});
    let program = ctx.ctl.gh.clone();
    if !read_ctl(ctx, None, move || Ok(program.resolves())).await? {
        return Ok(unavailable());
    }
    let gh = read_gh(ctx);
    let authed = match cached_auth(ctx, &gh) {
        Some(ok) => ok,
        None => {
            let probe = gh.clone();
            let ok = network(ctx, Some(&target.cwd), move || {
                crate::worktree::gh_available_bounded(&probe).map_err(|e| e.to_string())
            })
            .await?;
            if let Ok(mut cache) = ctx.ctl.gh_auth_cache.lock() {
                cache.insert(gh.program.clone(), (Instant::now(), ok));
            }
            ok
        }
    };
    if !authed {
        return Ok(unavailable());
    }
    let (db, id) = (db(ctx), target.id.clone());
    let pr = network(ctx, Some(&target.cwd), move || {
        ship_pr::get_pr_status_blocking(&db, id, &gh)
    })
    .await?;
    Ok(json!({"session_id": target.id, "gh_available": true, "pr": pr}))
}

async fn list(ctx: &DaemonContext, args: &Value) -> Out {
    let workspace = need(args, "workspace_id")?.to_string();
    let (db, ws, gh) = (db(ctx), workspace.clone(), read_gh(ctx));
    let prs = network(ctx, None, move || ship_pr::list_prs_blocking(&db, ws, &gh)).await?;
    Ok(json!({"workspace_id": workspace, "prs": prs}))
}

async fn diff(ctx: &DaemonContext, args: &Value) -> Out {
    let workspace = need(args, "workspace_id")?.to_string();
    let number = need_u32(args, "pr_number")?;
    let (db, ws, gh) = (db(ctx), workspace.clone(), read_gh(ctx));
    let text = network(ctx, None, move || {
        ship_pr::pr_diff_core(&db, &ws, number, &gh)
    })
    .await?;
    let (diff_text, truncated) = cut_output(&text);
    Ok(json!({
        "workspace_id": workspace,
        "pr_number": number,
        "diff_text": diff_text,
        "truncated": truncated,
    }))
}

async fn checks(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let (db, gh) = (db(ctx), read_gh(ctx));
    if arg_str(args, "workspace_id").is_some() {
        let workspace = need(args, "workspace_id")?.to_string();
        let number = need_u32(args, "pr_number")?;
        let checks = network(ctx, None, move || {
            ship_pr::pr_checks_core(&db, &workspace, number, &gh)
        })
        .await?;
        return Ok(json!({"pr_number": number, "checks": checks}));
    }
    let target = session(ctx, caller, args, pin).await.map_err(|e| {
        if e.reason == "session_required" {
            invalid("`pr.checks` needs `session_id`, or `workspace_id` with `pr_number`")
        } else {
            e
        }
    })?;
    let id = target.id.clone();
    let checks = network(ctx, Some(&target.cwd), move || {
        ship_pr::poll_pr_checks_blocking(&db, id, &gh)
    })
    .await?;
    Ok(json!({"session_id": target.id, "checks": checks}))
}

fn pinned_head(pin: Option<&Value>) -> Option<String> {
    pin.and_then(|pin| pin.get("head_oid"))
        .and_then(Value::as_str)
        .filter(|oid| !oid.is_empty())
        .map(str::to_string)
}

async fn merge(ctx: &DaemonContext, args: &Value, pin: Option<&Value>) -> Out {
    let workspace = need(args, "workspace_id")?.to_string();
    let number = need_u32(args, "pr_number")?;
    let strategy = arg_str(args, "strategy").map(str::to_string);
    let repo = super::branch::workspace_repo(ctx, &workspace).await?;
    let head = pinned_head(pin);
    let (db, ws, gh) = (db(ctx), workspace.clone(), ctx.ctl.gh.clone());
    effect(Some(&repo), move || {
        ship_pr::gh_pr_merge_core_at(&db, &ws, number, strategy.as_deref(), &gh, head.as_deref())
    })
    .await?;
    Ok(json!({"workspace_id": workspace, "pr_number": number, "merged": true}))
}

async fn auto_merge(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Out {
    let target = session(ctx, caller, args, pin).await?;
    let number = need_u32(args, "pr_number")?;
    let head = pinned_head(pin);
    let (db, id, gh) = (db(ctx), target.id.clone(), ctx.ctl.gh.clone());
    effect(Some(&target.cwd), move || {
        ship_pr::enable_auto_merge_core_at(&db, &id, number, &gh, head.as_deref())
    })
    .await?;
    Ok(json!({"session_id": target.id, "pr_number": number, "auto_merge": true}))
}
