use std::time::Duration;

use serde_json::Value;

use super::CtlError;
use super::commands::common::{
    detail, full_text_detail, named_detail, preset_of, required_str, target_has_browser_control,
    target_unprompted,
};
use super::commands::git_files::util::read_ctl;
use super::commands::{session, session_ops, workspace, worktree};
use super::host::DetailLine;
use super::redact::bounded_label;
use super::registry::Precheck;
use super::spawn_guard::SpawnKind;
use crate::commands::workspace_delete::{DeletePreview, preview};
use crate::mcp::worktree_sessions::{
    RequestKind, session_escalates_at, settings_mode_at, settings_mode_new_worktree,
};
use crate::mcp::{CallerInfo, DaemonContext};
use crate::models::{LaunchOptions, Session};

macro_rules! browser_grant_text {
    () => {
        "Allow this agent to control the browser pages of this session (read, click, type, run scripts, upload files) with no further prompts? Pages can use logins saved for this workspace."
    };
}

const BROWSER_GRANT: &str = browser_grant_text!();

macro_rules! browser_grant_reason {
    () => {
        "It gives this agent control of the browser pages of this session; the Grant line says what that covers."
    };
}

const BROWSER_GRANT_REASON: &str = browser_grant_reason!();

const BROWSER_GRANT_FOR_ANOTHER: &str = concat!(
    "The request comes from another session than the one it would control: the lines Session and Requested by name both, and the agent that asked is not the one that gets the control. ",
    browser_grant_reason!()
);

const RUNS_AS_COMMAND: &str = "The text starts with `!`, `/` or `#`, so the target agent runs it as a command (shell, slash command or memory note) instead of reading it as a prompt.";

const BOTH_REASONS: &str = "The target session runs without approval prompts, and the text starts with `!`, `/` or `#`, so the target agent runs it as a command with no further check.";

const BROWSER_TARGET: &str = "The target session has browser control, so what it receives can read, click, type, run scripts and upload files in its browser pages with no further prompt, using the logins saved for its workspace.";

const BROWSER_AND_COMMAND: &str = "The target session has browser control, and the text starts with `!`, `/` or `#`, so the target agent runs it as a command and can then act in its browser pages with no further prompt.";

const WITHOUT_APPROVAL: &str = "The target session runs without approval prompts, so what it receives runs with no further check.";

const RENAMES_ANOTHER: &str = "The call renames a session other than the caller's own; every dialog names a session by the name it carries, so a renamed session can pass for another one.";

const CREATED_WITHOUT_APPROVAL: &str = "The new session runs without approval prompts, so what it is given runs with no further check.";

#[derive(Default)]
pub struct PrecheckOutcome {
    pub force_destructive: Option<&'static str>,
    pub details: Vec<DetailLine>,
    pub pin_session: Option<String>,
    pub pin_agent: Option<String>,
    pub pin: Option<Value>,
    pub always_ask: bool,
}

fn code_detail(label: &str, command: &str) -> DetailLine {
    full_text_detail(label, command)
}

fn options_details(options: Option<&LaunchOptions>) -> Vec<DetailLine> {
    let mut lines = vec![detail("Preset", &preset_of(options))];
    if let Some(options) = options {
        if let Some(command) = options
            .startup_command
            .as_deref()
            .filter(|command| !command.trim().is_empty())
        {
            lines.push(code_detail("Startup command", command));
        }
        if options.allow_skip_in_cycle {
            lines.push(detail(
                "Skip in cycle",
                "bypass can be switched on in the session",
            ));
        }
    }
    lines
}

fn place_lines(ctx: &DaemonContext, session: &Session, prefix: &str) -> Vec<DetailLine> {
    let workspace = ctx
        .with_db(|db| db.get_workspaces())
        .ok()
        .and_then(|all| all.into_iter().find(|w| w.id == session.workspace_id))
        .map_or_else(|| session.workspace_id.clone(), |w| w.name);
    let label = |name: &str| {
        if prefix.is_empty() {
            name.to_string()
        } else {
            format!("{prefix} {}", name.to_lowercase())
        }
    };
    vec![
        detail(&label("Workspace"), &workspace),
        detail(
            &label("Branch"),
            session.worktree_branch.as_deref().unwrap_or("none"),
        ),
    ]
}

