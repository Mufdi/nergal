use serde_json::{Value, json};

use super::linear_common::{announce, issue_id_of, unknown_issue};
use crate::ctl::CtlError;
use crate::ctl::commands::git_files::util::{
    Out, db_effect, db_read, effect, need, session_row_pooled,
};
use crate::ctl::commands::resolve::session_id_of;
use crate::ctl::commands::{session, session_ops};
use crate::ctl::precheck::{self, PrecheckOutcome};
use crate::linear::integration;
use crate::mcp::{CallerInfo, DaemonContext};

const SEND_BLOCK_MAX: usize = 16_000;

pub(super) async fn run(
    name: &str,
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    confirmed: bool,
) -> Option<Out> {
    Some(match name {
        "linear.bind" => bind(ctx, caller, args).await,
        "linear.unbind" => unbind(ctx, caller, args).await,
        "linear.pin" => pin(ctx, caller, args, true).await,
        "linear.unpin" => pin(ctx, caller, args, false).await,
        "linear.compose-prompt" => compose_prompt(ctx, args).await,
        "linear.reinject" => reinject(ctx, caller, args).await,
        "linear.send-issue" => send_issue(ctx, caller, args).await,
        "linear.spawn-worktree" => spawn_worktree(ctx, caller, args, confirmed).await,
        _ => return None,
    })
}

async fn composed(ctx: &DaemonContext, issue_id: &str) -> Result<String, CtlError> {
    let wanted = issue_id.to_string();
    db_read(ctx, move |db| {
        integration::compose_issue_markdown(db.conn(), &wanted)
    })
    .await?
    .map(|block| crate::pty::sanitize_for_pty(&block))
    .ok_or_else(|| unknown_issue(issue_id))
}

async fn known_session(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<String, CtlError> {
    let id = session_id_of(caller, args)?;
    session_row_pooled(ctx, &id).await?;
    Ok(id)
}

async fn bind(ctx: &DaemonContext, caller: &CallerInfo, args: &Value) -> Out {
    let session_id = known_session(ctx, caller, args).await?;
    let issue_id = issue_id_of(ctx, args, "issue").await?;
    let (session, issue) = (session_id.clone(), issue_id.clone());
    db_effect(ctx, move |db| {
        db.set_active_linear_issue(&session, Some(&issue))
    })
    .await?;
    announce(ctx, Some(&session_id));
    Ok(json!({"session_id": session_id, "issue_id": issue_id}))
}

async fn unbind(ctx: &DaemonContext, caller: &CallerInfo, args: &Value) -> Out {
    let session_id = known_session(ctx, caller, args).await?;
    let named = match args.get("issue").and_then(Value::as_str) {
        Some(_) => Some(issue_id_of(ctx, args, "issue").await?),
        None => None,
    };
    let session = session_id.clone();
    let cleared = db_effect(ctx, move |db| {
        let bound = db
            .find_session(&session)?
            .and_then(|row| row.active_linear_issue_id);
        if named.is_some() && named != bound {
            return Ok(None);
        }
        db.set_active_linear_issue(&session, None)?;
        Ok(Some(bound))
    })
    .await?;
    let Some(previous) = cleared else {
        return Err(CtlError::new(
            "session_not_bound",
            "that session is not bound to this issue",
        ));
    };
    announce(ctx, Some(&session_id));
    Ok(json!({"session_id": session_id, "unbound_issue_id": previous}))
}

async fn pin(ctx: &DaemonContext, caller: &CallerInfo, args: &Value, pinned: bool) -> Out {
    let session_id = known_session(ctx, caller, args).await?;
    let issue_id = issue_id_of(ctx, args, "issue").await?;
    let (session, issue) = (session_id.clone(), issue_id);
    let now = db_effect(ctx, move |db| {
        if pinned {
            db.add_pinned_linear_issue(&session, &issue)?;
        } else {
            db.remove_pinned_linear_issue(&session, &issue)?;
        }
        db.get_pinned_linear_issues(&session)
    })
    .await?;
    announce(ctx, Some(&session_id));
    Ok(json!({"session_id": session_id, "pinned_issue_ids": now}))
}

async fn compose_prompt(ctx: &DaemonContext, args: &Value) -> Out {
    let issue_id = issue_id_of(ctx, args, "issue").await?;
    let block = composed(ctx, &issue_id).await?;
    Ok(json!({"issue_id": issue_id, "prompt": block}))
}

async fn reinject(ctx: &DaemonContext, caller: &CallerInfo, args: &Value) -> Out {
    let session_id = known_session(ctx, caller, args).await?;
    let issue_id = issue_id_of(ctx, args, "issue").await?;
    let block = composed(ctx, &issue_id).await?;
    let (pty, target) = (ctx.ctl.ports.pty.clone(), session_id.clone());
    effect(None, move || pty.paste(&target, &block, false)).await?;
    Ok(json!({"session_id": session_id, "issue_id": issue_id, "submitted": false}))
}

async fn send_args(ctx: &DaemonContext, args: &Value) -> Result<(String, Value), CtlError> {
    let issue_id = issue_id_of(ctx, args, "issue").await?;
    let block = composed(ctx, &issue_id).await?;
    if block.chars().count() > SEND_BLOCK_MAX {
        return Err(CtlError::new(
            "invalid_args",
            format!("the composed issue is longer than {SEND_BLOCK_MAX} characters"),
        )
        .with_hint(
            "send a shorter excerpt with `session.send`, or open the issue in the target session",
        ));
    }
    let session_id = need(args, "session_id")?;
    Ok((issue_id, json!({"session_id": session_id, "text": block})))
}

pub(super) async fn precheck_send(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    let (_, forwarded) = send_args(ctx, args).await?;
    precheck::send_target_judging(ctx, caller, &forwarded, false).await
}

async fn send_issue(ctx: &DaemonContext, caller: &CallerInfo, args: &Value) -> Out {
    let (issue_id, forwarded) = send_args(ctx, args).await?;
    let mut sent = session_ops::send(ctx, caller, &forwarded).await?;
    sent["issue_id"] = json!(issue_id);
    Ok(sent)
}

async fn spawn_args(ctx: &DaemonContext, args: &Value) -> Result<(String, Value), CtlError> {
    let issue_id = issue_id_of(ctx, args, "issue").await?;
    let block = composed(ctx, &issue_id).await?;
    let mut forwarded = args.clone();
    if let Some(map) = forwarded.as_object_mut() {
        map.remove("issue");
        map.insert("prompt".into(), json!(block));
    }
    Ok((issue_id, forwarded))
}

pub(super) async fn precheck_spawn(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    let (_, forwarded) = spawn_args(ctx, args).await?;
    precheck::create_worktree_judging(ctx, caller, &forwarded, false).await
}

async fn spawn_worktree(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    confirmed: bool,
) -> Out {
    let (issue_id, forwarded) = spawn_args(ctx, args).await?;
    let mut made = session::create_worktree_confirmed(ctx, caller, &forwarded, confirmed).await?;
    let new_session = made
        .get("session_id")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| CtlError::new("internal", "the new session has no id"))?;
    let (session_id, bound) = (new_session.clone(), issue_id.clone());
    db_effect(ctx, move |db| {
        db.set_active_linear_issue(&session_id, Some(&bound))
    })
    .await?;
    announce(ctx, Some(&new_session));
    made["issue_id"] = json!(issue_id);
    Ok(made)
}
