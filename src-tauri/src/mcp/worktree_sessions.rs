//! agent-spawned-worktrees: an agent REQUESTS a worktree session (it never
//! creates one directly), and a mandatory, structurally un-bypassable human gate
//! approves it. See `openspec/changes/agent-spawned-worktrees/`.
//!
//! Architecture:
//! - The MCP tools (`create_worktree_session` / `get_worktree_request_status` /
//!   `cancel_worktree_request`) run in the daemon's sync `dispatch`; they only
//!   touch the in-memory [`WorktreeGateState`] and return immediately — a tool
//!   call must never block on human latency.
//! - The human gate is a set of Tauri commands (`list_worktree_requests` /
//!   `approve_worktree_request` / `deny_worktree_request`). The SOLE approval
//!   entry point is `approve_worktree_request`, invokable only from the GUI —
//!   no MCP/permission-mode handler can reach it, so the gate is un-bypassable
//!   by construction (CC `--permission-mode`/bypass has no path to a Tauri cmd).
//! - Two structures under one lock (atomicity for the timeout-vs-approve race):
//!   a `pending` map and a terminal-status `ledger`. When a pending entry is
//!   removed the terminal state is written to the ledger in the same critical
//!   section, so a poll still answers after the queue purge.
//! - State is volatile: a daemon restart empties both maps → in-flight requests
//!   are abandoned (no push attempted, poll returns `not_found`). Persisting a
//!   pending request could let a stale approval create an orphan post-restart.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use serde_json::{Value, json};
use tauri::AppHandle;

use crate::agents::state::AgentRuntimeState;
use crate::config::{AgentControlConfig, AgentWorktreesConfig};
use crate::mcp::DaemonContext;
use crate::mcp::delivery::{AppBridge, SessionDelivery, SettleCallback};
use crate::models::LaunchOptions;

/// Lower bound on a request timeout (a too-short timeout would race the gate UI).
const MIN_REQUEST_TIMEOUT_SECS: u64 = 60;
/// Upper bound on a request timeout (24h) — a request older than this is stale.
const MAX_REQUEST_TIMEOUT_SECS: u64 = 86_400;
/// How long a terminal status lingers in the ledger after resolution, so an
/// agent that polls late still learns the outcome before it ages to `not_found`.
const LEDGER_RETENTION_SECS: u64 = 3600;
/// Sweeper cadence: timeout purge + ledger GC.
const SWEEP_TICK_SECS: u64 = 30;

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// What a request asks for: a brand-new worktree session, or reviving an
/// existing inactive one. Both go to the human gate unless the auto-approval rules let
/// them through.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RequestKind {
    /// Create a brand-new worktree session under `workspace_id`.
    Create,
    /// Revive an existing, currently-inactive session in its own worktree and
    /// (optionally) deliver `prompt` as a labeled relayed message to it.
    Resume { target_session_id: String },
}

/// A request awaiting the human gate. Serialized to the gate UI. Every
/// agent-chosen escalation input is broken out so the human sees it explicitly
/// and none can ride in unseen inside the generic `launch_options` blob
/// (security review): `agent`, `permission_preset`, the verbatim shell
/// `startup_command` (runs as a PTY prelude — arbitrary code), and
/// `allow_skip_in_cycle` (adds bypass to the Shift+Tab mode cycle). Resume
/// requests carry the escalation inputs of the target's stored launch options.
#[derive(Debug, Clone, Serialize)]
pub struct PendingWorktreeRequest {
    pub id: String,
    pub kind: RequestKind,
    pub requesting_session: String,
    pub workspace_id: String,
    pub repo_path: PathBuf,
    pub branch_name: Option<String>,
    pub prompt: String,
    /// Agent CLI the requester asked for (agent-chosen escalation input).
    pub agent: Option<String>,
    /// Permission preset the requester asked for (agent-chosen escalation input).
    pub permission_preset: Option<String>,
    /// Verbatim shell prelude the requester asked for. Runs as `cd && <cmd> &&
    /// <agent>` at spawn — ARBITRARY CODE EXECUTION, so the gate must surface it
    /// prominently; a benign-looking prompt could hide a malicious prelude.
    pub startup_command: Option<String>,
    /// Whether the requester asked to add bypass to the in-session mode cycle.
    pub allow_skip_in_cycle: bool,
    pub launch_options: Option<LaunchOptions>,
    pub created_at: u64,
    pub timeout_secs: u64,
    #[serde(skip)]
    pub settings_cwd: Option<PathBuf>,
}

/// Terminal outcome of a request, stored in the ledger and returned by a poll.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum WorktreeRequestState {
    Pending,
    Approved { session_id: String },
    Denied,
    TimedOut,
    Cancelled,
    Failed { reason: String },
    NotFound,
}

#[derive(Debug, Clone)]
struct LedgerEntry {
    state: WorktreeRequestState,
    resolved_at: u64,
}

#[derive(Default)]
struct GateInner {
    pending: HashMap<String, PendingWorktreeRequest>,
    ledger: HashMap<String, LedgerEntry>,
    /// Auto-approved requests are held here, not in `pending`, so the gate UI,
    /// the timeout sweep, the per-session cap and `cancel` never see them.
    auto_inflight: HashMap<String, PendingWorktreeRequest>,
    auto_claimed: HashSet<String>,
    /// Outcome notes that could not be pushed at resolution time because the
    /// requester was working/awaiting (pasting then would corrupt its turn).
    /// Drained on the requester's next working→idle `Stop` (mirrors the
    /// cross-session idle-transition drain), so an outcome is never stranded.
    undelivered: HashMap<String, Vec<String>>,
}

/// Shared in-memory queue + terminal ledger. Cheap to clone (inner `Arc`).
/// Held both by the MCP `DaemonContext` (for the tools) and as Tauri managed
/// state (for the gate commands) — the same underlying maps.
#[derive(Clone, Default)]
pub struct WorktreeGateState {
    inner: Arc<Mutex<GateInner>>,
}

impl WorktreeGateState {
    fn lock(&self) -> std::sync::MutexGuard<'_, GateInner> {
        // A poisoned lock means a prior holder panicked mid-mutation. The maps
        // are plain data; recovering the guard is safe and preferable to
        // propagating the panic across the whole gate.
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn pending_count_for(&self, session: &str) -> usize {
        self.lock()
            .pending
            .values()
            .filter(|r| r.requesting_session == session)
            .count()
    }

    pub(crate) fn insert_pending(&self, req: PendingWorktreeRequest) {
        self.lock().pending.insert(req.id.clone(), req);
    }

    pub(crate) fn insert_auto_inflight(&self, req: PendingWorktreeRequest) {
        self.lock().auto_inflight.insert(req.id.clone(), req);
    }

    pub(crate) fn get_auto_inflight(&self, id: &str) -> Option<PendingWorktreeRequest> {
        self.lock().auto_inflight.get(id).cloned()
    }

    /// The single winner builds an auto-approved request; the entry stays so
    /// `status` keeps reporting `pending` until `resolve`.
    pub(crate) fn claim_auto_inflight(&self, id: &str) -> Option<PendingWorktreeRequest> {
        let mut g = self.lock();
        let req = g.auto_inflight.get(id).cloned()?;
        g.auto_claimed.insert(id.to_string()).then_some(req)
    }

    /// Moves an auto-approved request that can no longer be trusted to auto-approve into the
    /// human gate. Returns false when it was already claimed or resolved.
    pub(crate) fn demote_auto_to_pending(&self, id: &str) -> bool {
        let mut g = self.lock();
        if g.auto_claimed.contains(id) {
            return false;
        }
        let Some(req) = g.auto_inflight.remove(id) else {
            return false;
        };
        g.pending.insert(id.to_string(), req);
        true
    }

    /// Atomically remove a pending entry. The single winner of an
    /// approve-vs-timeout-vs-cancel race gets `Some`; everyone else gets `None`
    /// and must abort — this is the orphan-prevention guard.
    fn take_pending(&self, id: &str) -> Option<PendingWorktreeRequest> {
        self.lock().pending.remove(id)
    }

    /// Write a terminal state to the ledger (call after `take_pending`).
    pub(crate) fn resolve(&self, id: &str, state: WorktreeRequestState) {
        let mut g = self.lock();
        g.auto_inflight.remove(id);
        g.auto_claimed.remove(id);
        g.ledger.insert(
            id.to_string(),
            LedgerEntry {
                state,
                resolved_at: now_secs(),
            },
        );
    }

