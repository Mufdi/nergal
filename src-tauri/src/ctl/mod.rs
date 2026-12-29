pub mod activity;
pub mod app_host;
mod archived;
pub mod authorize;
pub mod auto_approve;
pub mod bridge;
pub mod caller;
pub mod cancel;
pub mod client;
pub mod commands;
pub mod confine;
pub mod confirm_gate;
pub mod coverage;
pub mod host;
pub mod precheck;
pub mod redact;
pub mod registry;
mod registry_args;
pub mod schema;
pub mod spawn_guard;

#[cfg(test)]
pub(crate) mod fake_host;

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::sync::mpsc;

use crate::config::ConfigHandle;
use crate::db::ActivityEntry;
use crate::mcp::{CallerInfo, DaemonContext};

pub const CONFIRM_TIMEOUT: Duration = Duration::from_secs(90);

#[derive(Debug, Clone, PartialEq)]
pub struct CtlError {
    pub reason: &'static str,
    pub message: String,
    pub hint: Option<String>,
}

impl CtlError {
    pub fn new(reason: &'static str, message: impl Into<String>) -> Self {
        Self {
            reason,
            message: message.into(),
            hint: None,
        }
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

#[derive(Clone)]
pub struct CtlRuntime {
    pub host: Arc<dyn host::CtlHost>,
    pub config: ConfigHandle,
    pub proc_info: Arc<dyn caller::ProcInfo>,
    pub confirm_gate: Arc<confirm_gate::ConfirmGate>,
    pub spawn_guard: Arc<spawn_guard::SpawnGuard>,
    pub side_effects: Arc<dyn commands::settings::SideEffects>,
    pub free_disk: Arc<FreeDisk>,
    pub skill_targets: Option<crate::agent_skill::SkillTargets>,
    pub plans: crate::plan_state::SharedPlanState,
    pub gh: crate::worktree::GhBin,
    pub gh_auth_cache:
        Arc<std::sync::Mutex<std::collections::HashMap<std::path::PathBuf, (Instant, bool)>>>,
    pub pools: Arc<commands::blocking::Pools>,
    pub confinement: confine::ConfinementDirs,
    pub claude_projects_dir: std::path::PathBuf,
    pub transcripts_dir: std::path::PathBuf,
    pub editors: Arc<EditorHooks>,
    pub editor_opens: Arc<std::sync::Mutex<EditorOpens>>,
    pub browser: Arc<dyn crate::browser_agent::host::BrowserAgentHost>,
    pub ports: Arc<commands::integrations::ports::IntegrationPorts>,
}

pub type EditorOpens = std::collections::HashMap<String, std::collections::VecDeque<Instant>>;

pub(crate) const EDITOR_OPENS_PER_MINUTE: usize = 6;

/// How `file.open-in-editor` finds and starts an editor; tests replace both so no real editor
/// opens.
pub struct EditorHooks {
    pub which: EditorWhich,
    pub spawn: EditorSpawnFn,
}

pub type EditorWhich = Box<dyn Fn(&str) -> Option<String> + Send + Sync>;
pub type EditorSpawnFn = Box<
    dyn Fn(&str, &std::path::Path, Option<&std::path::Path>) -> Result<(), String> + Send + Sync,
>;

impl EditorHooks {
    pub fn system() -> Self {
        Self {
            which: Box::new(|command| crate::commands::files::find_available_command(&[command])),
            spawn: Box::new(crate::commands::files::spawn_editor),
        }
    }
}

pub type FreeDisk = dyn Fn(&std::path::Path) -> u64 + Send + Sync;

impl CtlRuntime {
    pub fn new(
        host: Arc<dyn host::CtlHost>,
        config: ConfigHandle,
        proc_info: Arc<dyn caller::ProcInfo>,
    ) -> Self {
        Self {
            host,
            config,
            proc_info,
            confirm_gate: Arc::new(confirm_gate::ConfirmGate::default()),
            spawn_guard: Arc::new(spawn_guard::SpawnGuard::default()),
            side_effects: Arc::new(commands::AppSideEffects::headless()),
            free_disk: Arc::new(crate::mcp::worktree_sessions::free_disk_bytes),
            skill_targets: None,
            plans: Arc::new(std::sync::Mutex::new(
                crate::plan_state::PlanStateManager::new(std::path::PathBuf::new()),
            )),
            gh: crate::worktree::GhBin::default(),
            gh_auth_cache: Arc::default(),
            pools: Arc::new(commands::blocking::Pools::production()),
            confinement: confine::ConfinementDirs::from_process(),
            claude_projects_dir: std::path::PathBuf::new(),
            transcripts_dir: std::path::PathBuf::new(),
            editors: Arc::new(EditorHooks::system()),
            editor_opens: Arc::default(),
            browser: Arc::new(crate::browser_agent::host::NoopBrowserAgentHost::default()),
            ports: Arc::new(commands::integrations::ports::IntegrationPorts::noop()),
        }
    }

    pub fn with_ports(mut self, ports: commands::integrations::ports::IntegrationPorts) -> Self {
        self.ports = Arc::new(ports);
        self
    }

    pub fn with_browser(
        mut self,
        browser: Arc<dyn crate::browser_agent::host::BrowserAgentHost>,
    ) -> Self {
        self.browser = browser;
        self
    }

    pub fn with_editors(mut self, editors: EditorHooks) -> Self {
        self.editors = Arc::new(editors);
        self
    }

    pub fn with_plans(mut self, plans: crate::plan_state::SharedPlanState) -> Self {
        self.plans = plans;
        self
    }

    pub fn with_gh(mut self, gh: crate::worktree::GhBin) -> Self {
        self.gh = gh;
        self
    }

    pub fn with_pools(mut self, pools: commands::blocking::Pools) -> Self {
        self.pools = Arc::new(pools);
        self
    }

    pub fn with_confinement(mut self, confinement: confine::ConfinementDirs) -> Self {
        self.confinement = confinement;
        self
    }

    pub fn with_claude_projects_dir(mut self, dir: std::path::PathBuf) -> Self {
        self.claude_projects_dir = dir;
        self
    }

    pub fn with_transcripts_dir(mut self, dir: std::path::PathBuf) -> Self {
        self.transcripts_dir = dir;
        self
    }

    pub fn with_skill_targets(mut self, targets: Option<crate::agent_skill::SkillTargets>) -> Self {
        self.skill_targets = targets;
        self
    }

    pub fn with_free_disk(mut self, free_disk: Arc<FreeDisk>) -> Self {
        self.free_disk = free_disk;
        self
    }

    pub fn with_side_effects(
        mut self,
        side_effects: Arc<dyn commands::settings::SideEffects>,
    ) -> Self {
        self.side_effects = side_effects;
        self
    }

    pub fn for_tests(
        host: Arc<dyn host::CtlHost>,
        config: ConfigHandle,
        proc_info: Arc<dyn caller::ProcInfo>,
    ) -> Self {
        Self::new(host, config, proc_info)
    }

    pub fn headless() -> Self {
        Self::new(
            Arc::new(host::NoopHost),
            ConfigHandle::app(),
            caller::default_proc_info(),
        )
    }
}

fn outcome_for(reason: &str) -> &'static str {
    match reason {
        "agent_control_disabled"
        | "confirmation_denied"
        | "confirmation_timeout"
        | "confirmation_pending"
        | "confirmation_cooldown"
        | "rate_limited"
        | "worktree_limit" => "refused",
        _ => "error",
    }
}

#[derive(Default, Clone)]
struct Audit {
    destructive: bool,
    confirmation: Option<authorize::Confirmation>,
    cancelled: bool,
}

fn error_envelope(command: &str, error: &CtlError) -> Value {
    json!({
        "ok": false,
        "command": command,
        "error": {
            "reason": error.reason,
            "message": error.message,
            "hint": error.hint,
        },
    })
}

/// Runs one `nergal/ctl` call and returns the JSON envelope
/// (`{ok, command, result}` or `{ok:false, command, error:{reason,message,hint}}`).
pub async fn execute(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    params: &Value,
    cancel: cancel::CancelToken,
) -> Value {
    execute_over(ctx, caller, params, cancel, None, Transport::Cli).await
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallBudget {
    pub total: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    Cli,
    Mcp(CallBudget),
}

impl Transport {
    fn name(self) -> &'static str {
        match self {
            Self::Cli => "cli",
            Self::Mcp(_) => "mcp",
        }
    }

    fn budget(self) -> Option<CallBudget> {
        match self {
            Self::Cli => None,
            Self::Mcp(budget) => Some(budget),
        }
    }
}

type CallResult = Result<Value, CtlError>;

enum CallEnd {
    Done(CallResult),
    Detached(tokio::task::JoinHandle<CallResult>),
}

struct Record {
    ctx: DaemonContext,
    caller: CallerInfo,
    command: String,
    args: Value,
    started: Instant,
    peer: Option<String>,
    transport: &'static str,
    audit: Audit,
}

impl Record {
    fn write(self, result: &CallResult) {
        let (outcome, error_reason) = match result {
            Ok(_) => ("ok", None),
            Err(_) if self.audit.cancelled => ("cancelled", Some("confirmation_cancelled")),
            Err(e) => (outcome_for(e.reason), Some(e.reason)),
        };
        let confirmation = self
            .audit
            .confirmation
            .unwrap_or(authorize::Confirmation::NotNeeded);
        let ctx = &self.ctx;
        let recorded = activity::record(
            &ctx.db,
            &*ctx.ctl.host,
            ActivityEntry {
                id: 0,
                ts_ms: auto_approve::now_ms(),
                transport: self.transport.into(),
                caller_kind: match self.caller.kind() {
                    crate::mcp::CallerKind::Session => "session",
                    crate::mcp::CallerKind::External => "external",
                }
                .into(),
                caller_session_id: self.caller.session.clone(),
                caller_label: redact::bounded_label(&self.caller.label),
                command: self.command.clone(),
                args_summary: {
                    let summary = redact::args_summary(&self.command, &self.args);
                    match result
                        .as_ref()
                        .ok()
                        .and_then(|value| redact::result_note(&self.command, value))
                    {
                        Some(note) => format!("{summary} -> {note}"),
                        None => summary,
                    }
                },
                destructive: self.audit.destructive,
                confirmation: confirmation.as_str().into(),
                outcome: outcome.into(),
                error_reason: error_reason.map(str::to_string),
                duration_ms: i64::try_from(self.started.elapsed().as_millis()).unwrap_or(i64::MAX),
            },
        );
        let peer = self.peer.clone().or_else(|| {
            self.caller
                .peer_pid
                .map(|pid| caller::peer_description(pid, &*ctx.ctl.proc_info))
        });
        if let (Some(id), Some(peer)) = (recorded, peer)
            && let Err(e) = ctx.with_db(|db| db.set_agent_activity_peer(id, &peer))
        {
            tracing::warn!("agent activity peer not recorded: {e:#}");
        }
    }
}

/// `peer` is the description captured when the connection was accepted; without one the
/// peer is described now.
pub async fn execute_with_peer(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    params: &Value,
    cancel: cancel::CancelToken,
    peer: Option<String>,
) -> Value {
    execute_over(ctx, caller, params, cancel, peer, Transport::Cli).await
}

pub async fn execute_over(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    params: &Value,
    cancel: cancel::CancelToken,
    peer: Option<String>,
    transport: Transport,
) -> Value {
    execute_notifying(ctx, caller, params, cancel, peer, transport, None).await
}

pub async fn execute_notifying(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    params: &Value,
    mut cancel: cancel::CancelToken,
    peer: Option<String>,
    transport: Transport,
    notices: Option<mpsc::UnboundedSender<Value>>,
) -> Value {
    let started = Instant::now();
    let call_start = tokio::time::Instant::now();
    let requested = params.get("command").and_then(Value::as_str).unwrap_or("");
    let args = match params.get("args") {
        Some(Value::Null) | None => json!({}),
        Some(other) => other.clone(),
    };
    let spec = registry::find(requested).filter(|spec| spec.public);
    let command = match spec {
        Some(spec) => spec.name.to_string(),
        None => redact::bounded_command(requested),
    };

    let mut audit = Audit::default();
    let ended = match spec {
        Some(spec) => {
            match run_call(
                ctx,
                caller,
                spec,
                &args,
                &mut cancel,
                &mut audit,
                (transport, call_start, notices.as_ref()),
            )
            .await
            {
                Ok(end) => end,
                Err(error) => CallEnd::Done(Err(error)),
            }
        }
        None => CallEnd::Done(Err(CtlError::new(
            "unknown_command",
            format!("no command named `{command}`"),
        )
        .with_hint("run `nergal ctl help` to list the commands"))),
    };

    let record = Record {
        ctx: ctx.clone(),
        caller: caller.clone(),
        command: command.clone(),
        args,
        started,
        peer,
        transport: transport.name(),
        audit,
    };
    let result = match ended {
        CallEnd::Done(result) => {
            record.write(&result);
            result
        }
        CallEnd::Detached(task) => {
            tokio::spawn(async move {
                let result = task
                    .await
                    .unwrap_or_else(|e| Err(CtlError::new("internal", format!("{e}"))));
                record.write(&result);
            });
            Err(CtlError::new(
                "still_running",
                "the command is still running after the call budget ended",
            )
            .with_hint(still_running_hint(&command)))
        }
    };

    match result {
        Ok(value) => json!({"ok": true, "command": command, "result": value}),
        Err(error) => error_envelope(&command, &error),
    }
}

fn still_running_hint(command: &str) -> &'static str {
    if registry::is_creating(command) {
        "check `session.list` before retrying, so the command does not run twice"
    } else {
        "check `activity.list` before retrying: it shows whether the command finished"
    }
}