fn session_details(ctx: &DaemonContext, session: &Session, live_mode: bool) -> Vec<DetailLine> {
    let mut lines = vec![
        detail("Session", &format!("{} ({})", session.name, session.id)),
        detail("Agent", &session.agent_id),
    ];
    lines.extend(place_lines(ctx, session, ""));
    lines.extend(options_details(session.launch_options.as_ref()));
    if live_mode && let Some(mode) = ctx.agents.permission_mode(&session.id) {
        lines.push(detail("Mode now", &mode));
    }
    if target_has_browser_control(ctx, session) {
        lines.push(detail("Browser control", "on"));
    }
    lines
}

/// Judged on the text as it is pasted: the sanitizer deletes control bytes, so they cannot hide the prefix.
pub(crate) fn starts_like_command(text: &str) -> bool {
    matches!(
        crate::pty::sanitize_for_pty(text)
            .trim_start()
            .chars()
            .next(),
        Some('!' | '/' | '#')
    )
}

fn target_reason(
    ctx: &DaemonContext,
    session: &Session,
    live_mode: bool,
    text: Option<&str>,
) -> Option<&'static str> {
    if target_unprompted(ctx, session, live_mode) {
        return reason_for(true, text);
    }
    let command = text.is_some_and(starts_like_command);
    match (target_has_browser_control(ctx, session), command) {
        (true, true) => Some(BROWSER_AND_COMMAND),
        (true, false) => Some(BROWSER_TARGET),
        (false, _) => reason_for(false, text),
    }
}

fn reason_for(escalates: bool, text: Option<&str>) -> Option<&'static str> {
    let command = text.is_some_and(starts_like_command);
    match (escalates, command) {
        (true, true) => Some(BOTH_REASONS),
        (true, false) => Some(WITHOUT_APPROVAL),
        (false, true) => Some(RUNS_AS_COMMAND),
        (false, false) => None,
    }
}

pub async fn run(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    check: Precheck,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    match check {
        Precheck::CreateWorktree => create_worktree(ctx, caller, args).await,
        Precheck::CreateSession => create_session(ctx, caller, args).await,
        Precheck::SendTarget => send_target(ctx, caller, args).await,
        Precheck::ResumeTarget => resume_target(ctx, caller, args).await,
        Precheck::OpenTarget => Ok(open_target(ctx, args)),
        Precheck::ApproveRequest => approve_request(ctx, caller, args).await,
        Precheck::DeleteSession => delete_session(ctx, args).await,
        Precheck::DeleteWorkspace => delete_workspace(ctx, args).await,
        Precheck::UiAction => ui_action(ctx, args).await,
        Precheck::RenameSession => rename_session(ctx, caller, args),
        Precheck::BrowserAccess => browser_access(ctx, caller, args),
        Precheck::Integration(name) => {
            super::commands::integrations::precheck(name, ctx, caller, args).await
        }
        Precheck::FrontendReady
        | Precheck::ResolveSession
        | Precheck::ResolvePath
        | Precheck::OpenspecWrite
        | Precheck::PlanReview
        | Precheck::PlanTarget
        | Precheck::Cleanup
        | Precheck::GhAvailable
        | Precheck::PrMerge
        | Precheck::PlanNoteDelete
        | Precheck::SpecNoteDelete
        | Precheck::Publish
        | Precheck::PublishMerge
        | Precheck::PublishCompleteMerge
        | Precheck::PublishGh
        | Precheck::PublishShip
        | Precheck::StashEntry
        | Precheck::NotesClear
        | Precheck::SpecNotesClear
        | Precheck::TaskScope => {
            super::commands::git_files::prechecks::run(ctx, caller, check, args).await
        }
    }
}

