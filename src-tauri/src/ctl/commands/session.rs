use std::collections::HashSet;
use std::time::Instant;

use serde_json::{Value, json};

use crate::ctl::CtlError;
use crate::ctl::auto_approve::activate_placed;
use crate::ctl::host::{Activation, ActivationKind, CtlHost, DeferredActivation};
use crate::ctl::registry::launch_option;
use crate::ctl::spawn_guard::{AutoDenied, SpawnKind, SpawnLimit, SpawnRequest, SpawnTicket};
use crate::db::SharedDb;
use crate::mcp::worktree_sessions::{PendingWorktreeRequest, RequestKind};
use crate::mcp::{CallerInfo, DaemonContext};

use super::common::{FRONTEND_WAIT, failed, refuse_pending_session, required_str};

pub(super) fn placement(args: &Value) -> &str {
    args.get("placement")
        .and_then(Value::as_str)
        .unwrap_or("focused")
}

pub(super) async fn open_tabs(host: &dyn CtlHost) -> Option<HashSet<String>> {
    if !host.frontend_ready() {
        return None;
    }
    let answer = host
        .frontend_call("session.tabs", json!({}), FRONTEND_WAIT)
        .await
        .ok()?;
    let ids = answer.get("session_ids")?.as_array()?;
    Some(
        ids.iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
    )
}

pub async fn list(ctx: &DaemonContext, args: &Value) -> Result<Value, CtlError> {
    let workspaces = ctx.with_db(|db| db.get_workspaces()).map_err(failed)?;
    let filter = args.get("workspace_id").and_then(Value::as_str);
    let live = ctx.agents.live_session_ids();
    let tabs = open_tabs(&*ctx.ctl.host).await;
    let sessions: Vec<Value> = workspaces
        .iter()
        .filter(|workspace| filter.is_none_or(|id| workspace.id == id))
        .flat_map(|workspace| &workspace.sessions)
        .map(|session| {
            json!({
                "id": session.id,
                "name": session.name,
                "workspace_id": session.workspace_id,
                "agent": session.agent_id,
                "worktree_path": session.worktree_path,
                "is_live": live.contains(&session.id),
                "is_open": tabs.as_ref().map(|open| open.contains(&session.id)),
            })
        })
        .collect();
    Ok(Value::Array(sessions))
}

pub(super) fn limit_error(limit: SpawnLimit) -> CtlError {
    match limit {
        SpawnLimit::WorktreeCap => CtlError::new(
            "worktree_limit",
            "this workspace is at its worktree cap",
        )
        .with_hint("close or delete a worktree session, or raise agent_spawned_worktrees.soft_worktree_cap (0 removes the cap)"),
        SpawnLimit::LowDisk => {
            CtlError::new("worktree_limit", "less than 2 GiB of disk space is free")
        }
        SpawnLimit::Rate => CtlError::new(
            "rate_limited",
            "too many worktree requests from this caller; wait a minute",
        ),
        SpawnLimit::CountUnavailable => CtlError::new(
            "failed",
            "the git worktrees of this workspace could not be read",
        ),
    }
}

pub struct SpawnInputs {
    pub free_disk: u64,
    pub worktree_count: Option<usize>,
    pub soft_cap: u32,
}

pub async fn spawn_inputs(ctx: &DaemonContext, repo: &std::path::Path) -> SpawnInputs {
    SpawnInputs {
        free_disk: (ctx.ctl.free_disk)(repo),
        worktree_count: ctx.ctl.host.worktree_count(repo.to_path_buf()).await,
        soft_cap: ctx
            .ctl
            .config
            .load_read_only()
            .agent_spawned_worktrees
            .soft_worktree_cap,
    }
}

struct Target {
    workspace_id: String,
    repo_path: std::path::PathBuf,
}

