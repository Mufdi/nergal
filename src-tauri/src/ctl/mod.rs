pub mod activity;
pub mod app_host;
pub mod authorize;
pub mod auto_approve;
pub mod bridge;
pub mod caller;
pub mod cancel;
pub mod client;
pub mod commands;
pub mod confirm_gate;
pub mod coverage;
pub mod host;
pub mod redact;
pub mod registry;
pub mod schema;
pub mod spawn_guard;

#[cfg(test)]
pub(crate) mod fake_host;

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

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
        }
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

#[derive(Default)]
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
    execute_with_peer(ctx, caller, params, cancel, None).await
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

#[allow(dead_code)]
pub async fn execute_over(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    params: &Value,
    cancel: cancel::CancelToken,
    peer: Option<String>,
    _transport: Transport,
) -> Value {
    execute_with_peer(ctx, caller, params, cancel, peer).await
}

/// `peer` is the description captured when the connection was accepted; without one the
/// peer is described now.
pub async fn execute_with_peer(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    params: &Value,
    mut cancel: cancel::CancelToken,
    peer: Option<String>,
) -> Value {
    let started = Instant::now();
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
    let result = match spec {
        Some(spec) => run_call(ctx, caller, spec, &args, &mut cancel, &mut audit).await,
        None => Err(
            CtlError::new("unknown_command", format!("no command named `{command}`"))
                .with_hint("run `nergal ctl help` to list the commands"),
        ),
    };

    let (outcome, error_reason) = match &result {
        Ok(_) => ("ok", None),
        Err(_) if audit.cancelled => ("cancelled", Some("confirmation_cancelled")),
        Err(e) => (outcome_for(e.reason), Some(e.reason)),
    };
    let confirmation = audit
        .confirmation
        .unwrap_or(authorize::Confirmation::NotNeeded);
    let recorded = activity::record(
        &ctx.db,
        &*ctx.ctl.host,
        ActivityEntry {
            id: 0,
            ts_ms: auto_approve::now_ms(),
            transport: "cli".into(),
            caller_kind: match caller.kind() {
                crate::mcp::CallerKind::Session => "session",
                crate::mcp::CallerKind::External => "external",
            }
            .into(),
            caller_session_id: caller.session.clone(),
            caller_label: redact::bounded_label(&caller.label),
            command: command.clone(),
            args_summary: redact::args_summary(&command, &args),
            destructive: audit.destructive,
            confirmation: confirmation.as_str().into(),
            outcome: outcome.into(),
            error_reason: error_reason.map(str::to_string),
            duration_ms: i64::try_from(started.elapsed().as_millis()).unwrap_or(i64::MAX),
        },
    );
    let peer = peer.or_else(|| {
        caller
            .peer_pid
            .map(|pid| caller::peer_description(pid, &*ctx.ctl.proc_info))
    });
    if let (Some(id), Some(peer)) = (recorded, peer)
        && let Err(e) = ctx.with_db(|db| db.set_agent_activity_peer(id, &peer))
    {
        tracing::warn!("agent activity peer not recorded: {e:#}");
    }

    match result {
        Ok(value) => json!({"ok": true, "command": command, "result": value}),
        Err(error) => error_envelope(&command, &error),
    }
}

async fn run_call(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    spec: &'static registry::CommandSpec,
    args: &Value,
    cancel: &mut cancel::CancelToken,
    audit: &mut Audit,
) -> Result<Value, CtlError> {
    schema::validate(&(spec.args_schema)(), args)
        .map_err(|message| CtlError::new("invalid_args", message))?;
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
    let (confirm, confirmation_if_run) = match authorize::decide(spec, args, stored) {
        authorize::Decision::Refuse(error) => return Err(error),
        authorize::Decision::Run {
            destructive,
            confirm,
            confirmation_if_run,
        } => {
            let relaunches_escalated =
                !destructive && spec.name == "session.open" && session_open_escalates(ctx, args);
            if relaunches_escalated {
                audit.destructive = true;
                if stored.free_mode {
                    (false, authorize::Confirmation::FreeMode)
                } else {
                    (true, authorize::Confirmation::Confirmed)
                }
            } else {
                audit.destructive = destructive;
                (confirm, confirmation_if_run)
            }
        }
    };

    if spec.precheck == Some(registry::Precheck::CreateWorktree) {
        if !ctx.ctl.host.frontend_ready() {
            return Err(CtlError::new(
                "frontend_unavailable",
                "the Nergal window is not ready",
            ));
        }
        commands::session::check_create(ctx, caller, args).await?;
    }

    let mut authorized = commands::agent_control::AuthorizedOn::default();
    if confirm {
        let kind = if spec.name == "agent-control.set" {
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
            args_pretty: redact::confirm_args(args),
            why: format!(
                "{}\n{}",
                caller_identity(caller, &*ctx.ctl.proc_info),
                why_text(spec)
            ),
        };
        let outcome = ctx.ctl.host.confirm(prompt, CONFIRM_TIMEOUT, cancel).await;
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

    dispatch(ctx, caller, spec, args, authorized).await
}

/// Opening an inactive session relaunches it with the options it was stored with, the same
/// effect as a resume request, so it follows the same escalation rule.
fn session_open_escalates(ctx: &DaemonContext, args: &Value) -> bool {
    let Some(session_id) = args.get("session_id").and_then(Value::as_str) else {
        return false;
    };
    let live = ctx.agents.live_session_ids().contains(session_id);
    open_escalates(ctx.with_db(|db| db.find_session(session_id)), live)
}

/// An unreadable row fails closed: the user is asked rather than the relaunch assumed benign.
fn open_escalates(found: anyhow::Result<Option<crate::models::Session>>, live: bool) -> bool {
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
    authorized: commands::agent_control::AuthorizedOn,
) -> Result<Value, CtlError> {
    use commands::{agent_control, session, settings, workspace};
    match spec.name {
        "help" => help(ctx, args),
        "agent-control.status" => Ok(agent_control::status(ctx)),
        "agent-control.set" => agent_control::set(ctx, caller, args, authorized),
        "settings.list" => Ok(settings::list(&ctx.ctl.config)),
        "settings.get" => settings::get(&ctx.ctl.config, args),
        "settings.set" => settings::set(&ctx.ctl.config, &*ctx.ctl.side_effects, args),
        "workspace.list" => workspace::list(ctx),
        "session.list" => session::list(ctx, args).await,
        "session.create-worktree" => session::create_worktree(ctx, caller, args).await,
        "session.open" => session::open(ctx, args).await,
        "session.close" => session::close(ctx, args).await,
        "activity.list" => agent_control::activity_list(ctx, args),
        _ if spec.executor == registry::Executor::Frontend => {
            ctx.ctl
                .host
                .frontend_call(
                    spec.name,
                    args.clone(),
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