fn remaining(budget: CallBudget, since: tokio::time::Instant) -> Duration {
    budget.total.saturating_sub(since.elapsed())
}

async fn run_call(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    spec: &'static registry::CommandSpec,
    args: &Value,
    cancel: &mut cancel::CancelToken,
    audit: &mut Audit,
    (transport, call_start, notices): (
        Transport,
        tokio::time::Instant,
        Option<&mpsc::UnboundedSender<Value>>,
    ),
) -> Result<CallEnd, CtlError> {
    schema::validate(&(spec.args_schema)(), args)
        .map_err(|message| CtlError::new("invalid_args", message))?;
    commands::check_args(spec.name, args)?;
    if let Some(field) = redact::oversized_executing_field(spec.name, args) {
        return Err(CtlError::new(
            "invalid_args",
            format!(
                "`{field}` runs as code and is longer than {} characters, more than the user can review",
                redact::EXECUTING_TEXT_MAX
            ),
        ));
    }

    let stored = ctx.ctl.config.load_read_only().agent_control;
    let (mut destructive, mut confirm, mut confirmation_if_run) =
        match authorize::decide(spec, args, stored) {
            authorize::Decision::Refuse(error) => return Err(error),
            authorize::Decision::Run {
                destructive,
                confirm,
                confirmation_if_run,
            } => (destructive, confirm, confirmation_if_run),
        };

    // Before the precheck, so that no confirmation dialog names an archived workspace.
    archived::refuse(ctx, args)?;
    let checked = match spec.precheck {
        Some(check) => precheck::run(ctx, caller, check, args).await?,
        None => precheck::PrecheckOutcome::default(),
    };
    let fresh = ctx.ctl.config.load_read_only().agent_control;
    if fresh != stored {
        (destructive, confirm, confirmation_if_run) = match authorize::decide(spec, args, fresh) {
            authorize::Decision::Refuse(error) => return Err(error),
            authorize::Decision::Run {
                destructive,
                confirm,
                confirmation_if_run,
            } => (destructive, confirm, confirmation_if_run),
        };
    }
    let stored = fresh;
    let mut pinned = args.clone();
    if let Some(session_id) = checked.pin_session.as_deref()
        && args.get("session_id").is_none()
    {
        pinned["session_id"] = Value::String(session_id.to_string());
    }
    if let Some(agent) = checked.pin_agent.as_deref()
        && args.get("agent").is_none()
    {
        pinned["agent"] = Value::String(agent.to_string());
    }
    let args = &pinned;
    if !destructive && checked.force_destructive.is_some() {
        destructive = true;
        if stored.free_mode && !checked.always_ask {
            confirm = false;
            confirmation_if_run = authorize::Confirmation::FreeMode;
        } else {
            confirm = true;
            confirmation_if_run = authorize::Confirmation::Confirmed;
        }
    }
    audit.destructive = destructive;

    let allowance = registry::execution_allowance(spec.name);
    let mut authorized = commands::agent_control::AuthorizedOn::default();
    if confirm {
        let wait = match transport.budget() {
            None => CONFIRM_TIMEOUT,
            Some(budget) => {
                let left = CallBudget {
                    total: remaining(budget, call_start),
                };
                let wait = registry::confirm_wait(left, allowance);
                if wait.is_zero() {
                    return Err(CtlError::new(
                        "confirmation_expired",
                        "the call budget is too short to confirm and run this command",
                    )
                    .with_hint("retry; if it repeats, run the command through `nergal ctl`"));
                }
                wait
            }
        };
        let kind = if matches!(spec.name, "agent-control.set" | "browser.access-set") {
            confirm_gate::ConfirmKind::Switch
        } else {
            confirm_gate::ConfirmKind::Destructive
        };
        let permit = ctx
            .ctl
            .confirm_gate
            .admit(kind, &caller.key(), Instant::now())?;
        let prompt = host::ConfirmPrompt {
            caller_label: redact::bounded_label(&caller.label),
            command: spec.name.to_string(),
            args_pretty: redact::confirm_args_for(spec.name, args),
            why: format!(
                "{}\n{}",
                caller_identity(caller, &*ctx.ctl.proc_info),
                checked
                    .force_destructive
                    .map_or_else(|| why_text(spec), str::to_string)
            ),
            details: checked.details,
        };
        if let Some(notices) = notices
            && ctx.ctl.host.frontend_ready()
        {
            // A closed receiver means the connection is gone, which cancels the call itself.
            let _ = notices.send(json!({
                "jsonrpc": "2.0",
                "method": "nergal/ctl-notice",
                "params": {"kind": "confirmation", "timeout_secs": wait.as_secs()},
            }));
        }
        let outcome = ctx.ctl.host.confirm(prompt, wait, cancel).await;
        permit.finish(outcome, Instant::now());
        let (confirmation, refusal) = match outcome {
            host::ConfirmOutcome::Allow => (authorize::Confirmation::Confirmed, None),
            host::ConfirmOutcome::Deny => (
                authorize::Confirmation::Denied,
                Some(CtlError::new(
                    "confirmation_denied",
                    "the user denied the call",
                )),
            ),
            host::ConfirmOutcome::TimedOut => (
                authorize::Confirmation::TimedOut,
                Some(CtlError::new(
                    "confirmation_timeout",
                    "the user did not answer in time",
                )),
            ),
            host::ConfirmOutcome::Cancelled => {
                audit.cancelled = true;
                (
                    authorize::Confirmation::Cancelled,
                    Some(CtlError::new(
                        "confirmation_cancelled",
                        "the caller went away while the dialog was open",
                    )),
                )
            }
            host::ConfirmOutcome::Unavailable => (
                authorize::Confirmation::Unavailable,
                Some(CtlError::new(
                    "frontend_unavailable",
                    "the Nergal window is not ready to ask the user",
                )),
            ),
        };
        audit.confirmation = Some(confirmation);
        if let Some(refusal) = refusal {
            return Err(refusal);
        }
        authorized = commands::agent_control::AuthorizedOn {
            enabled: args.get("enabled") == Some(&Value::Bool(true)) && !stored.enabled,
            free_mode: args.get("free_mode") == Some(&Value::Bool(true))
                && !stored.effective_free_mode(),
        };
    } else {
        audit.confirmation = Some(confirmation_if_run);
    }

    if !authorize::RUNS_WHILE_OFF.contains(&spec.name)
        && !ctx.ctl.config.load_read_only().agent_control.enabled
    {
        return Err(CtlError::new(
            "agent_control_disabled",
            "agent control was turned off while the call was waiting",
        ));
    }

    let confirmed = confirm && audit.confirmation == Some(authorize::Confirmation::Confirmed);
    let Some(budget) = transport.budget() else {
        return Ok(CallEnd::Done(
            dispatch(
                ctx,
                caller,
                spec,
                args,
                (authorized, confirmed, checked.pin.as_ref()),
            )
            .await,
        ));
    };
    let mut task = tokio::spawn({
        let (ctx, caller, args, pin) = (
            ctx.clone(),
            caller.clone(),
            args.clone(),
            checked.pin.clone(),
        );
        async move {
            dispatch(
                &ctx,
                &caller,
                spec,
                &args,
                (authorized, confirmed, pin.as_ref()),
            )
            .await
        }
    });
    tokio::select! {
        joined = &mut task => Ok(CallEnd::Done(
            joined.unwrap_or_else(|e| Err(CtlError::new("internal", format!("{e}")))),
        )),
        () = tokio::time::sleep(remaining(budget, call_start)) => Ok(CallEnd::Detached(task)),
    }
}

