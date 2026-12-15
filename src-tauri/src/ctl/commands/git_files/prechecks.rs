use serde_json::{Value, json};

use super::plan::{active_plan, fingerprint, pending_decision};
use super::util::{confine_path, relative_to};
use crate::commands::workspaces_sessions as sessions;
use crate::ctl::CtlError;
use crate::ctl::commands::blocking::{Pool, run_read};
use crate::ctl::commands::common::{detail, require_window, session_row};
use crate::ctl::commands::resolve::{ResolvedSession, resolve_session};
use crate::ctl::commands::session::check_spawn;
use crate::ctl::confine::Mode;
use crate::ctl::host::DetailLine;
use crate::ctl::precheck::PrecheckOutcome;
use crate::ctl::registry::Precheck;
use crate::ctl::spawn_guard::SpawnKind;
use crate::mcp::{CallerInfo, DaemonContext};

pub async fn run(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    check: Precheck,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    match check {
        Precheck::FrontendReady => frontend_ready(ctx, caller, args).await,
        Precheck::ResolveSession => resolve(ctx, caller, args).await,
        Precheck::ResolvePath => resolve_path(ctx, caller, args).await,
        Precheck::PlanTarget => plan_target(ctx, caller, args).await,
        Precheck::PlanReview => plan_review(ctx, caller, args).await,
        Precheck::Cleanup => cleanup(ctx, caller, args).await,
        Precheck::GhAvailable => gh_available(ctx, caller, args).await,
        _ => Ok(PrecheckOutcome::default()),
    }
}

fn session_scoped(caller: &CallerInfo, args: &Value) -> bool {
    args.get("session_id").is_some()
        || (args.get("workspace_id").is_none() && caller.session.is_some())
}

fn pin_of(target: &ResolvedSession) -> Value {
    json!({
        "session_id": target.id,
        "cwd": target.cwd,
        "worktree_branch": target.worktree_branch,
    })
}

async fn target_lines(
    ctx: &DaemonContext,
    target: &ResolvedSession,
) -> Result<Vec<DetailLine>, CtlError> {
    let row = session_row(ctx, &target.id)?;
    let branch = match target.worktree_branch.clone() {
        Some(branch) => branch,
        None => {
            let cwd = target.cwd.clone();
            run_read(&ctx.ctl.pools, Pool::Local, Some(&target.cwd), move || {
                crate::worktree::current_branch(&cwd).map_err(|e| e.to_string())
            })
            .await
            .unwrap_or_else(|_| "unknown".to_string())
        }
    };
    Ok(vec![
        detail("Session", &format!("{} ({})", row.name, row.id)),
        detail("Branch", &branch),
    ])
}

