use std::collections::HashSet;
use std::time::Duration;

use serde_json::{Value, json};

use crate::ctl::CtlError;
use crate::ctl::host::DetailLine;
use crate::ctl::redact;
use crate::db::SharedDb;
use crate::mcp::DaemonContext;
use crate::models::{Session, Workspace};

pub const FRONTEND_WAIT: Duration = Duration::from_secs(10);
const DETAIL_MAX: usize = 200;

pub fn failed(error: impl std::fmt::Display) -> CtlError {
    CtlError::new("failed", format!("{error:#}"))
}

pub fn required_str<'a>(args: &'a Value, name: &str) -> Result<&'a str, CtlError> {
    args.get(name)
        .and_then(Value::as_str)
        .ok_or_else(|| CtlError::new("invalid_args", format!("`{name}` is required")))
}

pub fn session_row(ctx: &DaemonContext, session_id: &str) -> Result<Session, CtlError> {
    session_row_in(&ctx.db, session_id)
}

pub fn session_row_in(db: &SharedDb, session_id: &str) -> Result<Session, CtlError> {
    let guard = db
        .lock()
        .map_err(|_| CtlError::new("failed", "db lock poisoned"))?;
    guard
        .find_session(session_id)
        .map_err(failed)?
        .ok_or_else(|| unknown_session(session_id))
}

pub fn unknown_session(session_id: &str) -> CtlError {
    CtlError::new(
        "unknown_session",
        format!("no session with id `{session_id}`"),
    )
    .with_hint("run `session.list` to see the ids")
}

pub fn unknown_workspace(workspace_id: &str) -> CtlError {
    CtlError::new(
        "unknown_workspace",
        format!("no workspace with id `{workspace_id}`"),
    )
    .with_hint("run `workspace.list` to see the ids")
}

pub fn workspace_row(ctx: &DaemonContext, workspace_id: &str) -> Result<Workspace, CtlError> {
    ctx.with_db(|db| db.get_workspaces())
        .map_err(failed)?
        .into_iter()
        .find(|workspace| workspace.id == workspace_id)
        .ok_or_else(|| unknown_workspace(workspace_id))
}

pub fn detail(label: &str, value: &str) -> DetailLine {
    DetailLine {
        label: label.to_string(),
        value: redact::cut(&redact::visible(value), DETAIL_MAX),
        block: false,
    }
}

/// `name (place)`, cutting the name so that a long one, which its own agent can choose, never
/// pushes the place out of the line.
pub fn named_detail(label: &str, name: &str, place: &str) -> DetailLine {
    // 4: the space, the parentheses and the ellipsis of the cut.
    let room = DETAIL_MAX.saturating_sub(place.chars().count() + 4);
    let name = redact::cut(&redact::visible(name), room);
    detail(label, &format!("{name} ({place})"))
}

/// A comment or note body the user must read whole before allowing it: uncut, line breaks kept,
/// invisible characters spelled out.
pub fn multiline_detail(label: &str, text: &str) -> DetailLine {
    DetailLine {
        label: label.to_string(),
        value: redact::visible_multiline(text),
        block: true,
    }
}

/// Text an agent sends to another agent: never cut, because the part the user cannot see is
/// the part that runs. Callers bound its length before the dialog.
pub fn full_text_detail(label: &str, text: &str) -> DetailLine {
    DetailLine {
        label: label.to_string(),
        value: redact::strict(text),
        block: true,
    }
}

#[derive(Default)]
pub struct PendingDeletes {
    pub sessions: HashSet<String>,
    pub workspaces: HashSet<String>,
}

fn id_set(answer: &Value, field: &str) -> HashSet<String> {
    answer
        .get(field)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

/// Without a ready window nothing is in a grace window, so the check passes.
pub async fn pending_deletes(ctx: &DaemonContext) -> Result<PendingDeletes, CtlError> {
    let host = &*ctx.ctl.host;
    if !host.frontend_ready() {
        return Ok(PendingDeletes::default());
    }
    let answer = host
        .frontend_call("ui.pending-deletes", json!({}), FRONTEND_WAIT)
        .await?;
    Ok(PendingDeletes {
        sessions: id_set(&answer, "session_ids"),
        workspaces: id_set(&answer, "workspace_ids"),
    })
}

pub fn pending_error(what: &str) -> CtlError {
    CtlError::new(
        "pending_delete",
        format!("that {what} is in its delete grace window"),
    )
    .with_hint("wait for the delete to finish or let the user press Undo")
}

/// A workspace in its grace window takes every one of its sessions with it, even when the
/// window listed only the workspace id.
pub async fn refuse_pending_session(ctx: &DaemonContext, session_id: &str) -> Result<(), CtlError> {
    let pending = pending_deletes(ctx).await?;
    if pending.sessions.contains(session_id) {
        return Err(pending_error("session"));
    }
    if pending.workspaces.is_empty() {
        return Ok(());
    }
    let workspace_id = ctx
        .with_db(|db| db.find_session(session_id))
        .map_err(failed)?
        .map(|session| session.workspace_id);
    if workspace_id.is_some_and(|id| pending.workspaces.contains(&id)) {
        return Err(pending_error("session"));
    }
    Ok(())
}

pub fn require_window(ctx: &DaemonContext) -> Result<(), CtlError> {
    if ctx.ctl.host.frontend_ready() {
        return Ok(());
    }
    Err(CtlError::new(
        "frontend_unavailable",
        "the Nergal window is not ready",
    ))
}

pub fn preset_of(options: Option<&crate::models::LaunchOptions>) -> String {
    options
        .and_then(|lo| serde_json::to_value(lo.permission_preset).ok())
        .and_then(|value| value.as_str().map(str::to_string))
        .unwrap_or_else(|| "default".to_string())
}

pub fn target_unprompted(ctx: &DaemonContext, session: &Session, live_mode: bool) -> bool {
    let mode = if live_mode {
        ctx.agents.permission_mode(&session.id)
    } else {
        None
    };
    crate::mcp::worktree_sessions::session_escalates_at(
        &session.agent_id,
        session.launch_options.as_ref(),
        mode.as_deref(),
        || {
            let cwd = session.worktree_path.clone().or_else(|| {
                ctx.with_db(|db| db.workspace_repo_path(&session.workspace_id))
                    .ok()
                    .flatten()
            });
            crate::mcp::worktree_sessions::settings_mode_at(cwd.as_deref())
        },
    )
}

/// A browser grant is authority the user gave to that session alone; a prompt sent to it would
/// inherit it without a dialog.
pub fn target_has_browser_control(ctx: &DaemonContext, session: &Session) -> bool {
    ctx.ctl.browser.is_on(&session.id)
}

pub fn target_escalates(ctx: &DaemonContext, session: &Session, live_mode: bool) -> bool {
    target_unprompted(ctx, session, live_mode) || target_has_browser_control(ctx, session)
}