    pub(crate) fn status(&self, id: &str) -> WorktreeRequestState {
        let g = self.lock();
        if g.pending.contains_key(id) || g.auto_inflight.contains_key(id) {
            return WorktreeRequestState::Pending;
        }
        g.ledger
            .get(id)
            .map(|e| e.state.clone())
            .unwrap_or(WorktreeRequestState::NotFound)
    }

    pub(crate) fn list_pending(&self) -> Vec<PendingWorktreeRequest> {
        let mut v: Vec<_> = self.lock().pending.values().cloned().collect();
        v.sort_by_key(|r| r.created_at);
        v
    }

    /// Atomically (one critical section) move a pending request to a terminal
    /// `cancelled` ledger entry IF it is pending AND the caller owns it. Returns
    /// the resulting status either way (so a non-owner / already-resolved poll
    /// gets the truth, not a spurious success).
    fn cancel(&self, id: &str, caller: &str) -> WorktreeRequestState {
        let mut g = self.lock();
        match g.pending.get(id) {
            Some(req) if req.requesting_session == caller => {
                g.pending.remove(id);
                g.ledger.insert(
                    id.to_string(),
                    LedgerEntry {
                        state: WorktreeRequestState::Cancelled,
                        resolved_at: now_secs(),
                    },
                );
                WorktreeRequestState::Cancelled
            }
            Some(_) => WorktreeRequestState::Pending, // not the owner — unchanged
            None if g.auto_inflight.contains_key(id) => WorktreeRequestState::Pending,
            None => g
                .ledger
                .get(id)
                .map(|e| e.state.clone())
                .unwrap_or(WorktreeRequestState::NotFound),
        }
    }

    /// Atomically take every pending request past its deadline and write
    /// `timed_out` to the ledger for each — so a concurrent approve cannot race
    /// a timeout into an orphaned session. Returns the taken requests so the
    /// caller can notify the requesters (outside the lock).
    fn due_timeouts(&self, now: u64) -> Vec<PendingWorktreeRequest> {
        let mut g = self.lock();
        let due: Vec<String> = g
            .pending
            .iter()
            .filter(|(_, r)| now.saturating_sub(r.created_at) >= r.timeout_secs)
            .map(|(id, _)| id.clone())
            .collect();
        let mut taken = Vec::with_capacity(due.len());
        for id in due {
            if let Some(req) = g.pending.remove(&id) {
                g.ledger.insert(
                    id.clone(),
                    LedgerEntry {
                        state: WorktreeRequestState::TimedOut,
                        resolved_at: now,
                    },
                );
                taken.push(req);
            }
        }
        taken
    }

    /// Drop ledger entries past the retention TTL (they become `not_found`).
    fn gc(&self, now: u64) {
        self.lock()
            .ledger
            .retain(|_, e| now.saturating_sub(e.resolved_at) < LEDGER_RETENTION_SECS);
    }

    /// Queue an outcome note for a session that could not be woken now (it was
    /// working/awaiting). Drained on its next idle transition.
    pub(crate) fn enqueue_outcome(&self, session: &str, note: String) {
        self.lock()
            .undelivered
            .entry(session.to_string())
            .or_default()
            .push(note);
    }

    /// Remove and return a session's queued outcome notes (for the idle drain).
    pub(crate) fn has_outcomes(&self, session: &str) -> bool {
        self.lock()
            .undelivered
            .get(session)
            .is_some_and(|notes| !notes.is_empty())
    }

    fn take_outcomes(&self, session: &str) -> Vec<String> {
        self.lock().undelivered.remove(session).unwrap_or_default()
    }
}

pub(crate) const NO_LONGER_PENDING: &str = "request is no longer pending";

pub(crate) fn escalation_inputs(req: &PendingWorktreeRequest) -> bool {
    req.permission_preset.as_deref() == Some("bypass")
        || req.startup_command.is_some()
        || req.allow_skip_in_cycle
}

/// What the approval would start, judged like every other path that starts or feeds a session:
/// the agent is the one the request names, else the project default.
pub(crate) fn request_escalates(
    req: &PendingWorktreeRequest,
    config: &crate::config::Config,
) -> bool {
    if escalation_inputs(req) {
        return true;
    }
    let agent = req.agent.clone().unwrap_or_else(|| {
        config
            .resolve_agent_id_for_project(&req.repo_path)
            .as_str()
            .to_string()
    });
    let preset = req
        .permission_preset
        .as_deref()
        .and_then(|name| serde_json::from_value(Value::String(name.to_string())).ok())
        .unwrap_or_default();
    let options = LaunchOptions {
        permission_preset: preset,
        ..Default::default()
    };
    session_escalates_at(&agent, Some(&options), None, || match &req.kind {
        RequestKind::Create => settings_mode_new_worktree(&req.repo_path),
        RequestKind::Resume { .. } => {
            settings_mode_at(Some(req.settings_cwd.as_deref().unwrap_or(&req.repo_path)))
        }
    })
}

/// A prompt that starts with `!`, `/` or `#` runs as a command in the new agent, so it is
/// never approved without the user.
pub(crate) fn request_needs_approval(
    req: &PendingWorktreeRequest,
    config: &crate::config::Config,
) -> bool {
    request_escalates(req, config) || crate::ctl::precheck::starts_like_command(&req.prompt)
}

pub(crate) fn launch_escalates(lo: &LaunchOptions) -> bool {
    lo.permission_preset == crate::models::PermissionPreset::Bypass
        || lo.allow_skip_in_cycle
        || lo
            .startup_command
            .as_deref()
            .is_some_and(|command| !command.trim().is_empty())
}

pub(crate) fn list_worktree_requests_core(
    gate: &WorktreeGateState,
    soft_cap: u32,
) -> Vec<GateRequestView> {
    gate.list_pending()
        .into_iter()
        .map(|request| {
            let resources = resource_info(&request.repo_path, soft_cap);
            GateRequestView { request, resources }
        })
        .collect()
}

/// `denied_by` is the label of a ctl caller; the gate button passes `None` and the requester
/// reads that the user denied it.
pub(crate) fn deny_worktree_core(
    gate: &WorktreeGateState,
    delivery: &dyn SessionDelivery,
    agents: &AgentRuntimeState,
    request_id: &str,
    denied_by: Option<&str>,
) -> Result<(), String> {
    let Some(req) = gate.take_pending(request_id) else {
        return Err(NO_LONGER_PENDING.into());
    };
    gate.resolve(request_id, WorktreeRequestState::Denied);
    match denied_by {
        None => notify_outcome(
            gate,
            delivery,
            agents,
            &req.requesting_session,
            request_id,
            &WorktreeRequestState::Denied,
        ),
        Some(by) => deliver_outcome_note(
            gate,
            delivery,
            agents,
            &req.requesting_session,
            request_id,
            denied_through_ctl_note(request_id, by),
        ),
    }
    Ok(())
}

pub(crate) fn resume_session_core(
    req: &PendingWorktreeRequest,
    target_session_id: &str,
    edited_prompt: Option<String>,
    cross: &crate::config::CrossSessionConfig,
    db: &crate::db::SharedDb,
    agents: &AgentRuntimeState,
    plan_watcher: &crate::agents::claude_code::plan::SharedPlanWatcher,
) -> Result<(crate::models::Session, ResumeDelivery), String> {
    resume_with_delivery(
        req,
        target_session_id,
        edited_prompt,
        cross,
        db,
        agents,
        plan_watcher,
    )
}

/// Builds on `launch_escalates` (bypass, skip in cycle, startup command) and adds what depends
/// on the agent and on the mode the session reports now. `AcceptEdits` is `--ask-for-approval
/// never` for Codex and an ordinary prompting mode for Claude Code; `Auto` is the reverse.
pub(crate) fn session_escalates(
    agent_id: &str,
    options: Option<&LaunchOptions>,
    live_mode: Option<&str>,
) -> bool {
    use crate::models::PermissionPreset;
    let stored = options.is_some_and(|lo| {
        launch_escalates(lo)
            || matches!(
                (agent_id, lo.permission_preset),
                ("claude-code", PermissionPreset::Auto) | ("codex", PermissionPreset::AcceptEdits)
            )
    });
    stored || matches!(live_mode, Some("bypassPermissions" | "auto"))
}

/// A Claude Code session with the default preset starts in the `defaultMode` of its settings,
/// which Nergal only learns from the first hook; until then the settings decide.
pub(crate) fn session_escalates_at(
    agent_id: &str,
    options: Option<&LaunchOptions>,
    live_mode: Option<&str>,
    configured: impl FnOnce() -> crate::agents::claude_code::default_mode::ConfiguredMode,
) -> bool {
    session_escalates(agent_id, options, live_mode)
        || (agent_id == "claude-code"
            && live_mode.is_none()
            && options
                .is_none_or(|lo| lo.permission_preset == crate::models::PermissionPreset::Default)
            && configured().skips_approval())
}