fn resolve_target(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<Target, CtlError> {
    let own_workspace = |session_id: &str| -> Result<Option<String>, CtlError> {
        Ok(ctx
            .with_db(|db| db.find_session(session_id))
            .map_err(failed)?
            .map(|session| session.workspace_id))
    };
    let workspace_id = if let Some(id) = args.get("workspace_id").and_then(Value::as_str) {
        id.to_string()
    } else if let Some(session_id) = args.get("session_id").and_then(Value::as_str) {
        own_workspace(session_id)?
            .ok_or_else(|| CtlError::new("invalid_args", "no session with that `session_id`"))?
    } else if let Some(session_id) = caller.session.as_deref() {
        own_workspace(session_id)?
            .ok_or_else(|| CtlError::new("invalid_args", "pass `workspace_id` or `session_id`"))?
    } else {
        return Err(CtlError::new(
            "invalid_args",
            "pass `workspace_id` or `session_id`: an outside caller has no workspace of its own",
        ));
    };
    let repo_path = ctx
        .with_db(|db| db.workspace_repo_path(&workspace_id))
        .map_err(failed)?
        .filter(|path| crate::worktree::is_git_repo(path))
        .ok_or_else(|| {
            CtlError::new(
                "invalid_workspace",
                "no workspace with that id, or it is not a git repository",
            )
        })?;
    Ok(Target {
        workspace_id,
        repo_path,
    })
}

pub(crate) fn launch_options_from(
    args: &Value,
) -> Result<Option<crate::models::LaunchOptions>, CtlError> {
    let mut options = serde_json::Map::new();
    for name in [
        "permission_preset",
        "startup_command",
        "allow_skip_in_cycle",
    ] {
        if let Some(value) = launch_option(args, name) {
            options.insert(name.to_string(), value.clone());
        }
    }
    if options.is_empty() {
        return Ok(None);
    }
    serde_json::from_value(Value::Object(options))
        .map(Some)
        .map_err(|e| CtlError::new("invalid_args", format!("launch_options: {e}")))
}

fn auto_cap_error() -> CtlError {
    CtlError::new(
        "rate_limited",
        "too many sessions started by agents without a dialog are still open",
    )
    .with_hint("close some of them, or ask the user to confirm the call in a dialog")
}

async fn spawn_request_inputs(
    ctx: &DaemonContext,
    repo: &std::path::Path,
    kind: SpawnKind,
) -> SpawnInputs {
    if kind == SpawnKind::Create {
        return spawn_inputs(ctx, repo).await;
    }
    SpawnInputs {
        free_disk: 0,
        worktree_count: None,
        soft_cap: 0,
    }
}

/// The limits that must pass before any dialog, so a call that cannot succeed never asks.
pub(crate) async fn check_spawn(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    workspace_id: &str,
    repo: &std::path::Path,
    kind: SpawnKind,
) -> Result<(), CtlError> {
    let inputs = spawn_request_inputs(ctx, repo, kind).await;
    ctx.ctl
        .spawn_guard
        .check(&SpawnRequest {
            caller_key: &caller.key(),
            workspace_id,
            kind,
            free_disk: inputs.free_disk,
            worktree_count: inputs.worktree_count,
            soft_cap: inputs.soft_cap,
            now: Instant::now(),
        })
        .map_err(limit_error)
}

/// A call the user confirmed in a dialog takes a plain ticket; any other call shares the
/// global budget of sessions started without a human, so a chain of agents cannot fan out.
pub(crate) async fn acquire_ticket(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    workspace_id: &str,
    repo: &std::path::Path,
    kind: SpawnKind,
    confirmed: bool,
) -> Result<SpawnTicket, CtlError> {
    let inputs = spawn_request_inputs(ctx, repo, kind).await;
    let key = caller.key();
    let request = SpawnRequest {
        caller_key: &key,
        workspace_id,
        kind,
        free_disk: inputs.free_disk,
        worktree_count: inputs.worktree_count,
        soft_cap: inputs.soft_cap,
        now: Instant::now(),
    };
    if confirmed {
        return ctx
            .ctl
            .spawn_guard
            .try_acquire(&request)
            .map_err(limit_error);
    }
    let live = ctx.agents.live_session_ids();
    ctx.ctl
        .spawn_guard
        .try_acquire_auto(&request, &|id| live.contains(id))
        .map_err(|denied| match denied {
            AutoDenied::Limit(limit) => limit_error(limit),
            AutoDenied::Cap => auto_cap_error(),
        })
}

fn build_request(
    caller: &CallerInfo,
    args: &Value,
    target: &Target,
) -> Result<PendingWorktreeRequest, CtlError> {
    let prompt = args
        .get("prompt")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|prompt| !prompt.is_empty())
        .ok_or_else(|| CtlError::new("invalid_args", "`prompt` must not be blank"))?;
    let agent = args.get("agent").and_then(Value::as_str);
    if let Some(agent) = agent
        && crate::agents::AgentId::new(agent).is_err()
    {
        return Err(CtlError::new(
            "invalid_args",
            format!("unknown agent: {agent}"),
        ));
    }

    let launch_options = launch_options_from(args)?;
    let permission_preset = launch_options
        .as_ref()
        .and_then(|lo| serde_json::to_value(lo.permission_preset).ok())
        .and_then(|v| v.as_str().map(str::to_string));
    let startup_command = launch_options
        .as_ref()
        .and_then(|lo| lo.startup_command.clone())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let allow_skip_in_cycle = launch_options
        .as_ref()
        .is_some_and(|lo| lo.allow_skip_in_cycle);

    Ok(PendingWorktreeRequest {
        settings_cwd: None,
        id: uuid::Uuid::new_v4().to_string(),
        kind: RequestKind::Create,
        requesting_session: caller.key(),
        workspace_id: target.workspace_id.clone(),
        repo_path: target.repo_path.clone(),
        branch_name: args
            .get("branch_name")
            .and_then(Value::as_str)
            .map(str::to_string),
        prompt: prompt.to_string(),
        agent: agent.map(str::to_string),
        permission_preset,
        startup_command,
        allow_skip_in_cycle,
        launch_options,
        created_at: crate::ctl::auto_approve::now_ms().unsigned_abs() / 1000,
        timeout_secs: 0,
    })
}

