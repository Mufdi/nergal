use std::time::Duration;

use serde_json::{Value, json};

use super::common::{
    FRONTEND_WAIT, failed, refuse_pending_session, require_window, required_str, session_row,
};
use super::session::{acquire_ticket, launch_options_from, placement};
use crate::agents::AgentId;
use crate::ctl::CtlError;
use crate::ctl::auto_approve::activate_placed;
use crate::ctl::host::{Activation, ActivationKind, CreateSessionRequest};
use crate::ctl::redact;
use crate::ctl::spawn_guard::SpawnKind;
use crate::mcp::delivery::{self, NotReady, SettleCallback};
use crate::mcp::worktree_sessions::BuildStamp;
use crate::mcp::{CallerInfo, DaemonContext};
use crate::models::{EnvShellDef, LaunchOptions, Session, Workspace};

const NAME_MAX: usize = 200;
const SEND_TEXT_MAX: usize = 16_000;

/// The dialog shows these texts in full, so their length has to stay readable.
pub(crate) fn within_text_max(args: &Value, field: &str) -> Result<(), CtlError> {
    if args
        .get(field)
        .and_then(Value::as_str)
        .is_some_and(|text| text.chars().count() > SEND_TEXT_MAX)
    {
        return Err(CtlError::new(
            "invalid_args",
            format!("`{field}` must be at most {SEND_TEXT_MAX} characters"),
        ));
    }
    Ok(())
}
const SEARCH_RESULT_TEXT: usize = 200;
const DELIVERY_WAIT: Duration = Duration::from_secs(30);

pub struct CreatePlan {
    pub workspace: Workspace,
    pub name: String,
    pub agent: AgentId,
    pub kind: SpawnKind,
    pub launch_options: Option<LaunchOptions>,
    pub env_shells: Option<Vec<EnvShellDef>>,
    pub prompt: Option<String>,
}

pub fn parse_shells(value: &Value, field: &str) -> Result<Vec<EnvShellDef>, CtlError> {
    let shells: Vec<EnvShellDef> = serde_json::from_value(value.clone())
        .map_err(|e| CtlError::new("invalid_args", format!("{field}: {e}")))?;
    for shell in &shells {
        if shell.command.chars().count() > redact::EXECUTING_TEXT_MAX {
            return Err(CtlError::new(
                "invalid_args",
                format!(
                    "a command of `{field}` runs as code and is longer than {} characters, more than the user can review",
                    redact::EXECUTING_TEXT_MAX
                ),
            ));
        }
    }
    Ok(shells)
}

pub fn plan_create(ctx: &DaemonContext, args: &Value) -> Result<CreatePlan, CtlError> {
    let workspace_id = required_str(args, "workspace_id")?;
    let name = required_str(args, "name")?.trim().to_string();
    if name.is_empty() || name.chars().count() > NAME_MAX {
        return Err(CtlError::new(
            "invalid_args",
            format!("`name` must be 1 to {NAME_MAX} characters"),
        ));
    }
    within_text_max(args, "prompt")?;
    let workspace = super::common::workspace_row(ctx, workspace_id)?;
    let agent = crate::commands::resolve_session_agent(
        &ctx.ctl.config.load_read_only(),
        &workspace.repo_path,
        args.get("agent").and_then(Value::as_str),
        &ctx.agents,
    )
    .map_err(|e| CtlError::new("invalid_args", e))?;
    let launch_options = launch_options_from(args)?;
    let env_shells = match args.get("env_shells") {
        Some(value) => Some(parse_shells(value, "env_shells")?),
        None => None,
    };
    let prompt = args
        .get("prompt")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|prompt| !prompt.is_empty())
        .map(str::to_string);
    let kind =
        if workspace.sessions.is_empty() || !crate::worktree::is_git_repo(&workspace.repo_path) {
            SpawnKind::Resume
        } else {
            SpawnKind::Create
        };
    Ok(CreatePlan {
        workspace,
        name,
        agent,
        kind,
        launch_options,
        env_shells,
        prompt,
    })
}

pub async fn create(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    confirmed: bool,
) -> Result<Value, CtlError> {
    let plan = plan_create(ctx, args)?;
    let ticket = acquire_ticket(
        ctx,
        caller,
        &plan.workspace.id,
        &plan.workspace.repo_path,
        plan.kind,
        confirmed,
    )
    .await?;
    let built = ctx
        .ctl
        .host
        .create_session(CreateSessionRequest {
            input: crate::commands::CreateSessionInput {
                workspace_id: plan.workspace.id.clone(),
                name: plan.name,
                agent: plan.agent,
                launch_options: plan.launch_options,
                env_shells: plan.env_shells,
                stamp: BuildStamp::next(),
            },
            first_prompt: plan.prompt,
        })
        .await;
    let session = match built {
        Ok(session) => {
            ticket.register_session(&session.id);
            session
        }
        Err(reason) => return Err(failed(reason)),
    };
    drop(ticket);
    Ok(activated_result(ctx, &session, ActivationKind::Create, args).await)
}