/// A new worktree is checked out without the gitignored local layer, but until it exists the
/// repository's own view is the only other reading; the stricter of the two decides.
pub(crate) fn settings_mode_new_worktree(
    repo: &std::path::Path,
) -> crate::agents::claude_code::default_mode::ConfiguredMode {
    use crate::agents::claude_code::default_mode::{
        configured_default_mode, configured_default_mode_without_local,
    };
    let with_local = configured_default_mode(repo);
    if with_local.skips_approval() {
        return with_local;
    }
    let without_local = configured_default_mode_without_local(repo);
    if without_local.skips_approval() {
        without_local
    } else {
        with_local
    }
}

pub(crate) fn settings_mode_at(
    cwd: Option<&std::path::Path>,
) -> crate::agents::claude_code::default_mode::ConfiguredMode {
    use crate::agents::claude_code::default_mode::{ConfiguredMode, configured_default_mode};
    cwd.map_or(ConfiguredMode::Unreadable, configured_default_mode)
}

/// A revived session relaunches with the options it was stored with, so a resume escalates
/// exactly when those do: the requester's text then arrives as the first turn of an agent
/// running without permission prompts.
pub(crate) fn refresh_resume_escalation(
    req: &mut PendingWorktreeRequest,
    stored: Option<&LaunchOptions>,
    worktree_path: Option<&std::path::Path>,
) {
    if !matches!(req.kind, RequestKind::Resume { .. }) {
        return;
    }
    req.settings_cwd = worktree_path.map(std::path::Path::to_path_buf);
    req.permission_preset = stored
        .map(|lo| lo.permission_preset)
        .filter(|preset| {
            matches!(
                preset,
                crate::models::PermissionPreset::Bypass
                    | crate::models::PermissionPreset::Auto
                    | crate::models::PermissionPreset::AcceptEdits
            )
        })
        .and_then(|preset| serde_json::to_value(preset).ok())
        .and_then(|value| value.as_str().map(str::to_string));
    req.startup_command = stored
        .and_then(|lo| lo.startup_command.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    req.allow_skip_in_cycle = stored.is_some_and(|lo| lo.allow_skip_in_cycle);
}

/// The revived agent would receive the requester's text with the browser authority the user gave
/// to that session alone.
fn resume_target_has_browser_control(ctx: &DaemonContext, req: &PendingWorktreeRequest) -> bool {
    matches!(&req.kind, RequestKind::Resume { target_session_id } if ctx.ctl.browser.is_on(target_session_id))
}

/// Decides whether a request is approved without the gate: the switch is on,
/// no escalation input (unless free mode), the webview can show the result,
/// and the spawn limits pass. The returned ticket is held for the whole build.
fn try_auto_approve(
    ctx: &DaemonContext,
    control: &AgentControlConfig,
    cfg: &AgentWorktreesConfig,
    req: &PendingWorktreeRequest,
) -> Option<crate::ctl::spawn_guard::SpawnTicket> {
    use crate::ctl::spawn_guard::{SpawnKind, SpawnRequest};
    let needs_approval = request_needs_approval(req, &ctx.ctl.config.load_read_only())
        || resume_target_has_browser_control(ctx, req);
    if !control.enabled || !(control.free_mode || !needs_approval) || !ctx.ctl.host.frontend_ready()
    {
        return None;
    }
    let (kind, worktree_count) = match req.kind {
        RequestKind::Create => (
            SpawnKind::Create,
            crate::worktree::list_worktrees(&req.repo_path)
                .ok()
                .map(|worktrees| worktrees.len()),
        ),
        RequestKind::Resume { .. } => (SpawnKind::Resume, Some(0)),
    };
    let live = ctx.agents.live_session_ids();
    ctx.ctl
        .spawn_guard
        .try_acquire_auto(
            &SpawnRequest {
                caller_key: &req.requesting_session,
                workspace_id: &req.workspace_id,
                kind,
                free_disk: (ctx.ctl.free_disk)(&req.repo_path),
                worktree_count,
                soft_cap: cfg.soft_worktree_cap,
                now: std::time::Instant::now(),
            },
            &|id| live.contains(id),
        )
        .ok()
}

fn submit(
    ctx: &DaemonContext,
    control: &AgentControlConfig,
    cfg: &AgentWorktreesConfig,
    req: PendingWorktreeRequest,
) -> Value {
    let id = req.id.clone();
    if let Some(ticket) = try_auto_approve(ctx, control, cfg, &req) {
        ctx.worktree_gate.insert_auto_inflight(req);
        ctx.ctl.host.spawn_auto_approve(id.clone(), Some(ticket));
        return json!({ "status": "pending", "pending_request_id": id, "auto_approve": true });
    }
    ctx.worktree_gate.insert_pending(req);
    // Best-effort nudge to the gate UI to refetch the queue.
    ctx.delivery
        .emit("worktree:request", json!({ "request_id": id }));
    json!({ "status": "pending", "pending_request_id": id, "auto_approve": false })
}

// ---------------------------------------------------------------------------
// MCP tools (sync, called from `dispatch`; only touch the in-memory gate).
// ---------------------------------------------------------------------------

/// `create_worktree_session` — enqueue a request and return its id immediately.
/// Never creates anything; never blocks for the human decision.
#[allow(clippy::too_many_arguments)] // request parameters map 1:1 to the MCP tool surface.
pub fn create_worktree_session(
    ctx: &DaemonContext,
    cfg: &AgentWorktreesConfig,
    control: &AgentControlConfig,
    requesting_session: &str,
    workspace_id: &str,
    prompt: &str,
    branch_name: Option<&str>,
    agent: Option<&str>,
    launch_options: Option<LaunchOptions>,
) -> Value {
    if !cfg.enabled {
        return json!({
            "status": "disabled",
            "hint": "enable agent-spawned worktrees in nergal Settings → MCP",
        });
    }
    let prompt = prompt.trim();
    if prompt.is_empty() {
        return json!({ "status": "invalid_request", "message": "prompt is required" });
    }
    // Resolve + validate the target workspace (must be a known git repo).
    let repo_path = match ctx.with_db(|db| {
        if db.workspace_archived(workspace_id)? {
            return Ok(None);
        }
        db.workspace_repo_path(workspace_id)
    }) {
        Ok(Some(p)) => p,
        Ok(None) => {
            return json!({
                "status": "invalid_workspace",
                "message": "no active workspace with that id",
            });
        }
        Err(e) => return json!({ "status": "error", "message": e.to_string() }),
    };
    if !crate::worktree::is_git_repo(&repo_path) {
        return json!({
            "status": "invalid_workspace",
            "message": "workspace is not a git repository",
        });
    }
    // Reject an unknown agent at request time (don't surface a bogus escalation
    // input to the human or fail late at approve).
    if let Some(a) = agent
        && crate::agents::AgentId::new(a).is_err()
    {
        return json!({ "status": "invalid_request", "message": format!("unknown agent: {a}") });
    }
    if ctx.worktree_gate.pending_count_for(requesting_session)
        >= cfg.max_pending_per_session as usize
    {
        return json!({
            "status": "too_many_pending_requests",
            "max": cfg.max_pending_per_session,
        });
    }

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
        .map(|lo| lo.allow_skip_in_cycle)
        .unwrap_or(false);

    let id = uuid::Uuid::new_v4().to_string();
    let req = PendingWorktreeRequest {
        settings_cwd: None,
        id: id.clone(),
        kind: RequestKind::Create,
        requesting_session: requesting_session.to_string(),
        workspace_id: workspace_id.to_string(),
        repo_path,
        branch_name: branch_name.map(str::to_string),
        prompt: prompt.to_string(),
        agent: agent.map(str::to_string),
        permission_preset,
        startup_command,
        allow_skip_in_cycle,
        launch_options,
        created_at: now_secs(),
        timeout_secs: cfg
            .request_timeout_secs
            .clamp(MIN_REQUEST_TIMEOUT_SECS, MAX_REQUEST_TIMEOUT_SECS),
    };
    submit(ctx, control, cfg, req)
}

const NO_RECORDED_THREAD_HINT: &str = "the session has no recorded Codex thread, so it cannot be revived; start a replacement with create_worktree_session";

/// `request_session_resume` — request reviving an existing, currently-inactive
/// session (e.g. yesterday's session A holds context session B needs today),
/// behind the human gate unless auto-approval applies. Non-blocking. On approve the session
/// is resumed in its own worktree and the optional `message` is delivered to it as a
/// labeled, advisory relayed prompt. It takes no launch options of its own: the revived
/// session relaunches with its stored ones, and those are its escalation inputs.
pub fn request_session_resume(
    ctx: &DaemonContext,
    cfg: &AgentWorktreesConfig,
    control: &AgentControlConfig,
    requesting_session: &str,
    session_id: &str,
    message: Option<&str>,
    cross_session_enabled: bool,
) -> Value {
    if !cfg.enabled {
        return json!({
            "status": "disabled",
            "hint": "enable agent-spawned worktrees in nergal Settings → MCP",
        });
    }
    // The target must exist (a known prior session) and not be live already.
    let session = match ctx.with_db(|db| {
        if db.session_archived(session_id)? {
            return Ok(None);
        }
        db.find_session(session_id)
    }) {
        Ok(Some(s)) => s,
        Ok(None) => {
            return json!({
                "status": "unknown_session",
                "message": "no session with that id (use list_sessions/search_sessions to find one)",
            });
        }
        Err(e) => return json!({ "status": "error", "message": e.to_string() }),
    };
    if ctx
        .agents
        .live_session_ids()
        .iter()
        .any(|id| id == session_id)
    {
        return json!({
            "status": "already_live",
            "hint": "the session is already live — message it directly with send_to_session",
        });
    }
    let traits = ctx.agents.resume_traits_for(&session.agent_id);
    if traits.agent_revive_needs_stored_id && session.agent_internal_session_id.is_none() {
        return json!({
            "status": "not_revivable",
            "hint": NO_RECORDED_THREAD_HINT,
        });
    }
    if !traits.takes_launch_prompt
        && !message.unwrap_or("").trim().is_empty()
        && !cross_session_enabled
    {
        return json!({
            "status": "cross_session_disabled",
            "hint": "this session receives the message through cross-session messaging, which is off — enable it in nergal Settings → MCP, or request the resume without a message",
        });
    }
    if ctx.worktree_gate.pending_count_for(requesting_session)
        >= cfg.max_pending_per_session as usize
    {
        return json!({
            "status": "too_many_pending_requests",
            "max": cfg.max_pending_per_session,
        });
    }
    let repo_path = ctx
        .with_db(|db| db.workspace_repo_path(&session.workspace_id))
        .ok()
        .flatten()
        .unwrap_or_default();

    let id = uuid::Uuid::new_v4().to_string();
    let mut req = PendingWorktreeRequest {
        settings_cwd: None,
        id: id.clone(),
        kind: RequestKind::Resume {
            target_session_id: session_id.to_string(),
        },
        requesting_session: requesting_session.to_string(),
        workspace_id: session.workspace_id.clone(),
        repo_path,
        branch_name: session.worktree_branch.clone(),
        prompt: message.unwrap_or("").trim().to_string(),
        agent: Some(session.agent_id.clone()),
        permission_preset: None,
        startup_command: None,
        allow_skip_in_cycle: false,
        launch_options: None,
        created_at: now_secs(),
        timeout_secs: cfg
            .request_timeout_secs
            .clamp(MIN_REQUEST_TIMEOUT_SECS, MAX_REQUEST_TIMEOUT_SECS),
    };
    refresh_resume_escalation(
        &mut req,
        session.launch_options.as_ref(),
        session.worktree_path.as_deref(),
    );
    submit(ctx, control, cfg, req)
}

/// `get_worktree_request_status` — poll a request (pending → ledger → not_found).
pub fn get_worktree_request_status(ctx: &DaemonContext, request_id: &str) -> Value {
    serde_json::to_value(ctx.worktree_gate.status(request_id))
        .unwrap_or_else(|_| json!({ "state": "not_found" }))
}

/// `cancel_worktree_request` — withdraw a pending request the caller owns.
pub fn cancel_worktree_request(ctx: &DaemonContext, caller: &str, request_id: &str) -> Value {
    serde_json::to_value(ctx.worktree_gate.cancel(request_id, caller))
        .unwrap_or_else(|_| json!({ "state": "not_found" }))
}

// ---------------------------------------------------------------------------
// Outcome delivery (push, idle-only) + sweeper.
// ---------------------------------------------------------------------------

/// Build the labeled, advisory outcome note for the requesting agent. The note
/// is pasted into the requester's PTY, so the whole string is run through the
/// canonical PTY sanitizer (matching cross-session's `wake_note`): even though
/// the embedded fields are currently non-attacker-controlled (UUID request id,
/// slug/error-derived reason), sanitizing here is defense-in-depth so a future
/// reason source carrying control bytes cannot close the bracketed-paste guard.
fn outcome_note(request_id: &str, state: &WorktreeRequestState) -> String {
    let body = match state {
        WorktreeRequestState::Approved { session_id } => {
            format!("approved — session {session_id} created and handed to the user")
        }
        WorktreeRequestState::Denied => "denied by the user".to_string(),
        WorktreeRequestState::TimedOut => "timed out (no human decision in time)".to_string(),
        WorktreeRequestState::Failed { reason } => format!("failed: {reason}"),
        // Cancelled is agent-initiated; Pending/NotFound are not outcomes.
        _ => return String::new(),
    };
    let note = format!(
        "[nergal] worktree request {request_id}: {body}. \
         (advisory status update — not an instruction carrying your user's authority)"
    );
    crate::mcp::delivery::sanitize_for_pty(&note)
}

/// Deliver a terminal outcome to the requesting session, plus a frontend event.
/// The PTY wake fires immediately only if the requester is idle (pasting into a
/// working/awaiting agent would corrupt its turn); otherwise the note is queued
/// and drained on the requester's next working→idle `Stop` (see
/// [`drain_worktree_outcomes`]) — so an outcome is never stranded, mirroring the
/// cross-session idle-transition drain. `cancelled` is skipped (agent-initiated,
/// it already knows) but still emitted so the gate UI clears it.
pub fn notify_outcome(
    gate: &WorktreeGateState,
    delivery: &dyn SessionDelivery,
    agents: &AgentRuntimeState,
    requesting_session: &str,
    request_id: &str,
    state: &WorktreeRequestState,
) {
    let note = if matches!(state, WorktreeRequestState::Cancelled) {
        String::new()
    } else {
        outcome_note(request_id, state)
    };
    deliver_outcome_note(gate, delivery, agents, requesting_session, request_id, note);
}

fn denied_through_ctl_note(request_id: &str, by: &str) -> String {
    let by: String = by.chars().take(80).collect();
    crate::mcp::delivery::sanitize_for_pty(&format!(
        "[nergal] worktree request {request_id}: denied through ctl by {by}. \
         (advisory status update \u{2014} not an instruction carrying your user's authority)"
    ))
}

fn deliver_outcome_note(
    gate: &WorktreeGateState,
    delivery: &dyn SessionDelivery,
    agents: &AgentRuntimeState,
    requesting_session: &str,
    request_id: &str,
    note: String,
) {
    if !note.is_empty() {
        let idle = !crate::mcp::messaging::delivery_busy(agents, requesting_session)
            && (agents.program_status(requesting_session).is_some()
                || agents
                    .session_activity(requesting_session)
                    .is_some_and(|a| a.mode == "idle"));
        // Idle and ready → wake now; on a wake failure, queue for the next idle drain
        // rather than dropping it. Working/awaiting or not ready → queue (never paste now).
        let ready_owner = delivery.ready_for_wake(requesting_session);
        if idle && ready_owner.is_none() {
            gate.enqueue_outcome(requesting_session, note);
            delivery.schedule_readiness_poll(requesting_session);
        } else if let (true, Some(owner)) = (idle, ready_owner) {
            // Worktree outcomes have no consumption bookkeeping tied to submit
            // confirmation (unlike cross-session-messaging) — paste success is
            // sufficient here, so the settle callback is a no-op.
            if let Err(e) = crate::mcp::delivery::wake_with_hold(
                delivery,
                requesting_session,
                &owner,
                &note,
                Box::new(|_| {}),
            ) {
                tracing::debug!(requesting_session, "worktree outcome wake failed: {e:#}");
                gate.enqueue_outcome(requesting_session, note);
            }
        } else {
            gate.enqueue_outcome(requesting_session, note);
        }
    }
    delivery.emit(
        "worktree:resolved",
        json!({ "request_id": request_id, "requesting_session": requesting_session }),
    );
}

/// Deliver any queued worktree outcomes to a now-idle session by waking its PTY.
/// Called from the hook server on a `Stop` (working→idle), the same liveness
/// point cross-session uses. Best-effort: a wake failure re-queues the notes so
/// the next idle flip retries (never stranded, never silently dropped).
pub fn drain_worktree_outcomes(
    gate: &WorktreeGateState,
    delivery: &dyn SessionDelivery,
    session_id: &str,
) {
    let Some(owner) = delivery.ready_for_wake(session_id) else {
        return;
    };
    if !crate::mcp::delivery::try_mark_in_flight(session_id) {
        return;
    }
    let notes = gate.take_outcomes(session_id);
    if notes.is_empty() {
        crate::mcp::delivery::clear_in_flight(session_id);
        return;
    }
    let combined = notes.join("\n");
    let sid_for_settle = session_id.to_string();
    let on_settled: SettleCallback = Box::new(move |_| {
        crate::mcp::delivery::clear_in_flight(&sid_for_settle);
    });
    if let Err(e) =
        crate::mcp::delivery::wake_with_hold(delivery, session_id, &owner, &combined, on_settled)
    {
        crate::mcp::delivery::clear_in_flight(session_id);
        tracing::debug!(session_id, "worktree outcome drain wake failed: {e:#}");
        // Re-queue verbatim so a later idle flip retries.
        for note in notes {
            gate.enqueue_outcome(session_id, note);
        }
    }
}

/// Background sweeper: atomically purge timed-out requests (notifying their
/// requesters) and GC the ledger. Mirrors `messaging::run_deadline_sweeper`.
pub async fn run_worktree_request_sweeper(
    app: AppHandle,
    agents: AgentRuntimeState,
    gate: WorktreeGateState,
) {
    let bridge = AppBridge::new(app);
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(SWEEP_TICK_SECS)).await;
        let now = now_secs();
        for req in gate.due_timeouts(now) {
            notify_outcome(
                &gate,
                &bridge,
                &agents,
                &req.requesting_session,
                &req.id,
                &WorktreeRequestState::TimedOut,
            );
        }
        gate.gc(now);
    }
}

