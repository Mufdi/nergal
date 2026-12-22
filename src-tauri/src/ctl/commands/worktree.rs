use serde_json::{Value, json};

use super::common::{failed, required_str};
use super::session::{acquire_ticket, check_spawn, placement};
use crate::ctl::CtlError;
use crate::ctl::auto_approve::activate_placed;
use crate::ctl::host::{Activation, ActivationKind};
use crate::ctl::spawn_guard::SpawnKind;
use crate::mcp::worktree_sessions::{
    ApproveEdits, NO_LONGER_PENDING, PendingWorktreeRequest, RequestKind,
    list_worktree_requests_core,
};
use crate::mcp::{CallerInfo, DaemonContext};

pub fn list(ctx: &DaemonContext) -> Result<Value, CtlError> {
    let soft_cap = ctx
        .ctl
        .config
        .load_read_only()
        .agent_spawned_worktrees
        .soft_worktree_cap;
    serde_json::to_value(list_worktree_requests_core(&ctx.worktree_gate, soft_cap)).map_err(failed)
}

fn unknown_request(request_id: &str) -> CtlError {
    CtlError::new(
        "unknown_request",
        format!("no pending worktree request `{request_id}`"),
    )
    .with_hint("run `worktree.list` to see the pending requests")
}

fn pending_request(
    ctx: &DaemonContext,
    request_id: &str,
) -> Result<PendingWorktreeRequest, CtlError> {
    ctx.worktree_gate
        .list_pending()
        .into_iter()
        .find(|request| request.id == request_id)
        .ok_or_else(|| unknown_request(request_id))
}

pub fn spawn_kind(request: &PendingWorktreeRequest) -> SpawnKind {
    match request.kind {
        RequestKind::Create => SpawnKind::Create,
        RequestKind::Resume { .. } => SpawnKind::Resume,
    }
}

pub async fn plan_approve(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PendingWorktreeRequest, CtlError> {
    super::session_ops::within_text_max(args, "prompt")?;
    let request = pending_request(ctx, required_str(args, "request_id")?)?;
    if request.requesting_session == caller.key() {
        return Err(
            CtlError::new("self_approval", "a session cannot approve its own request")
                .with_hint("another session, or the user, has to approve it"),
        );
    }
    check_spawn(
        ctx,
        caller,
        &request.workspace_id,
        &request.repo_path,
        spawn_kind(&request),
    )
    .await?;
    Ok(request)
}

fn edit(args: &Value, name: &str) -> Option<String> {
    args.get(name).and_then(Value::as_str).map(str::to_string)
}

pub async fn approve(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    confirmed: bool,
) -> Result<Value, CtlError> {
    let request = plan_approve(ctx, caller, args).await?;
    let ticket = acquire_ticket(
        ctx,
        caller,
        &request.workspace_id,
        &request.repo_path,
        spawn_kind(&request),
        confirmed,
    )
    .await?;
    let edits = ApproveEdits {
        prompt: edit(args, "prompt"),
        branch: edit(args, "branch"),
        preset: edit(args, "preset"),
        agent: edit(args, "agent"),
    };
    let session = ctx
        .ctl
        .host
        .approve_request_gated(&request.id, edits, Some(ticket))
        .await
        .map_err(|reason| {
            if reason == NO_LONGER_PENDING {
                unknown_request(&request.id)
            } else {
                failed(reason)
            }
        })?;
    let (kind, label) = match request.kind {
        RequestKind::Create => (ActivationKind::Create, "create"),
        RequestKind::Resume { .. } => (ActivationKind::Resume, "resume"),
    };
    let activation = activate_placed(&*ctx.ctl.host, &session, kind, placement(args)).await;
    let opened = activation == Activation::Opened;
    Ok(json!({
        "session_id": session.id,
        "name": session.name,
        "workspace_id": session.workspace_id,
        "kind": label,
        "opened": opened,
        "activation": if opened { "opened" } else { "deferred" },
    }))
}

pub fn deny(ctx: &DaemonContext, caller: &CallerInfo, args: &Value) -> Result<Value, CtlError> {
    let request = pending_request(ctx, required_str(args, "request_id")?)?;
    ctx.ctl
        .host
        .deny_request(&request.id, &caller.label)
        .map_err(|reason| {
            if reason == NO_LONGER_PENDING {
                unknown_request(&request.id)
            } else {
                failed(reason)
            }
        })?;
    if caller.session.as_deref() != Some(request.requesting_session.as_str()) {
        ctx.ctl.host.emit(
            "ctl:notice",
            json!({
                "kind": "worktree_denied",
                "caller_label": crate::ctl::redact::bounded_label(&caller.label),
                "request_id": request.id,
                "requester": request.requesting_session,
            }),
        );
    }
    Ok(json!({"request_id": request.id, "denied": true}))
}

#[cfg(test)]
#[path = "worktree_tests.rs"]
mod tests;