async fn activated_result(
    ctx: &DaemonContext,
    session: &Session,
    kind: ActivationKind,
    args: &Value,
) -> Value {
    let activation = activate_placed(&*ctx.ctl.host, session, kind, placement(args)).await;
    let opened = activation == Activation::Opened;
    json!({
        "session_id": session.id,
        "name": session.name,
        "workspace_id": session.workspace_id,
        "worktree_path": session.worktree_path,
        "opened": opened,
        "activation": if opened { "opened" } else { "deferred" },
    })
}

pub async fn rename(ctx: &DaemonContext, args: &Value) -> Result<Value, CtlError> {
    let session_id = required_str(args, "session_id")?;
    let name = required_str(args, "name")?.trim().to_string();
    if name.is_empty() || name.chars().count() > NAME_MAX {
        return Err(CtlError::new(
            "invalid_args",
            format!("`name` must be 1 to {NAME_MAX} characters"),
        ));
    }
    session_row(ctx, session_id)?;
    crate::commands::rename_session_inner(&ctx.db, &*ctx.delivery, &ctx.agents, session_id, &name)
        .map_err(failed)?;
    let host = &*ctx.ctl.host;
    let shown = host.frontend_ready()
        && host
            .frontend_call(
                "ui.session-renamed",
                json!({"session_id": session_id, "name": name}),
                FRONTEND_WAIT,
            )
            .await
            .is_ok();
    Ok(json!({"session_id": session_id, "name": name, "shown": shown}))
}

pub async fn plan_delete(ctx: &DaemonContext, session_id: &str) -> Result<Session, CtlError> {
    let session = session_row(ctx, session_id)?;
    if ctx
        .with_db(|db| db.is_last_root_session(session_id))
        .map_err(failed)?
    {
        return Err(CtlError::new(
            "last_root_session",
            "the last repository-root session of a workspace cannot be deleted",
        )
        .with_hint("delete the workspace instead, or create another session first"));
    }
    require_window(ctx)?;
    refuse_pending_session(ctx, session_id).await?;
    Ok(session)
}

pub async fn delete(ctx: &DaemonContext, args: &Value) -> Result<Value, CtlError> {
    let session_id = required_str(args, "session_id")?;
    plan_delete(ctx, session_id).await?;
    ctx.ctl
        .host
        .frontend_call(
            "ui.session-delete",
            json!({"session_id": session_id}),
            FRONTEND_WAIT,
        )
        .await
}