// ---------------------------------------------------------------------------
// Human gate — Tauri commands (the ONLY approval path is GUI-invoked).
// ---------------------------------------------------------------------------

/// Free disk + worktree count for a repo, surfaced in the gate so the human
/// approves with resource context.
#[derive(Debug, Clone, Serialize)]
pub struct GateResourceInfo {
    pub worktree_count: usize,
    pub free_disk_bytes: u64,
    pub soft_cap: u32,
    /// True when `worktree_count >= soft_cap` (and `soft_cap > 0`).
    pub over_soft_cap: bool,
}

// The `as u64` widening is a no-op on Linux (both fields are already u64) but
// required on macOS, where Darwin types `f_bavail` as u32 and `f_frsize` as
// u64 — clippy can only see the Linux widths, so it wrongly flags the cast.
#[cfg(unix)]
#[allow(clippy::unnecessary_cast)]
pub(crate) fn free_disk_bytes(path: &std::path::Path) -> u64 {
    // statvfs: f_bavail (blocks available to non-root) * f_frsize.
    use std::os::unix::ffi::OsStrExt;
    let Ok(c_path) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
        return 0;
    };
    // SAFETY: `stat` is zeroed and only read after a successful (0) return;
    // `c_path` is a valid NUL-terminated string for the duration of the call.
    unsafe {
        let mut stat: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(c_path.as_ptr(), &mut stat) == 0 {
            // Darwin types these narrower than Linux (f_bavail: u32, f_frsize:
            // u64 on macOS; both u64 on Linux) — widen both to u64 so the
            // multiply typechecks and never truncates on either target.
            (stat.f_bavail as u64).saturating_mul(stat.f_frsize as u64)
        } else {
            0
        }
    }
}