/// The label of a session caller is a name its own agent picked, so the dialog also states
/// what the caller really is.
fn caller_identity(caller: &CallerInfo, proc: &dyn caller::ProcInfo) -> String {
    let mut text = match &caller.session {
        Some(id) => format!(
            "Caller kind: session\nSession id: {}",
            redact::bounded_label(id)
        ),
        None if caller.is_unattributed() => {
            "Caller kind: unattributed (inside Nergal, no session accounts for it)\nSession id: none"
                .to_string()
        }
        None => "Caller kind: external\nSession id: none".to_string(),
    };
    if let Some(pid) = caller.peer_pid {
        let exe = proc
            .exe_path(pid)
            .or_else(|| proc.exe_name(pid))
            .unwrap_or_else(|| "unknown".to_string());
        text.push_str(&format!("\nProcess: {} (pid {pid})", redact::visible(&exe)));
        if caller::is_orphan_chain(pid, proc) {
            text.push_str("\nOrphan chain: yes, the process that started the caller is gone");
        }
    }
    text
}

fn check_default_agent(ctx: &DaemonContext, args: &Value) -> Result<(), CtlError> {
    if args.get("key").and_then(Value::as_str) != Some("default_agent") {
        return Ok(());
    }
    let Some(agent) = args.get("value").and_then(Value::as_str) else {
        return Ok(());
    };
    let known = crate::agents::AgentId::new(agent)
        .ok()
        .is_some_and(|id| ctx.agents.registry.get(&id).is_some());
    if known {
        return Ok(());
    }
    Err(CtlError::new(
        "invalid_args",
        format!("`default_agent` must be a registered agent id, not `{agent}`"),
    )
    .with_hint("use an id such as claude-code or codex"))
}