fn creation_reason(escalates: bool, prompt: Option<&str>) -> Option<&'static str> {
    match reason_for(escalates, prompt) {
        Some(RUNS_AS_COMMAND) => Some(RUNS_AS_COMMAND),
        Some(BOTH_REASONS) => Some(BOTH_REASONS),
        Some(_) => Some(CREATED_WITHOUT_APPROVAL),
        None => None,
    }
}

async fn create_worktree(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    create_worktree_judging(ctx, caller, args, true).await
}

/// `judge_text` is false when Nergal composed the prompt itself: its first character is fixed by
/// the composer, so it can never be the agent's attempt to open with a command prefix.
pub(crate) async fn create_worktree_judging(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    judge_text: bool,
) -> Result<PrecheckOutcome, CtlError> {
    super::commands::common::require_window(ctx)?;
    session_ops::within_text_max(args, "prompt")?;
    session::check_create(ctx, caller, args).await?;
    let options = session::launch_options_from(args)?;
    let agent = match args.get("agent").and_then(Value::as_str) {
        Some(agent) => agent.to_string(),
        None => {
            let config = ctx.ctl.config.load_read_only();
            match session::target_repo(ctx, caller, args) {
                Some(repo) => config.resolve_agent_id_for_project(&repo),
                None => crate::agents::AgentId::claude_code(),
            }
            .as_str()
            .to_string()
        }
    };
    let prompt = args.get("prompt").and_then(Value::as_str);
    let mut details = vec![detail("Agent", &agent)];
    details.extend(options_details(options.as_ref()));
    if let Some(prompt) = prompt {
        details.push(full_text_detail("Prompt", prompt));
    }
    Ok(PrecheckOutcome {
        force_destructive: creation_reason(
            session_escalates_at(&agent, options.as_ref(), None, || {
                session::target_repo(ctx, caller, args).map_or(
                    crate::agents::claude_code::default_mode::ConfiguredMode::Unreadable,
                    |repo| settings_mode_new_worktree(&repo),
                )
            }),
            prompt.filter(|_| judge_text),
        ),
        details,
        pin_agent: Some(agent),
        ..Default::default()
    })
}

async fn create_session(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    let plan = session_ops::plan_create(ctx, args)?;
    session::check_spawn(
        ctx,
        caller,
        &plan.workspace.id,
        &plan.workspace.repo_path,
        plan.kind,
    )
    .await?;
    let mut details = vec![
        detail("Workspace", &plan.workspace.name),
        detail("Name", &plan.name),
        detail("Agent", plan.agent.as_str()),
    ];
    details.extend(options_details(plan.launch_options.as_ref()));
    if let Some(prompt) = plan.prompt.as_deref() {
        details.push(full_text_detail("Prompt", prompt));
    }
    let escalates = session_escalates_at(
        plan.agent.as_str(),
        plan.launch_options.as_ref(),
        None,
        || {
            if plan.kind == SpawnKind::Create {
                settings_mode_new_worktree(&plan.workspace.repo_path)
            } else {
                settings_mode_at(Some(&plan.workspace.repo_path))
            }
        },
    );
    let force_destructive = creation_reason(escalates, plan.prompt.as_deref());
    for shell in plan.env_shells.iter().flatten() {
        if !shell.command.trim().is_empty() {
            details.push(code_detail(
                &format!("Env shell {}", shell.label),
                &shell.command,
            ));
        }
    }
    Ok(PrecheckOutcome {
        force_destructive,
        details,
        ..Default::default()
    })
}

async fn send_target(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    send_target_judging(ctx, caller, args, true).await
}