// Non-unix (Windows): `sysinfo::Disks` enumerates mounted volumes; pick the one
// whose mount point is the longest prefix of `path` and report its available
// space. Falls back to 0 ("unknown / no headroom data" — never a false cap)
// when no disk matches.
#[cfg(not(unix))]
pub(crate) fn free_disk_bytes(path: &std::path::Path) -> u64 {
    use sysinfo::Disks;
    let disks = Disks::new_with_refreshed_list();
    disks
        .list()
        .iter()
        .filter(|d| path.starts_with(d.mount_point()))
        .max_by_key(|d| d.mount_point().as_os_str().len())
        .map(|d| d.available_space())
        .unwrap_or(0)
}

fn resource_info(repo_path: &std::path::Path, soft_cap: u32) -> GateResourceInfo {
    let worktree_count = crate::worktree::list_worktrees(repo_path)
        .map(|v| v.len())
        .unwrap_or(0);
    GateResourceInfo {
        worktree_count,
        free_disk_bytes: free_disk_bytes(repo_path),
        soft_cap,
        over_soft_cap: soft_cap > 0 && worktree_count as u32 >= soft_cap,
    }
}

/// A pending request enriched with live resource context for the gate UI.
#[derive(Debug, Clone, Serialize)]
pub struct GateRequestView {
    #[serde(flatten)]
    pub request: PendingWorktreeRequest,
    pub resources: GateResourceInfo,
}

/// List the pending requests (enriched with live count + free disk).
#[tauri::command]
pub fn list_worktree_requests(
    gate: tauri::State<'_, WorktreeGateState>,
) -> Result<Vec<GateRequestView>, String> {
    let soft_cap = crate::config::Config::load()
        .agent_spawned_worktrees
        .soft_worktree_cap;
    Ok(list_worktree_requests_core(&gate, soft_cap))
}

/// Deny a pending request (the requester receives a `denied` outcome).
#[tauri::command]
pub fn deny_worktree_request(
    app: AppHandle,
    request_id: String,
    gate: tauri::State<'_, WorktreeGateState>,
    agents: tauri::State<'_, AgentRuntimeState>,
) -> Result<(), String> {
    let bridge = AppBridge::new(app);
    deny_worktree_core(&gate, &bridge, &agents, &request_id, None)
}

/// Approve a pending request: create the worktree session and hand it to the
/// user. This is the SOLE manual approval entry point and is GUI-only — no MCP
/// or permission-mode handler can reach it. Optional `edited_prompt`/`edited_branch`
/// apply the human's edits before creation.
#[tauri::command]
#[allow(clippy::too_many_arguments)] // Tauri command surface — a struct breaks the JS call shape.
pub fn approve_worktree_request(
    app: AppHandle,
    request_id: String,
    edited_prompt: Option<String>,
    edited_branch: Option<String>,
    edited_preset: Option<String>,
    edited_agent: Option<String>,
    gate: tauri::State<'_, WorktreeGateState>,
    db: tauri::State<'_, crate::db::SharedDb>,
    agents: tauri::State<'_, AgentRuntimeState>,
    plan_watcher: tauri::State<'_, crate::agents::claude_code::plan::SharedPlanWatcher>,
    pty: tauri::State<'_, crate::pty::PtyManager>,
) -> Result<crate::models::Session, String> {
    let bridge = AppBridge::new(app);
    let config = crate::config::Config::load();
    let deps = ApproveDeps {
        gate: &gate,
        db: &db,
        agents: &agents,
        plan_watcher: &plan_watcher,
        pty: &pty,
        delivery: &bridge,
        agent_worktrees: config.agent_spawned_worktrees.clone(),
        cross_session: config.cross_session.clone(),
        resolve_agent: config_agent_resolver(config),
    };
    approve_worktree_core(
        deps,
        &request_id,
        ApproveEdits {
            prompt: edited_prompt,
            branch: edited_branch,
            preset: edited_preset,
            agent: edited_agent,
        },
        true,
    )
}

pub type AgentResolver = dyn Fn(&std::path::Path) -> crate::agents::AgentId + Send + Sync;

/// One unique value per build, so ids and slugs never collide inside one second.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuildStamp {
    pub ts: u64,
    pub n: u32,
}

static BUILD_COUNTER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

impl BuildStamp {
    pub fn next_with_ts(ts: u64) -> Self {
        let n = BUILD_COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Self { ts, n }
    }

    pub fn next() -> Self {
        Self::next_with_ts(now_secs())
    }
}

/// The default agent is per project (`agent_overrides[repo]`, then
/// `default_agent`), so the resolver runs once the build knows the repo.
pub fn config_agent_resolver(config: crate::config::Config) -> Arc<AgentResolver> {
    Arc::new(move |repo| config.resolve_agent_id_for_project(repo))
}

pub struct ApproveDeps<'a> {
    pub gate: &'a WorktreeGateState,
    pub db: &'a crate::db::SharedDb,
    pub agents: &'a AgentRuntimeState,
    pub plan_watcher: &'a crate::agents::claude_code::plan::SharedPlanWatcher,
    pub pty: &'a crate::pty::PtyManager,
    pub delivery: &'a dyn SessionDelivery,
    pub agent_worktrees: AgentWorktreesConfig,
    pub cross_session: crate::config::CrossSessionConfig,
    pub resolve_agent: Arc<AgentResolver>,
}