pub fn target_repo(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Option<std::path::PathBuf> {
    resolve_target(ctx, caller, args)
        .ok()
        .map(|target| target.repo_path)
}

pub async fn check_create(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<(), CtlError> {
    let Ok(target) = resolve_target(ctx, caller, args) else {
        // The executor reports the precise reason; a bad target is not a limit.
        return Ok(());
    };
    check_spawn(
        ctx,
        caller,
        &target.workspace_id,
        &target.repo_path,
        SpawnKind::Create,
    )
    .await
}

pub async fn create_worktree(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<Value, CtlError> {
    create_worktree_confirmed(ctx, caller, args, false).await
}

pub async fn create_worktree_confirmed(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    confirmed: bool,
) -> Result<Value, CtlError> {
    let target = resolve_target(ctx, caller, args)?;
    let request = build_request(caller, args, &target)?;

    let ticket = acquire_ticket(
        ctx,
        caller,
        &target.workspace_id,
        &target.repo_path,
        SpawnKind::Create,
        confirmed,
    )
    .await?;
    let built = ctx.ctl.host.build_worktree(request).await;
    let session = match built {
        Ok(session) => {
            ticket.register_session(&session.id);
            session
        }
        Err(reason) => return Err(failed(reason)),
    };
    drop(ticket);

    let activation = activate_placed(
        &*ctx.ctl.host,
        &session,
        ActivationKind::Create,
        placement(args),
    )
    .await;
    let opened = activation == Activation::Opened;
    Ok(json!({
        "session_id": session.id,
        "name": session.name,
        "workspace_id": session.workspace_id,
        "worktree_path": session.worktree_path,
        "opened": opened,
        "activation": if opened { "opened" } else { "deferred" },
    }))
}

fn known_session(ctx: &DaemonContext, session_id: &str) -> Result<(), CtlError> {
    match ctx
        .with_db(|db| db.find_session(session_id))
        .map_err(failed)?
    {
        Some(_) => Ok(()),
        None => Err(CtlError::new(
            "unknown_session",
            format!("no session with id `{session_id}`"),
        )),
    }
}

pub async fn open(ctx: &DaemonContext, args: &Value) -> Result<Value, CtlError> {
    let session_id = required_str(args, "session_id")?;
    known_session(ctx, session_id)?;
    refuse_pending_session(ctx, session_id).await?;
    let host = &*ctx.ctl.host;
    if !host.frontend_ready() {
        return Err(CtlError::new(
            "frontend_unavailable",
            "the Nergal window is not ready",
        ));
    }
    if let Some(deferred) = host.take_deferred(session_id) {
        let call = json!({
            "session": deferred.session,
            "kind": deferred.kind,
            "placement": placement(args),
        });
        return match host
            .frontend_call("session.activate-new", call, FRONTEND_WAIT)
            .await
        {
            Ok(_) => Ok(json!({ "session_id": session_id })),
            Err(e) => {
                host.defer_activation(deferred);
                Err(e)
            }
        };
    }
    host.frontend_call(
        "session.open",
        json!({ "session_id": session_id, "placement": placement(args) }),
        FRONTEND_WAIT,
    )
    .await?;
    Ok(json!({ "session_id": session_id }))
}

pub async fn close(ctx: &DaemonContext, args: &Value) -> Result<Value, CtlError> {
    let session_id = required_str(args, "session_id")?;
    known_session(ctx, session_id)?;
    let host = &*ctx.ctl.host;
    let answer = host
        .frontend_call("session.tabs", json!({}), FRONTEND_WAIT)
        .await?;
    let has_tab = answer
        .get("session_ids")
        .and_then(Value::as_array)
        .is_some_and(|ids| ids.iter().any(|id| id.as_str() == Some(session_id)));
    if !has_tab {
        return Err(CtlError::new(
            "not_open",
            format!("session `{session_id}` has no tab"),
        ));
    }
    host.frontend_call(
        "session.close",
        json!({ "session_id": session_id }),
        FRONTEND_WAIT,
    )
    .await?;
    Ok(json!({ "session_id": session_id }))
}

pub async fn replay_deferred(host: &dyn CtlHost, db: &SharedDb) {
    if !host.frontend_ready() {
        return;
    }
    for entry in host.drain_deferred() {
        let exists = db
            .lock()
            .ok()
            .and_then(|guard| guard.find_session(&entry.session.id).ok().flatten())
            .is_some();
        if !exists {
            continue;
        }
        let call = json!({
            "session": entry.session,
            "kind": entry.kind,
            "placement": "focused",
        });
        let requeue = DeferredActivation {
            session: entry.session.clone(),
            kind: entry.kind,
        };
        if host
            .frontend_call_replay("session.activate-new", call, FRONTEND_WAIT)
            .await
            .is_err()
        {
            host.defer_activation(requeue);
        }
    }
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "session_disk_tests.rs"]
mod disk_tests;

#[cfg(test)]
#[path = "session_commands_tests.rs"]
mod commands_tests;

#[cfg(test)]
#[path = "session_send_tests.rs"]
mod send_tests;

#[cfg(test)]
#[path = "session_resume_tests.rs"]
mod resume_tests;