fn why_text(spec: &registry::CommandSpec) -> String {
    match spec.destructive {
        registry::DestructiveRule::Depends { when, .. } => {
            format!("This call is sensitive: {when}.")
        }
        _ => "This call is sensitive.".to_string(),
    }
}

async fn dispatch(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    spec: &'static registry::CommandSpec,
    args: &Value,
    (authorized, confirmed, pin): (commands::agent_control::AuthorizedOn, bool, Option<&Value>),
) -> CallResult {
    use commands::{
        agent_control, layout, session, session_ops, settings, ui_actions, workspace, worktree,
    };
    match spec.name {
        "help" => help(ctx, args),
        "agent-control.status" => Ok(agent_control::status(ctx)),
        "agent-control.set" => agent_control::set(ctx, caller, args, authorized),
        "settings.list" => Ok(settings::list(&ctx.ctl.config)),
        "settings.get" => settings::get(&ctx.ctl.config, args),
        "settings.set" => {
            check_default_agent(ctx, args)?;
            settings::set(&ctx.ctl.config, &*ctx.ctl.side_effects, args)
        }
        "workspace.list" => workspace::list(ctx),
        "workspace.get" => workspace::get(ctx, args),
        "workspace.create" => workspace::create(ctx, args).await,
        "workspace.delete" => workspace::delete(ctx, args, pin.filter(|_| confirmed)).await,
        "workspace.reorder" => workspace::reorder(ctx, args).await,
        "workspace.set-openspec-dir" => workspace::set_openspec_dir(ctx, args).await,
        "workspace.set-plans-dir" => workspace::set_plans_dir(ctx, args),
        "workspace.set-env-shells" => workspace::set_env_shells(ctx, args),
        "workspace.init-git" => workspace::init_git(ctx, args).await,
        "session.list" => session::list(ctx, args).await,
        "session.create-worktree" => {
            session::create_worktree_confirmed(ctx, caller, args, confirmed).await
        }
        "session.create" => session_ops::create(ctx, caller, args, confirmed).await,
        "session.rename" => session_ops::rename(ctx, args).await,
        "session.delete" => session_ops::delete(ctx, args).await,
        "session.send" => session_ops::send(ctx, caller, args).await,
        "session.resume" => session_ops::resume(ctx, caller, args, confirmed).await,
        "session.set-env-shells" => session_ops::set_env_shells(ctx, args),
        "session.search-output" => session_ops::search_output(ctx, args).await,
        "session.open" => session::open(ctx, args).await,
        "session.close" => session::close(ctx, args).await,
        "worktree.list" => worktree::list(ctx),
        "worktree.approve" => worktree::approve(ctx, caller, args, confirmed).await,
        "worktree.deny" => worktree::deny(ctx, caller, args),
        "ui.actions" => Ok(ui_actions::list()),
        "ui.action" => ui_actions::run(ctx, args).await,
        "activity.list" => agent_control::activity_list(ctx, args),
        "browser.access-set" => commands::browser_access::set(ctx, caller, args, confirmed),
        _ if let Some(done) =
            commands::git_files::dispatch(spec.name, ctx, caller, args, pin, confirmed).await =>
        {
            done
        }
        _ if let Some(done) =
            commands::integrations::dispatch(spec.name, ctx, caller, args, pin, confirmed)
                .await =>
        {
            done
        }
        _ if spec.executor == registry::Executor::Frontend => {
            if spec.name == "pane.split"
                && let Some(session_id) = args.get("session_id").and_then(Value::as_str)
            {
                commands::common::refuse_pending_session(ctx, session_id).await?;
            }
            ctx.ctl
                .host
                .frontend_call(
                    spec.name,
                    layout::prepare(spec.name, caller, args),
                    Duration::from_secs(spec.timeout_secs),
                )
                .await
        }
        other => Err(CtlError::new(
            "internal",
            format!("`{other}` has no executor"),
        )),
    }
}