/// See `create_worktree_judging` for `judge_text`.
pub(crate) async fn send_target_judging(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
    judge_text: bool,
) -> Result<PrecheckOutcome, CtlError> {
    let target = session_ops::plan_send(ctx, caller, args).await?;
    if let Some(reason) = ctx.delivery.not_ready_reason(&target.id) {
        return Err(session_ops::not_ready(reason));
    }
    let text = required_str(args, "text")?;
    let mut details = session_details(ctx, &target, true);
    details.push(full_text_detail("Text", text));
    Ok(PrecheckOutcome {
        force_destructive: target_reason(ctx, &target, true, judge_text.then_some(text)),
        details,
        ..Default::default()
    })
}

async fn resume_target(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    let plan = session_ops::plan_resume(ctx, caller, args).await?;
    session::check_spawn(
        ctx,
        caller,
        &plan.workspace.id,
        &plan.workspace.repo_path,
        SpawnKind::Resume,
    )
    .await?;
    let mut details = session_details(ctx, &plan.session, false);
    if let Some(message) = &plan.message {
        details.push(full_text_detail("Message", message));
    }
    Ok(PrecheckOutcome {
        force_destructive: target_reason(ctx, &plan.session, false, plan.message.as_deref()),
        details,
        ..Default::default()
    })
}

/// An unreadable row fails closed: the user is asked rather than the relaunch assumed benign.
fn open_target(ctx: &DaemonContext, args: &Value) -> PrecheckOutcome {
    let Some(session_id) = args.get("session_id").and_then(Value::as_str) else {
        return PrecheckOutcome::default();
    };
    if ctx.agents.live_session_ids().contains(session_id) {
        return PrecheckOutcome::default();
    }
    match ctx.with_db(|db| db.find_session(session_id)) {
        Ok(Some(session)) => PrecheckOutcome {
            force_destructive: target_unprompted(ctx, &session, false).then_some(WITHOUT_APPROVAL),
            details: session_details(ctx, &session, false),
            ..Default::default()
        },
        Ok(None) => PrecheckOutcome::default(),
        Err(e) => PrecheckOutcome {
            force_destructive: super::open_escalates(Err(e), false).then_some(WITHOUT_APPROVAL),
            details: Vec::new(),
            ..Default::default()
        },
    }
}

async fn approve_request(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    let request = worktree::plan_approve(ctx, caller, args).await?;
    let requester_row = ctx
        .with_db(|db| db.find_session(&request.requesting_session))
        .ok()
        .flatten();
    let requester = requester_row.as_ref().map_or_else(
        || request.requesting_session.clone(),
        |session| format!("{} ({})", session.name, request.requesting_session),
    );
    let kind = match request.kind {
        RequestKind::Create => "create a worktree session",
        RequestKind::Resume { .. } => "revive a session",
    };
    let mut details = vec![
        detail("Requester", &requester),
        detail("Kind", kind),
        detail(
            "Preset",
            &edited(
                args,
                "preset",
                request.permission_preset.as_deref().unwrap_or("default"),
            ),
        ),
    ];
    if let Some(row) = requester_row.as_ref() {
        details.splice(1..1, place_lines(ctx, row, "Requester"));
    }
    if let Some(agent) = edited_optional(args, "agent", request.agent.as_deref()) {
        details.push(detail("Agent", &agent));
    }
    if let Some(command) = request.startup_command.as_deref() {
        details.push(code_detail("Startup command", command));
    }
    if request.allow_skip_in_cycle {
        details.push(detail(
            "Skip in cycle",
            "bypass can be switched on in the session",
        ));
    }
    if let Some(branch) = edited_optional(args, "branch", request.branch_name.as_deref()) {
        details.push(detail("Branch", &branch));
    }
    details.push(full_text_detail(
        "Prompt",
        &edited(args, "prompt", &request.prompt),
    ));
    Ok(PrecheckOutcome {
        force_destructive: None,
        details,
        ..Default::default()
    })
}

/// The approver can override what the requester asked for; the dialog shows what the approval
/// will use, and what it replaced.
fn edited(args: &Value, field: &str, requested: &str) -> String {
    match args.get(field).and_then(Value::as_str) {
        Some(value) => replaced(value, requested),
        None => requested.to_string(),
    }
}