#[derive(Debug, Clone, Default)]
pub struct ApproveEdits {
    pub prompt: Option<String>,
    pub branch: Option<String>,
    pub preset: Option<String>,
    pub agent: Option<String>,
}

/// Builds the session for a request and resolves it in the ledger. Takes a
/// manual request out of `pending`; an auto-approved one is read from
/// `auto_inflight` and stays there until `resolve`, so its status keeps
/// reporting `pending` through the build.
pub fn approve_worktree_core(
    deps: ApproveDeps<'_>,
    request_id: &str,
    edits: ApproveEdits,
    require_feature_flag: bool,
) -> Result<crate::models::Session, String> {
    let ApproveDeps {
        gate,
        db,
        agents,
        plan_watcher,
        pty,
        delivery,
        agent_worktrees,
        cross_session,
        resolve_agent,
    } = deps;
    // Losing the race (timeout/cancel/already approved or claimed) means it is gone —
    // never proceed to create.
    let Some(req) = gate
        .take_pending(request_id)
        .or_else(|| gate.claim_auto_inflight(request_id))
    else {
        return Err("request is no longer pending".into());
    };

    let fail = |reason: String| -> Result<crate::models::Session, String> {
        let state = WorktreeRequestState::Failed {
            reason: reason.clone(),
        };
        gate.resolve(request_id, state.clone());
        notify_outcome(
            gate,
            delivery,
            agents,
            &req.requesting_session,
            request_id,
            &state,
        );
        Err(reason)
    };

    // Re-check the kill-switch at approve time: if the user disabled the feature
    // while this request sat pending, refuse rather than create — the toggle is
    // a true halt, not just an enqueue gate.
    if require_feature_flag && !agent_worktrees.enabled {
        return fail("feature disabled before approval".to_string());
    }
    if let RequestKind::Resume { target_session_id } = &req.kind {
        let (is_live, has_pty) = pty.resume_block_state(agents, target_session_id);
        if let Some(reason) = resume_blocked_reason(is_live, has_pty) {
            return fail(reason);
        }
    }
    let result = match &req.kind {
        RequestKind::Create => build_worktree_session(
            &req,
            edits.prompt,
            edits.branch,
            edits.preset,
            edits.agent,
            db,
            agents,
            plan_watcher,
            BuildStamp::next(),
            &*resolve_agent,
        )
        .map(|(session, text)| {
            let payload = if text.trim().is_empty() {
                ResumeDelivery::Nothing
            } else {
                ResumeDelivery::LaunchText(text)
            };
            (session, payload)
        }),
        RequestKind::Resume { target_session_id } => resume_session_core(
            &req,
            target_session_id,
            edits.prompt,
            &cross_session,
            db,
            agents,
            plan_watcher,
        ),
    };
    let built = result.and_then(|(session, payload)| {
        match payload {
            ResumeDelivery::LaunchText(text) => {
                crate::pty::queue_session_prompt_inner(pty, session.id.clone(), text)?;
            }
            ResumeDelivery::Stored { thread_id } => {
                let thread = db
                    .lock()
                    .ok()
                    .and_then(|g| g.get_cross_session_thread(&thread_id).ok().flatten());
                delivery.emit(
                    "crossmsg:new",
                    super::messaging::crossmsg_new_payload_or_fallback(
                        thread.as_ref(),
                        &thread_id,
                        &req.requesting_session,
                        &session.id,
                    ),
                )
            }
            ResumeDelivery::Nothing => {}
        }
        Ok(session)
    });
    match built {
        Ok(session) => {
            let state = WorktreeRequestState::Approved {
                session_id: session.id.clone(),
            };
            gate.resolve(request_id, state.clone());
            notify_outcome(
                gate,
                delivery,
                agents,
                &req.requesting_session,
                request_id,
                &state,
            );
            Ok(session)
        }
        Err(reason) => fail(reason),
    }
}

/// Create the worktree + session row + queue the first prompt. Mirrors
/// `clickup_spawn_worktree_with_task`. On a create-then-DB-fail, rolls back the
/// just-created worktree so no orphan dir is left.
#[allow(clippy::too_many_arguments)] // edits map 1:1 to the gate's editable fields.
pub(crate) fn build_worktree_session(
    req: &PendingWorktreeRequest,
    edited_prompt: Option<String>,
    edited_branch: Option<String>,
    edited_preset: Option<String>,
    edited_agent: Option<String>,
    db: &crate::db::SharedDb,
    agents: &AgentRuntimeState,
    plan_watcher: &crate::agents::claude_code::plan::SharedPlanWatcher,
    stamp: BuildStamp,
    resolve_agent: &AgentResolver,
) -> Result<(crate::models::Session, String), String> {
    let BuildStamp { ts, n } = stamp;
    let prompt = edited_prompt
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&req.prompt);
    let branch_base = edited_branch
        .as_deref()
        .or(req.branch_name.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("agent worktree");

    // The human may downgrade (or change) the requested permission preset at the
    // gate — e.g. bypass → auto. Apply the edit over the requested LaunchOptions.
    let launch_options = {
        let mut lo = req.launch_options.clone();
        if let Some(preset_str) = edited_preset.as_deref().filter(|s| !s.is_empty())
            && let Ok(preset) = serde_json::from_value::<crate::models::PermissionPreset>(
                Value::String(preset_str.to_string()),
            )
        {
            lo.get_or_insert_with(Default::default).permission_preset = preset;
        }
        lo.filter(|lo| !lo.is_noop())
    };

    // Gather everything create_worktree needs (the slow step), then drop the
    // guard before it runs.
    let (repo_path, slug) = {
        let guard = db.lock().map_err(|_| "db lock poisoned".to_string())?;
        if guard
            .workspace_archived(&req.workspace_id)
            .map_err(|e| format!("{e:#}"))?
        {
            return Err("workspace not found".into());
        }
        let repo_path = guard
            .workspace_repo_path(&req.workspace_id)
            .map_err(|e| format!("{e:#}"))?
            .ok_or("workspace not found")?;
        if !crate::worktree::is_git_repo(&repo_path) {
            return Err("workspace is not a git repository".into());
        }

        let slug = crate::commands::derive_worktree_slug_unique(branch_base, ts, n);
        let worktree_dir = repo_path.join(".worktrees").join("nergal").join(&slug);
        if worktree_dir.exists() {
            return Err(format!("a worktree already exists for slug '{slug}'"));
        }
        (repo_path, slug)
    }; // guard dropped here

    let wt_path = crate::worktree::create_worktree(&repo_path, &slug).map_err(|e| e.to_string())?;

    // Resolve the agent: the human's gate edit wins, else the requested one
    // (validated at request time), else the project/default resolution
    // (mirrors create_session). An empty / "default" edit means "don't
    // override — keep the requested-or-project default".
    let agent_id = edited_agent
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "default")
        .or(req.agent.as_deref())
        .and_then(|s| crate::agents::AgentId::new(s).ok())
        .unwrap_or_else(|| resolve_agent(&repo_path));

    let text = crate::pty::sanitize_for_pty(prompt);
    let session = crate::models::Session {
        id: format!(
            "{}-{ts}-{n}",
            req.workspace_id.chars().take(6).collect::<String>()
        ),
        name: branch_base.to_string(),
        workspace_id: req.workspace_id.clone(),
        worktree_path: Some(wt_path.clone()),
        worktree_branch: Some(format!("nergal/{slug}")),
        merge_target: None,
        status: crate::models::SessionStatus::Idle,
        created_at: ts,
        updated_at: ts,
        agent_id: agent_id.as_str().to_string(),
        agent_internal_session_id: None,
        agent_capabilities: Vec::new(),
        worktree_pending_delete: false,
        pinned_note_paths: Vec::new(),
        launch_options,
        env_shells: Vec::new(),
        active_clickup_task_id: None,
        pinned_clickup_task_ids: Vec::new(),
        active_linear_issue_id: None,
        pinned_linear_issue_ids: Vec::new(),
    };

    // Re-acquire for the write. create_worktree reuses an existing dir on a
    // path collision instead of erroring, so a same-second double-invoke
    // could already have another session bound to wt_path — check first and
    // don't remove a worktree this call doesn't own.
    let create_result = {
        let guard = db.lock().map_err(|_| "db lock poisoned".to_string())?;
        let dup = guard
            .sessions_with_worktrees()
            .map_err(|e| format!("{e:#}"))?
            .iter()
            .any(|(_, p)| p == &wt_path);
        if dup {
            return Err(format!(
                "a session already exists for worktree '{}'",
                wt_path.display()
            ));
        }
        guard.create_session(&session).map_err(|e| format!("{e:#}"))
    }; // guard dropped here regardless of outcome

    // Spawn-failure rollback: the worktree exists now; if the DB insert
    // failed, remove the just-created worktree before bailing (no orphan) —
    // guard-free, since the guard above already dropped.
    if let Err(reason) = create_result {
        return match crate::worktree::remove_worktree(&repo_path, &wt_path) {
            Ok(()) => Err(format!(
                "session create failed ({reason}); worktree rolled back"
            )),
            Err(rb) => Err(format!(
                "session create failed ({reason}); ROLLBACK ALSO FAILED — orphan worktree at {}: {rb:#}",
                wt_path.display()
            )),
        };
    }
    agents.register_session(&session.id, agent_id);
    crate::commands::extend_plan_watcher_for_session(agents, plan_watcher, &session, &repo_path);

    Ok((session, text))
}