fn help(ctx: &DaemonContext, args: &Value) -> Result<Value, CtlError> {
    let stored = ctx.ctl.config.load_read_only().agent_control;
    let mut listing = registry::help_json(Some(stored), true);
    if let Some(topic) = args.get("command").and_then(Value::as_str) {
        let spec = registry::find(topic)
            .filter(|spec| spec.public)
            .ok_or_else(|| {
                CtlError::new("unknown_command", format!("no command named `{topic}`"))
            })?;
        listing["commands"] = json!([spec.to_json()]);
    }
    Ok(listing)
}

#[cfg(test)]
pub(crate) mod sessions_layout_support;

#[cfg(test)]
#[path = "still_running_hint_tests.rs"]
mod still_running_hint_tests;

#[cfg(test)]
#[path = "review_round2_tests.rs"]
mod review_round2_tests;

#[cfg(test)]
#[path = "security_round1_tests.rs"]
mod security_round1_tests;

#[cfg(test)]
#[path = "review_round1_tests.rs"]
mod review_round1_tests;

#[cfg(test)]
#[path = "execute_tests.rs"]
mod execute_tests;

#[cfg(test)]
#[path = "list_shape_tests.rs"]
mod list_shape_tests;

#[cfg(test)]
#[path = "execute_open_tests.rs"]
mod execute_open_tests;