fn replaced(value: &str, requested: &str) -> String {
    if value == requested {
        value.to_string()
    } else {
        format!("{value} (requested: {requested})")
    }
}

fn edited_optional(args: &Value, field: &str, requested: Option<&str>) -> Option<String> {
    match (args.get(field).and_then(Value::as_str), requested) {
        (Some(value), Some(old)) => Some(replaced(value, old)),
        (Some(value), None) => Some(format!("{value} (not in the request)")),
        (None, old) => old.map(str::to_string),
    }
}

async fn delete_session(ctx: &DaemonContext, args: &Value) -> Result<PrecheckOutcome, CtlError> {
    let target = session_ops::plan_delete(ctx, required_str(args, "session_id")?).await?;
    let terminal = if ctx.agents.is_live(&target.id) {
        "live terminal, it will be closed"
    } else {
        "not running"
    };
    Ok(PrecheckOutcome {
        force_destructive: None,
        details: [
            vec![detail("Name", &target.name)],
            place_lines(ctx, &target, ""),
            vec![detail(
                "Worktree",
                &target.worktree_path.as_ref().map_or_else(
                    || "none".to_string(),
                    |path| path.to_string_lossy().into_owned(),
                ),
            )],
            vec![detail("Terminal", terminal)],
        ]
        .concat(),
        ..Default::default()
    })
}

fn browser_access(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    let session_id = super::commands::resolve::session_id_of(caller, args)?;
    let session = super::commands::common::session_row(ctx, &session_id)?;
    let turning_on = args.get("enabled") == Some(&Value::Bool(true));
    if !turning_on || ctx.ctl.browser.is_on(&session.id) {
        return Ok(PrecheckOutcome::default());
    }
    let cross = caller.session.as_deref() != Some(session.id.as_str());
    let requester = match caller.session.as_deref() {
        Some(id) if cross => super::commands::common::session_row(ctx, id)
            .map(|row| format!("{} ({id})", bounded_label(&row.name)))
            .unwrap_or_else(|_| id.to_string()),
        Some(_) => String::new(),
        None => format!(
            "a process outside any session ({})",
            bounded_label(&caller.label)
        ),
    };
    let mut details = vec![
        detail("Session", &format!("{} ({})", session.name, session.id)),
        detail("Agent", &session.agent_id),
    ];
    details.extend(place_lines(ctx, &session, ""));
    if cross {
        details.push(detail("Requested by", &requester));
        if let Some(row) = caller
            .session
            .as_deref()
            .and_then(|id| super::commands::common::session_row(ctx, id).ok())
        {
            details.extend(place_lines(ctx, &row, "Requester"));
        }
    }
    details.push(full_text_detail("Grant", BROWSER_GRANT));
    Ok(PrecheckOutcome {
        force_destructive: Some(if cross {
            BROWSER_GRANT_FOR_ANOTHER
        } else {
            BROWSER_GRANT_REASON
        }),
        details,
        pin_session: Some(session.id),
        always_ask: true,
        ..Default::default()
    })
}

fn rename_session(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    let target = super::commands::common::session_row(ctx, required_str(args, "session_id")?)?;
    let foreign = caller.session.as_deref() != Some(target.id.as_str());
    Ok(PrecheckOutcome {
        force_destructive: foreign.then_some(RENAMES_ANOTHER),
        details: [
            vec![detail("Session", &target.id), detail("Name", &target.name)],
            place_lines(ctx, &target, ""),
            vec![detail(
                "New name",
                args.get("name").and_then(Value::as_str).unwrap_or(""),
            )],
        ]
        .concat(),
        ..Default::default()
    })
}