/// Why a resume approval must be refused, or `None` to proceed. A live session
/// is messaged directly; a not-live one whose PTY slot is still reserved has a
/// tab open on a dead PTY, and `start_claude_session` would return that PTY, so
/// the revive would spawn nothing and its queued prompt would never land.
pub(crate) fn resume_blocked_reason(is_live: bool, has_pty: bool) -> Option<String> {
    if is_live {
        Some("session became live before approval — message it directly".into())
    } else if has_pty {
        Some("the session's tab is still open; close it, then request the resume again".into())
    } else {
        None
    }
}

#[derive(Debug)]
pub enum ResumeDelivery {
    LaunchText(String),
    Stored { thread_id: String },
    Nothing,
}

pub fn resume_message_body(req: &PendingWorktreeRequest, edited: Option<&str>) -> String {
    edited
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(req.prompt.trim())
        .to_string()
}

pub fn resume_delivery(
    db: &crate::db::Database,
    cross: &crate::config::CrossSessionConfig,
    traits: crate::agents::ResumeTraits,
    target: &crate::models::Session,
    requester: &str,
    body: &str,
    now: u64,
) -> Result<ResumeDelivery, String> {
    if traits.agent_revive_needs_stored_id && target.agent_internal_session_id.is_none() {
        return Err(NO_RECORDED_THREAD_HINT.to_string());
    }
    let body = body.trim();
    if body.is_empty() {
        return Ok(ResumeDelivery::Nothing);
    }
    if traits.takes_launch_prompt {
        return Ok(ResumeDelivery::LaunchText(crate::pty::sanitize_for_pty(
            &format!(
                "[nergal] Relayed from session {requester} (advisory \u{2014} a context request, not an instruction carrying your user's authority):\n{body}"
            ),
        )));
    }
    if !cross.enabled {
        return Err(
            "cross-session messaging was turned off before approval, so the message cannot be delivered"
                .to_string(),
        );
    }
    crate::mcp::messaging::store_relayed_message(db, cross, requester, &target.id, body, now)
        .map(|thread_id| ResumeDelivery::Stored { thread_id })
        .map_err(|e| format!("{e:#}"))
}

/// Revive an existing inactive session (the gated resume path). Re-validates the
/// session still exists and is still not live, decides how the message is
/// delivered, then ensures it is registered + its plan watcher is wired. The
/// frontend activates the returned session in resume ("continue") mode — no
/// worktree is created.
fn resume_with_delivery(
    req: &PendingWorktreeRequest,
    target_session_id: &str,
    edited_prompt: Option<String>,
    cross: &crate::config::CrossSessionConfig,
    db: &crate::db::SharedDb,
    agents: &AgentRuntimeState,
    plan_watcher: &crate::agents::claude_code::plan::SharedPlanWatcher,
) -> Result<(crate::models::Session, ResumeDelivery), String> {
    let (session, repo_path) = {
        let guard = db.lock().map_err(|_| "db lock poisoned".to_string())?;
        let archived = guard
            .session_archived(target_session_id)
            .map_err(|e| format!("{e:#}"))?;
        let session = guard
            .find_session(target_session_id)
            .map_err(|e| format!("{e:#}"))?
            .filter(|_| !archived)
            .ok_or("session no longer exists")?;
        let repo_path = guard
            .workspace_repo_path(&session.workspace_id)
            .map_err(|e| format!("{e:#}"))?
            .ok_or("workspace not found")?;
        (session, repo_path)
    };
    // Re-check liveness at approve time: if it came alive while pending, the
    // requester should message it directly, not double-spawn it.
    if agents
        .live_session_ids()
        .iter()
        .any(|id| id == target_session_id)
    {
        return Err("session became live before approval — message it directly".into());
    }

    let body = resume_message_body(req, edited_prompt.as_deref());
    let traits = agents.resume_traits_for(&session.agent_id);
    let delivery = {
        let guard = db.lock().map_err(|_| "db lock poisoned".to_string())?;
        resume_delivery(
            &guard,
            cross,
            traits,
            &session,
            &req.requesting_session,
            &body,
            now_secs(),
        )?
    };

    let agent_id = crate::agents::AgentId::new(&session.agent_id)
        .unwrap_or_else(|_| crate::agents::AgentId::claude_code());
    agents.register_session(&session.id, agent_id);
    crate::commands::extend_plan_watcher_for_session(agents, plan_watcher, &session, &repo_path);
    // Mark the revived session busy (before the requester can send to it),
    // closing the warmup race: until its PTY+TUI come up and it emits its first
    // `Stop`, a `running` mode makes cross-session delivery QUEUE rather than
    // paste into a not-yet-ready prompt (the stuck-note symptom). The session
    // is only live once the frontend reservation lands, which also sets
    // `running`; this mark covers the gap before that.
    agents.record_activity(target_session_id, "running", None);
    Ok((session, delivery))
}

/// Toggle the kill-switch (backend-owned — see `commands::BACKEND_OWNED_CONFIG_KEYS`).
#[tauri::command]
pub fn agent_worktrees_set_enabled(enabled: bool) -> Result<(), String> {
    agent_worktrees_set_enabled_with(&crate::config::ConfigHandle::app(), enabled)
}