async fn resolved(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<(ResolvedSession, Vec<DetailLine>), CtlError> {
    let target = resolve_session(ctx, caller, args)?;
    let lines = target_lines(ctx, &target).await?;
    Ok((target, lines))
}

fn outcome(target: &ResolvedSession, details: Vec<DetailLine>) -> PrecheckOutcome {
    PrecheckOutcome {
        details,
        pin_session: Some(target.id.clone()),
        pin: Some(pin_of(target)),
        ..Default::default()
    }
}

async fn resolve(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    if !session_scoped(caller, args) {
        return Ok(PrecheckOutcome::default());
    }
    let (target, details) = resolved(ctx, caller, args).await?;
    Ok(outcome(&target, details))
}

async fn resolve_path(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    let (target, mut details) = resolved(ctx, caller, args).await?;
    let path = ["file_path", "path"]
        .iter()
        .find_map(|key| args.get(*key).and_then(Value::as_str));
    if let Some(path) = path {
        let writes = args.get("content").is_some() || args.get("merged").is_some();
        let mode = if writes { Mode::Write } else { Mode::Read };
        let confined = confine_path(ctx, &target.cwd, path, mode)?;
        details.push(detail("Path", &relative_to(&target.cwd, &confined)));
        if let Some(text) = args
            .get("content")
            .or_else(|| args.get("merged"))
            .and_then(Value::as_str)
        {
            details.push(detail("Bytes", &text.len().to_string()));
        }
    }
    Ok(outcome(&target, details))
}

async fn frontend_ready(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    require_window(ctx)?;
    let workspace = args
        .get("workspace_id")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let repo = super::branch::workspace_repo(ctx, workspace)?;
    check_spawn(ctx, caller, workspace, &repo, SpawnKind::Create).await?;
    let branch = args
        .get("branch")
        .and_then(Value::as_str)
        .unwrap_or_default();
    Ok(PrecheckOutcome {
        details: vec![detail("Workspace", workspace), detail("Branch", branch)],
        ..Default::default()
    })
}

async fn gh_available(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    let outcome_ = if session_scoped(caller, args) {
        let (target, details) = resolved(ctx, caller, args).await?;
        outcome(&target, details)
    } else {
        PrecheckOutcome::default()
    };
    if !ctx.ctl.gh.resolves() {
        return Err(CtlError::new(
            "gh_unavailable",
            "the GitHub CLI (`gh`) is not installed",
        ));
    }
    Ok(outcome_)
}

fn first_heading(content: &str) -> String {
    content
        .lines()
        .find(|line| line.starts_with('#'))
        .or_else(|| content.lines().find(|line| !line.trim().is_empty()))
        .unwrap_or_default()
        .to_string()
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

async fn plan_target(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    let (target, mut details) = resolved(ctx, caller, args).await?;
    let active = active_plan(ctx, &target.id)
        .ok_or_else(|| CtlError::new("no_plan", "this session has no plan to save into"))?;
    details.push(detail(
        "Plan",
        &format!("{} ({} plan)", file_name(&active.path), active.slot),
    ));
    let mut out = outcome(&target, details);
    out.pin = Some(json!({"slot": active.slot, "path": active.path}));
    Ok(out)
}

fn applies_to_claude(ctx: &DaemonContext, session_id: &str) -> Result<(), CtlError> {
    let agent = match ctx.agents.resolve(session_id) {
        Some(agent) => agent.as_str().to_string(),
        None => session_row(ctx, session_id)?.agent_id,
    };
    if agent == "claude-code" {
        return Ok(());
    }
    Err(CtlError::new(
        "not_applicable",
        "only Claude Code sessions have a plan review",
    ))
}

async fn plan_review(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    let (target, mut details) = resolved(ctx, caller, args).await?;
    applies_to_claude(ctx, &target.id)?;
    let decision = pending_decision(ctx, &target.id).ok_or_else(|| {
        CtlError::new(
            "no_pending_review",
            "no plan review is waiting for a decision",
        )
    })?;
    let rejecting = args.get("feedback").is_some();
    let active = active_plan(ctx, &target.id);
    if !rejecting && active.is_none() {
        return Err(CtlError::new(
            "plan_unknown",
            "the plan under review could not be found, so it cannot be approved",
        ));
    }
    let mut pin = json!({"decision_path": decision, "plan_path": null, "sha256": ""});
    if let Some(plan) = &active {
        let sha = fingerprint(&plan.content);
        details.push(detail("Plan file", &file_name(&plan.path)));
        details.push(detail("Plan heading", &first_heading(&plan.content)));
        details.push(detail("Plan fingerprint", &sha[..8]));
        pin = json!({"decision_path": decision, "plan_path": plan.path, "sha256": sha});
    }
    let mut out = outcome(&target, details);
    out.pin = Some(pin);
    Ok(out)
}

async fn cleanup(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    require_window(ctx)?;
    let id = args
        .get("session_id")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if caller.session.as_deref() == Some(id) {
        return Err(CtlError::new(
            "self_target",
            "a session cannot clean itself up; ask another session or the user",
        ));
    }
    let row = session_row(ctx, id)?;
    let (db, sid) = (ctx.db.clone(), id.to_string());
    let guard_db = db.clone();
    let guard_id = sid.clone();
    run_read(&ctx.ctl.pools, Pool::Local, None, move || {
        let db = guard_db.lock().map_err(|e| e.to_string())?;
        sessions::refuse_last_root_session(&db, &guard_id)
    })
    .await?;
    let preview = run_read(
        &ctx.ctl.pools,
        Pool::Local,
        row.worktree_path.as_deref(),
        move || sessions::cleanup_preview_core(&db, &sid),
    )
    .await?;
    let mut details = vec![detail("Session", &format!("{} ({})", row.name, row.id))];
    if let Some(branch) = &preview.branch {
        details.push(detail("Branch", branch));
    }
    details.push(detail(
        "Not merged",
        &format!(
            "{} commits not in {}",
            preview.commits_not_in_target, preview.target
        ),
    ));
    details.push(detail(
        "Worktree",
        &format!(
            "uncommitted changes: {}",
            if preview.dirty { "yes" } else { "no" }
        ),
    ));
    Ok(PrecheckOutcome {
        details,
        ..Default::default()
    })
}