async fn delete_workspace(ctx: &DaemonContext, args: &Value) -> Result<PrecheckOutcome, CtlError> {
    let target = workspace::plan_delete(ctx, required_str(args, "workspace_id")?).await?;
    let mut details = vec![
        detail("Name", &target.name),
        detail("Sessions", &target.sessions.len().to_string()),
        detail("Path", &target.repo_path.to_string_lossy()),
    ];
    let free_mode = ctx
        .ctl
        .config
        .load_read_only()
        .agent_control
        .effective_free_mode();
    let checked = if free_mode {
        None
    } else {
        check_worktrees(ctx, target.id).await
    };
    let mut at_risk = Vec::new();
    match checked {
        Some(preview) => {
            for worktree in preview.at_risk {
                let label = match worktree.reason {
                    "uncommitted" => "Uncommitted changes",
                    "detached_commits" => "Commits on no branch",
                    "submodule" => "Work in a submodule",
                    _ => "Could not check",
                };
                details.push(named_detail(
                    label,
                    &worktree.session_name,
                    &worktree.folder,
                ));
                if !at_risk.contains(&worktree.session_id) {
                    at_risk.push(worktree.session_id);
                }
            }
            for branch in preview.branches {
                details.push(detail("Deletes branch", &branch));
            }
        }
        None => details.push(detail(
            "Worktrees",
            "not checked; Nergal keeps the ones with uncommitted work",
        )),
    }
    Ok(PrecheckOutcome {
        force_destructive: None,
        details,
        pin: Some(serde_json::json!(at_risk)),
        ..Default::default()
    })
}

/// Shorter than the read limit: an MCP call has 120 s for the check and the user's answer.
const WORKTREE_CHECK_LIMIT: Duration = Duration::from_secs(10);

/// `None` when the check fails or is late: the deletion must stay possible, with no loss accepted.
async fn check_worktrees(ctx: &DaemonContext, workspace_id: String) -> Option<DeletePreview> {
    let db = ctx.db.clone();
    let check = read_ctl(ctx, None, move || {
        preview(&db, &workspace_id).map_err(|e| CtlError::new("failed", e))
    });
    tokio::time::timeout(WORKTREE_CHECK_LIMIT, check)
        .await
        .ok()?
        .ok()
}

/// What a destructive shortcut acts on is fixed here: the dialog names this session and the window
/// runs the action only while it is still the active one.
async fn ui_action(ctx: &DaemonContext, args: &Value) -> Result<PrecheckOutcome, CtlError> {
    let config = ctx.ctl.config.load_read_only().agent_control;
    if !super::commands::ui_actions::is_destructive(args, &config) {
        return Ok(PrecheckOutcome::default());
    }
    let session_id = match args.get("session_id").and_then(Value::as_str) {
        Some(id) => id.to_string(),
        None => active_session_id(ctx).await?,
    };
    let row = ctx
        .with_db(|db| db.find_session(&session_id))
        .ok()
        .flatten();
    let shown = row.as_ref().map_or_else(
        || session_id.clone(),
        |session| format!("{} ({})", session.name, session.id),
    );
    let mut details = vec![detail("Session", &shown)];
    if let Some(row) = row.as_ref() {
        details.extend(place_lines(ctx, row, ""));
    }
    Ok(PrecheckOutcome {
        details,
        pin_session: Some(session_id),
        ..Default::default()
    })
}

/// An answer that cannot name a session fails closed: the action would otherwise run on
/// whatever is active when the user clicks Allow.
async fn active_session_id(ctx: &DaemonContext) -> Result<String, CtlError> {
    let unpinnable = || {
        CtlError::new(
            "not_available",
            "the window did not report an active session to act on",
        )
        .with_hint("open the session with `session.open` and retry")
    };
    let layout = ctx
        .ctl
        .host
        .frontend_call(
            "layout.get",
            serde_json::json!({}),
            std::time::Duration::from_secs(5),
        )
        .await
        .map_err(|_| unpinnable())?;
    match layout.get("active_session_id") {
        Some(Value::String(id)) => Ok(id.clone()),
        _ => Err(unpinnable()),
    }
}

#[cfg(test)]
#[path = "precheck_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "precheck_browser_tests.rs"]
mod browser_tests;