pub async fn plan_send(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<Session, CtlError> {
    let session_id = required_str(args, "session_id")?;
    let text = required_str(args, "text")?;
    if text.trim().is_empty() || text.chars().count() > SEND_TEXT_MAX {
        return Err(CtlError::new(
            "invalid_args",
            format!("`text` must be 1 to {SEND_TEXT_MAX} characters"),
        ));
    }
    let session = session_row(ctx, session_id)?;
    if caller.session.as_deref() == Some(session_id) {
        return Err(CtlError::new(
            "self_send",
            "a session cannot send a prompt to itself",
        ));
    }
    refuse_pending_session(ctx, session_id).await?;
    if !ctx.agents.is_live(session_id) {
        return Err(
            CtlError::new("not_live", "that session has no live terminal")
                .with_hint("run `session.resume` to revive it first"),
        );
    }
    Ok(session)
}

pub(crate) fn not_ready(reason: NotReady) -> CtlError {
    CtlError::new(
        "not_ready",
        format!("the agent is not ready for input: {}", reason.as_str()),
    )
    .with_hint("nothing was queued; retry when the agent is idle")
}

pub async fn send(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<Value, CtlError> {
    let session = plan_send(ctx, caller, args).await?;
    let text = required_str(args, "text")?;
    let delivery = &*ctx.delivery;
    if let Some(reason) = delivery.not_ready_reason(&session.id) {
        return Err(not_ready(reason));
    }
    let Some(owner) = delivery.ready_for_wake(&session.id) else {
        return Err(not_ready(NotReady::WrongGroup));
    };
    if !delivery.draft_clean(&session.id) {
        return Err(not_ready(NotReady::DraftDirty));
    }
    if !delivery::try_mark_in_flight(&session.id) {
        return Err(not_ready(NotReady::InFlight));
    }
    let (settled, outcome) = tokio::sync::oneshot::channel::<bool>();
    let released = session.id.clone();
    let on_settled: SettleCallback = Box::new(move |ok| {
        delivery::clear_in_flight(&released);
        let _ = settled.send(ok);
    });
    if let Err(e) = delivery::wake_with_hold(
        delivery,
        &session.id,
        &owner,
        &delivery::sanitize_for_pty(text),
        on_settled,
    ) {
        delivery::clear_in_flight(&session.id);
        return Err(CtlError::new(
            "delivery_failed",
            format!("the text could not be pasted: {e:#}"),
        ));
    }
    match tokio::time::timeout(DELIVERY_WAIT, outcome).await {
        Ok(Ok(true)) => Ok(json!({"session_id": session.id, "delivered": true})),
        _ => Err(CtlError::new(
            "delivery_failed",
            "the text was pasted but the submit was not confirmed",
        )),
    }
}

pub struct ResumePlan {
    pub session: Session,
    pub workspace: Workspace,
    pub message: Option<String>,
}

pub async fn plan_resume(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<ResumePlan, CtlError> {
    let session_id = required_str(args, "session_id")?;
    within_text_max(args, "message")?;
    let session = session_row(ctx, session_id)?;
    refuse_pending_session(ctx, session_id).await?;
    if ctx.agents.is_live(session_id) {
        return Err(
            CtlError::new("session_live", "that session already has a live terminal")
                .with_hint("use `session.send` to give it a prompt"),
        );
    }
    if super::session::open_tabs(&*ctx.ctl.host)
        .await
        .is_some_and(|tabs| tabs.contains(session_id))
    {
        return Err(CtlError::new(
            "tab_open",
            "the session's tab is still open on a dead terminal",
        )
        .with_hint("close the tab with `session.close`, then resume"));
    }
    let message = args
        .get("message")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|message| !message.is_empty())
        .map(str::to_string);
    if message.is_some() {
        let traits = ctx.agents.resume_traits_for(&session.agent_id);
        let threads_on = ctx.ctl.config.load_read_only().cross_session.enabled;
        if !traits.takes_launch_prompt && (caller.session.is_none() || !threads_on) {
            return Err(CtlError::new(
                "message_unavailable",
                "this agent takes no launch prompt, so a message needs a requesting session and cross-session messaging",
            )
            .with_hint("resume without a message, then use `session.send`"));
        }
    }
    let workspace = super::common::workspace_row(ctx, &session.workspace_id)?;
    Ok(ResumePlan {
        session,
        workspace,
        message,
    })
}

pub async fn resume(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    confirmed: bool,
) -> Result<Value, CtlError> {
    let plan = plan_resume(ctx, caller, args).await?;
    let ticket = acquire_ticket(
        ctx,
        caller,
        &plan.workspace.id,
        &plan.workspace.repo_path,
        SpawnKind::Resume,
        confirmed,
    )
    .await?;
    let revived = ctx
        .ctl
        .host
        .resume_session(&plan.session.id, caller.session.as_deref(), plan.message)
        .await;
    let session = match revived {
        Ok(session) => {
            ticket.register_session(&session.id);
            session
        }
        Err(reason) => return Err(failed(reason)),
    };
    drop(ticket);
    Ok(activated_result(ctx, &session, ActivationKind::Resume, args).await)
}

pub fn set_env_shells(ctx: &DaemonContext, args: &Value) -> Result<Value, CtlError> {
    let session_id = required_str(args, "session_id")?;
    session_row(ctx, session_id)?;
    let shells = parse_shells(
        args.get("env_shells")
            .ok_or_else(|| CtlError::new("invalid_args", "`env_shells` is required"))?,
        "env_shells",
    )?;
    ctx.with_db(|db| db.update_session_env_shells(session_id, &shells))
        .map_err(failed)?;
    Ok(json!({"session_id": session_id, "count": shells.len()}))
}

pub async fn search_output(ctx: &DaemonContext, args: &Value) -> Result<Value, CtlError> {
    use crate::pty::SearchError;
    let session_id = required_str(args, "session_id")?;
    let query = required_str(args, "query")?;
    if query.trim().is_empty() {
        return Err(CtlError::new("invalid_args", "`query` must not be blank"));
    }
    if query.chars().count() > crate::terminal::session::SEARCH_MAX_QUERY_CHARS {
        return Err(CtlError::new(
            "query_too_long",
            format!(
                "`query` is longer than {} characters",
                crate::terminal::session::SEARCH_MAX_QUERY_CHARS
            ),
        ));
    }
    session_row(ctx, session_id)?;
    let case_sensitive = args.get("case_sensitive").and_then(Value::as_bool) == Some(true);
    let limit = args
        .get("limit")
        .and_then(Value::as_u64)
        .and_then(|limit| usize::try_from(limit).ok())
        .unwrap_or(20);
    let found = ctx
        .ctl
        .host
        .search_output(session_id, query, case_sensitive, limit)
        .await
        .map_err(|e| match e {
            SearchError::NotLive => CtlError::new("not_live", "that session has no live terminal"),
            SearchError::BlankQuery => CtlError::new("invalid_args", "`query` must not be blank"),
            SearchError::QueryTooLong => {
                CtlError::new("query_too_long", "`query` is longer than the search limit")
            }
            SearchError::Failed(reason) => failed(reason),
        })?;
    let matches: Vec<Value> = found
        .matches
        .iter()
        .map(|line| {
            json!({"row": line.row, "text": redact::cut(&line.text, SEARCH_RESULT_TEXT - 1)})
        })
        .collect();
    Ok(json!({"matches": matches, "truncated": found.truncated}))
}
