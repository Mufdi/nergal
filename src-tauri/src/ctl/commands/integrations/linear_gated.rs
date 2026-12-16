use serde_json::{Value, json};

use super::linear_common::{announce, api_failure, issue_id_of, state_of};
use crate::ctl::CtlError;
use crate::ctl::commands::common::{detail, failed, multiline_detail};
use crate::ctl::commands::git_files::util::{Out, db_read, need};
use crate::ctl::commands::resolve::session_id_of;
use crate::ctl::precheck::PrecheckOutcome;
use crate::linear::closure::{self, GatedRequest};
use crate::linear::writeback::CommentOutcome;
use crate::linear::{mirror, now_secs};
use crate::mcp::{CallerInfo, DaemonContext};

const COMMENT_REASON: &str = "The call posts this comment to Linear under your account, where your team reads it and Nergal cannot take it back.";

const CLOSE_OUT_REASON: &str = "The call changes the issue in Linear and closes it out for this session; a comment, when given, is posted under your account and Nergal cannot take it back.";

pub(super) async fn run(
    name: &str,
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Option<Out> {
    Some(match name {
        "linear.comment" => comment(ctx, args).await,
        "linear.close-out" => close_out(ctx, caller, args).await,
        "linear.verify-comment" => verify_comment(ctx, args).await,
        _ => return None,
    })
}

fn invalid(message: String) -> CtlError {
    CtlError::new("invalid_args", message)
}

fn landed(outcome: &CommentOutcome) -> bool {
    !matches!(outcome, CommentOutcome::Failed { .. })
}

async fn issue_label(ctx: &DaemonContext, issue_id: &str) -> String {
    let wanted = issue_id.to_string();
    db_read(ctx, move |db| {
        Ok(db
            .conn()
            .query_row(
                "SELECT identifier FROM linear_issues WHERE id = ?1",
                [&wanted],
                |row| row.get::<_, Option<String>>(0),
            )?
            .unwrap_or(wanted))
    })
    .await
    .unwrap_or_else(|_| issue_id.to_string())
}

pub(super) async fn precheck_comment(
    ctx: &DaemonContext,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    let text = need(args, "text")?;
    closure::checked_comment(text).map_err(invalid)?;
    let issue_id = issue_id_of(ctx, args, "issue").await?;
    Ok(PrecheckOutcome {
        force_destructive: Some(COMMENT_REASON),
        details: vec![
            detail("Issue", &issue_label(ctx, &issue_id).await),
            multiline_detail("Comment", text),
        ],
        ..PrecheckOutcome::default()
    })
}

async fn comment(ctx: &DaemonContext, args: &Value) -> Out {
    let issue_id = issue_id_of(ctx, args, "issue").await?;
    let sent = closure::checked_comment(need(args, "text")?).map_err(invalid)?;
    let posted_at = now_secs();
    let ports = &ctx.ctl.ports.linear;
    let done = closure::run_gated(
        GatedRequest {
            issue_id: &issue_id,
            state_id: None,
            comment: Some(sent.clone()),
            close_out: false,
            session_id: "",
        },
        &ctx.db,
        &ports.writeback(),
        &**ports,
    )
    .await
    .map_err(api_failure)?;
    if landed(&done.comment) {
        announce(ctx, None);
    }
    Ok(json!({
        "issue_id": issue_id,
        "comment": done.comment,
        "comment_sent": sent,
        "posted_at": posted_at,
    }))
}

struct ClosePlan {
    session_id: String,
    issue_id: String,
    state: Option<(String, String)>,
    comment: Option<String>,
    raw_comment: Option<String>,
}

async fn plan_close_out(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<ClosePlan, CtlError> {
    let session_id = session_id_of(caller, args)?;
    let issue_id = issue_id_of(ctx, args, "issue").await?;
    let raw = args.get("comment").and_then(Value::as_str);
    let comment = closure::optional_comment(raw).map_err(invalid)?;
    let wanted = session_id.clone();
    let session = db_read(ctx, move |db| db.find_session(&wanted))
        .await?
        .ok_or_else(|| CtlError::new("unknown_session", format!("no session `{session_id}`")))?;
    if session.active_linear_issue_id.as_deref() != Some(issue_id.as_str()) {
        return Err(CtlError::new(
            "session_not_bound",
            "that session is not bound to this issue, so there is nothing to close out",
        )
        .with_hint("bind it with `linear.bind` first"));
    }
    let state = match args.get("state").and_then(Value::as_str) {
        Some(name) => {
            let id = state_of(ctx, &issue_id, name).await?;
            Some((id, name.to_string()))
        }
        None => None,
    };
    Ok(ClosePlan {
        session_id: session.id,
        issue_id,
        state,
        raw_comment: comment
            .is_some()
            .then(|| raw.unwrap_or_default().to_string()),
        comment,
    })
}

pub(super) async fn precheck_close_out(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    let plan = plan_close_out(ctx, caller, args).await?;
    let mut details = vec![
        detail("Issue", &issue_label(ctx, &plan.issue_id).await),
        detail("Session", &plan.session_id),
    ];
    if let Some((_, name)) = &plan.state {
        details.push(detail("Move to", name));
    }
    if let Some(text) = &plan.raw_comment {
        details.push(multiline_detail("Comment", text));
    }
    Ok(PrecheckOutcome {
        force_destructive: Some(CLOSE_OUT_REASON),
        details,
        ..PrecheckOutcome::default()
    })
}

async fn close_out(ctx: &DaemonContext, caller: &CallerInfo, args: &Value) -> Out {
    let plan = plan_close_out(ctx, caller, args).await?;
    let sent = plan.comment.clone();
    let posted_at = plan.comment.as_ref().map(|_| now_secs());
    let ports = &ctx.ctl.ports.linear;
    let done = closure::run_gated(
        GatedRequest {
            issue_id: &plan.issue_id,
            state_id: plan.state.as_ref().map(|(id, _)| id.as_str()),
            comment: plan.comment,
            close_out: true,
            session_id: &plan.session_id,
        },
        &ctx.db,
        &ports.writeback(),
        &**ports,
    )
    .await
    .map_err(failed)?;
    announce(ctx, Some(&plan.session_id));
    Ok(json!({
        "issue_id": plan.issue_id,
        "session_id": plan.session_id,
        "state": done.state,
        "comment": done.comment,
        "closed_out": done.closed_out,
        "comment_sent": sent,
        "posted_at": posted_at,
    }))
}

async fn verify_comment(ctx: &DaemonContext, args: &Value) -> Out {
    let issue_id = issue_id_of(ctx, args, "issue").await?;
    let body = closure::sanitize_comment_text(need(args, "body")?);
    let posted_at = args
        .get("posted_at")
        .and_then(Value::as_i64)
        .ok_or_else(|| CtlError::new("invalid_args", "`posted_at` is required"))?;
    let author = db_read(ctx, |db| Ok(mirror::get_sync_state(db.conn())?.viewer_id)).await?;
    let found = crate::linear::writeback::verify_comment_landed(
        &*ctx.ctl.ports.linear,
        &issue_id,
        &body,
        author.as_deref(),
        posted_at,
    )
    .await
    .map_err(|error| api_failure(format!("{error:#}")))?;
    Ok(json!({"landed": found}))
}