#[cfg(test)]
#[path = "execute_audit_tests.rs"]
mod execute_audit_tests;

#[cfg(test)]
#[path = "execute_security2_tests.rs"]
mod execute_security2_tests;

#[cfg(test)]
#[path = "execute_sessions_tests.rs"]
mod execute_sessions_tests;

#[cfg(test)]
#[path = "budget_tests.rs"]
mod budget_tests;

#[cfg(test)]
#[path = "integrations_budget_tests.rs"]
mod integrations_budget_tests;

/// An unreadable row fails closed: the user is asked rather than the relaunch assumed benign.
pub(crate) fn open_escalates(
    found: anyhow::Result<Option<crate::models::Session>>,
    live: bool,
) -> bool {
    if live {
        return false;
    }
    match found {
        Ok(Some(session)) => session
            .launch_options
            .as_ref()
            .is_some_and(crate::mcp::worktree_sessions::launch_escalates),
        Ok(None) => false,
        Err(_) => true,
    }
}

#[cfg(test)]
mod security_round3_tests;

#[cfg(test)]
mod review_fixes_sec6_tests;

#[cfg(test)]
#[path = "archived_tests.rs"]
mod archived_tests;

#[cfg(test)]
#[path = "pr_guide_setting_tests.rs"]
mod pr_guide_setting_tests;