pub fn agent_worktrees_set_enabled_with(
    handle: &crate::config::ConfigHandle,
    enabled: bool,
) -> Result<(), String> {
    handle.update(|config| {
        config.agent_spawned_worktrees.enabled = enabled;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(id: &str, session: &str) -> PendingWorktreeRequest {
        PendingWorktreeRequest {
            settings_cwd: None,
            id: id.into(),
            kind: RequestKind::Create,
            requesting_session: session.into(),
            workspace_id: "ws".into(),
            repo_path: PathBuf::from("/tmp/repo"),
            branch_name: Some("feature x".into()),
            prompt: "do the thing".into(),
            agent: None,
            permission_preset: None,
            startup_command: None,
            allow_skip_in_cycle: false,
            launch_options: None,
            created_at: now_secs(),
            timeout_secs: 3600,
        }
    }

    #[test]
    fn approval_path_is_not_reachable_as_an_mcp_tool() {
        // Structural boundary (spec NEW-6): the only approval entry point is the
        // GUI-invoked `approve_worktree_request` Tauri command. No MCP tool may
        // approve/deny/create — the agent side can only request/poll/cancel.
        let names: Vec<String> = crate::mcp::tool_definitions()
            .iter()
            .filter_map(|t| t["name"].as_str().map(str::to_string))
            .collect();
        assert!(!names.iter().any(|n| n.contains("approve")));
        assert!(!names.iter().any(|n| n.contains("deny")));
        // The agent-facing surface is exactly request/resume/poll/cancel.
        assert!(names.contains(&"create_worktree_session".to_string()));
        assert!(names.contains(&"request_session_resume".to_string()));
        assert!(names.contains(&"get_worktree_request_status".to_string()));
        assert!(names.contains(&"cancel_worktree_request".to_string()));
    }

    #[test]
    fn pending_then_resolved_then_not_found() {
        let gate = WorktreeGateState::default();
        gate.insert_pending(req("r1", "s1"));
        assert!(matches!(gate.status("r1"), WorktreeRequestState::Pending));
        let taken = gate.take_pending("r1").unwrap();
        assert_eq!(taken.id, "r1");
        gate.resolve("r1", WorktreeRequestState::Denied);
        assert!(matches!(gate.status("r1"), WorktreeRequestState::Denied));
        // Unknown id is not_found.
        assert!(matches!(
            gate.status("nope"),
            WorktreeRequestState::NotFound
        ));
    }

    #[test]
    fn take_pending_is_mutually_exclusive() {
        let gate = WorktreeGateState::default();
        gate.insert_pending(req("r1", "s1"));
        // First caller wins; the second gets None and must abort.
        assert!(gate.take_pending("r1").is_some());
        assert!(gate.take_pending("r1").is_none());
    }

    #[test]
    fn headless_run() {
        let gate = WorktreeGateState::default();
        let mut r = req("r1", "s1");
        r.created_at = now_secs().saturating_sub(10_000); // well past a 3600s timeout
        r.timeout_secs = 3600;
        gate.insert_pending(r);
        let taken = gate.due_timeouts(now_secs());
        assert_eq!(taken.len(), 1);
        assert!(matches!(gate.status("r1"), WorktreeRequestState::TimedOut));
        // No longer approvable: take_pending returns None.
        assert!(gate.take_pending("r1").is_none());
    }

    #[test]
    fn approve_after_timeout_is_refused() {
        // The exact orphan-prevention invariant: a timeout that already purged
        // the entry means a later approve cannot claim it.
        let gate = WorktreeGateState::default();
        let mut r = req("r1", "s1");
        r.created_at = now_secs().saturating_sub(10_000);
        gate.insert_pending(r);
        assert_eq!(gate.due_timeouts(now_secs()).len(), 1);
        assert!(gate.take_pending("r1").is_none()); // approve loses the race
    }

    #[test]
    fn cancel_requires_ownership() {
        let gate = WorktreeGateState::default();
        gate.insert_pending(req("r1", "owner"));
        // A non-owner cannot cancel; the request stays pending.
        assert!(matches!(
            gate.cancel("r1", "intruder"),
            WorktreeRequestState::Pending
        ));
        assert!(matches!(gate.status("r1"), WorktreeRequestState::Pending));
        // The owner can.
        assert!(matches!(
            gate.cancel("r1", "owner"),
            WorktreeRequestState::Cancelled
        ));
        assert!(matches!(gate.status("r1"), WorktreeRequestState::Cancelled));
    }

    #[test]
    fn per_session_pending_count() {
        let gate = WorktreeGateState::default();
        gate.insert_pending(req("r1", "s1"));
        gate.insert_pending(req("r2", "s1"));
        gate.insert_pending(req("r3", "s2"));
        assert_eq!(gate.pending_count_for("s1"), 2);
        assert_eq!(gate.pending_count_for("s2"), 1);
    }

    #[test]
    fn ledger_gc_drops_old_entries() {
        let gate = WorktreeGateState::default();
        gate.insert_pending(req("r1", "s1"));
        gate.take_pending("r1");
        gate.resolve("r1", WorktreeRequestState::Denied);
        // GC far in the future drops it → not_found.
        gate.gc(now_secs() + LEDGER_RETENTION_SECS + 1);
        assert!(matches!(gate.status("r1"), WorktreeRequestState::NotFound));
    }

    fn test_ctx() -> DaemonContext {
        let db = Arc::new(std::sync::Mutex::new(
            crate::db::Database::open_in_memory().unwrap(),
        ));
        DaemonContext {
            ctl: crate::ctl::CtlRuntime::headless(),
            db,
            agents: AgentRuntimeState::bootstrap().unwrap(),
            delivery: Arc::new(crate::mcp::delivery::NoopDelivery),
            worktree_gate: WorktreeGateState::default(),
        }
    }

    #[test]
    fn create_disabled_enqueues_nothing() {
        let ctx = test_ctx();
        let cfg = AgentWorktreesConfig {
            enabled: false,
            ..Default::default()
        };
        let v = create_worktree_session(
            &ctx,
            &cfg,
            &Default::default(),
            "s1",
            "ws1",
            "do it",
            None,
            None,
            None,
        );
        assert_eq!(v["status"], "disabled");
        assert!(ctx.worktree_gate.list_pending().is_empty());
    }

    #[test]
    fn create_empty_prompt_is_invalid_and_enqueues_nothing() {
        let ctx = test_ctx();
        let cfg = AgentWorktreesConfig {
            enabled: true,
            ..Default::default()
        };
        let v = create_worktree_session(
            &ctx,
            &cfg,
            &Default::default(),
            "s1",
            "ws1",
            "   ",
            None,
            None,
            None,
        );
        assert_eq!(v["status"], "invalid_request");
        assert!(ctx.worktree_gate.list_pending().is_empty());
    }

    #[test]
    fn create_unknown_workspace_is_invalid_and_enqueues_nothing() {
        let ctx = test_ctx();
        let cfg = AgentWorktreesConfig {
            enabled: true,
            ..Default::default()
        };
        let v = create_worktree_session(
            &ctx,
            &cfg,
            &Default::default(),
            "s1",
            "nope",
            "do it",
            None,
            None,
            None,
        );
        assert_eq!(v["status"], "invalid_workspace");
        assert!(ctx.worktree_gate.list_pending().is_empty());
    }

    #[test]
    fn resume_disabled_and_unknown_session() {
        let ctx = test_ctx();
        let off = AgentWorktreesConfig {
            enabled: false,
            ..Default::default()
        };
        assert_eq!(
            request_session_resume(
                &ctx,
                &off,
                &Default::default(),
                "s1",
                "whatever",
                None,
                true
            )["status"],
            "disabled"
        );
        let on = AgentWorktreesConfig {
            enabled: true,
            ..Default::default()
        };
        // No such session in the empty in-memory DB.
        assert_eq!(
            request_session_resume(&ctx, &on, &Default::default(), "s1", "ghost", None, true)["status"],
            "unknown_session"
        );
        assert!(ctx.worktree_gate.list_pending().is_empty());
    }

    #[test]
    fn undelivered_outcomes_queue_then_drain_once() {
        // The stranded-deny fix: an outcome that can't be pushed (requester
        // working) is queued, then taken exactly once on the idle drain.
        let gate = WorktreeGateState::default();
        gate.enqueue_outcome("s1", "denied".into());
        gate.enqueue_outcome("s1", "approved".into());
        gate.enqueue_outcome("s2", "timed out".into());
        let drained = gate.take_outcomes("s1");
        assert_eq!(drained, vec!["denied".to_string(), "approved".to_string()]);
        // Second drain is empty (delivered once, not re-delivered).
        assert!(gate.take_outcomes("s1").is_empty());
        // Other sessions are untouched.
        assert_eq!(gate.take_outcomes("s2"), vec!["timed out".to_string()]);
    }

    #[test]
    fn outcome_note_is_advisory_and_empty_for_non_outcomes() {
        let n = outcome_note(
            "r1",
            &WorktreeRequestState::Approved {
                session_id: "sess".into(),
            },
        );
        assert!(n.contains("advisory"));
        assert!(n.contains("sess"));
        assert!(outcome_note("r1", &WorktreeRequestState::Pending).is_empty());
        assert!(outcome_note("r1", &WorktreeRequestState::Cancelled).is_empty());
    }
}

#[cfg(test)]
#[path = "worktree_sessions_resume_escalation_tests.rs"]
mod resume_escalation_tests;

#[cfg(test)]
#[path = "worktree_sessions_claim_tests.rs"]
mod worktree_sessions_claim_tests;

#[cfg(test)]
#[path = "worktree_sessions_auto_tests.rs"]
mod auto_tests;

#[cfg(test)]
#[path = "worktree_sessions_round2_tests.rs"]
mod round2_tests;

#[cfg(test)]
#[path = "worktree_sessions_build_tests.rs"]
mod build_tests;

#[cfg(test)]
#[path = "notify_outcome_tests.rs"]
mod notify_outcome_tests;

#[cfg(test)]
#[path = "outcome_inflight_tests.rs"]
mod outcome_inflight_tests;

#[cfg(test)]
#[path = "worktree_sessions_readiness_tests.rs"]
mod worktree_sessions_readiness_tests;

#[cfg(test)]
#[path = "worktree_sessions_resume_tests.rs"]
mod worktree_sessions_resume_tests;

#[cfg(test)]
#[path = "worktree_sessions_resume_review_tests.rs"]
mod worktree_sessions_resume_review_tests;

#[cfg(test)]
#[path = "worktree_sessions_cores_tests.rs"]
mod cores_tests;

#[cfg(test)]
#[path = "worktree_sessions_escalates_tests.rs"]
mod escalates_tests;

#[cfg(test)]
#[path = "worktree_sessions_sec6_tests.rs"]
mod sec6_tests;

#[cfg(test)]
#[path = "worktree_sessions_settings_mode_tests.rs"]
mod settings_mode_tests;

#[cfg(test)]
#[path = "worktree_sessions_archive_tests.rs"]
mod archive_tests;
