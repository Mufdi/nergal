use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Result;
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::AsyncBufReadExt;

use super::events::{BACKGROUND_INPUT_WAITING_PREFIX, GithubPr, HookEvent, PromptCacheStatus};
use crate::agents::AgentId;
use crate::agents::claude_code::subagent_transcript::read_subagent_summary;
use crate::agents::state::AgentRuntimeState;
use crate::db::SharedDb;
use crate::plan_state::SharedPlanState;
use crate::platform::RejectionRateLimit;
use crate::platform_proc::AgentChain;

/// Flat event structure the frontend expects.
#[derive(Clone, serde::Serialize)]
struct FrontendHookEvent {
    session_id: String,
    nergal_session_id: Option<String>,
    event_type: String,
    tool_name: Option<String>,
    tool_input: Option<serde_json::Value>,
    stop_reason: Option<String>,
    transcript_path: Option<String>,
    /// Background tasks / crons still live at Stop (CC v2.1.150+). Only carried
    /// on Stop events; skipped when empty so other event types stay lean.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    background_tasks: Vec<serde_json::Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    session_crons: Vec<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    agent_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    agent_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    agent_message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    effort_level: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    agent_tokens: Option<u64>,
}

impl FrontendHookEvent {
    fn from_hook(event: &HookEvent) -> Self {
        let (session_id, event_type, tool_name, tool_input, stop_reason, transcript_path) =
            match event {
                HookEvent::SessionStart { session_id } => {
                    (session_id.clone(), "session_start", None, None, None, None)
                }
                HookEvent::SessionEnd { session_id, .. } => {
                    (session_id.clone(), "session_end", None, None, None, None)
                }
                HookEvent::PreToolUse {
                    session_id,
                    tool_name,
                    tool_input,
                    ..
                } => (
                    session_id.clone(),
                    "pre_tool_use",
                    Some(tool_name.clone()),
                    Some(tool_input.clone()),
                    None,
                    None,
                ),
                HookEvent::PostToolUse {
                    session_id,
                    tool_name,
                    tool_input,
                    ..
                } => (
                    session_id.clone(),
                    "post_tool_use",
                    Some(tool_name.clone()),
                    Some(tool_input.clone()),
                    None,
                    None,
                ),
                HookEvent::Stop {
                    session_id,
                    stop_reason,
                    transcript_path,
                    ..
                } => (
                    session_id.clone(),
                    "stop",
                    None,
                    None,
                    stop_reason.clone(),
                    transcript_path.clone(),
                ),
                HookEvent::TaskCompleted {
                    session_id,
                    task_subject,
                    ..
                } => (
                    session_id.clone(),
                    "task_completed",
                    task_subject.clone(),
                    None,
                    None,
                    None,
                ),
                HookEvent::UserPromptSubmit { session_id } => (
                    session_id.clone(),
                    "user_prompt_submit",
                    None,
                    None,
                    None,
                    None,
                ),
                HookEvent::TaskCreated {
                    session_id,
                    task_subject,
                    tool_input,
                    ..
                } => (
                    session_id.clone(),
                    "task_created",
                    task_subject.clone(),
                    Some(tool_input.clone()),
                    None,
                    None,
                ),
                HookEvent::PlanReview {
                    session_id,
                    tool_name,
                    tool_input,
                    ..
                } => (
                    session_id.clone(),
                    "plan_review",
                    Some(tool_name.clone()),
                    Some(tool_input.clone()),
                    None,
                    None,
                ),
                HookEvent::AskUser {
                    session_id,
                    tool_input,
                    ..
                } => (
                    session_id.clone(),
                    "ask_user",
                    None,
                    Some(tool_input.clone()),
                    None,
                    None,
                ),
                HookEvent::Notification {
                    session_id,
                    notification_type,
                    ..
                } => (
                    session_id.clone(),
                    "notification",
                    notification_type.clone(),
                    None,
                    None,
                    None,
                ),
                HookEvent::SubagentStart { session_id, .. } => {
                    (session_id.clone(), "subagent_start", None, None, None, None)
                }
                HookEvent::SubagentStop { session_id, .. } => {
                    (session_id.clone(), "subagent_stop", None, None, None, None)
                }
                HookEvent::CwdChanged { session_id, .. } => {
                    (session_id.clone(), "cwd_changed", None, None, None, None)
                }
                HookEvent::FileChanged {
                    session_id,
                    file_path,
                    ..
                } => (
                    session_id.clone(),
                    "file_changed",
                    file_path.clone(),
                    None,
                    None,
                    None,
                ),
                HookEvent::PermissionDenied {
                    session_id,
                    tool_name,
                    tool_input,
                    reason,
                } => (
                    session_id.clone(),
                    "permission_denied",
                    tool_name.clone(),
                    Some(tool_input.clone()),
                    reason.clone(),
                    None,
                ),
                HookEvent::StatusLine { session_id, .. } => {
                    (session_id.clone(), "statusline", None, None, None, None)
                }
                HookEvent::AgentStatus { session_id, .. } => {
                    (session_id.clone(), "agent_status", None, None, None, None)
                }
                HookEvent::AgentThreadId { session_id, .. } => (
                    session_id.clone(),
                    "agent_thread_id",
                    None,
                    None,
                    None,
                    None,
                ),
            };
        let (background_tasks, session_crons) = match event {
            HookEvent::Stop {
                background_tasks,
                session_crons,
                ..
            } => (background_tasks.clone(), session_crons.clone()),
            _ => (Vec::new(), Vec::new()),
        };
        let (agent_id, agent_type, agent_message) = match event {
            HookEvent::SubagentStart {
                agent_id,
                agent_type,
                ..
            } => (agent_id.clone(), agent_type.clone(), None),
            HookEvent::SubagentStop {
                agent_id,
                agent_type,
                last_assistant_message,
                ..
            } => (
                agent_id.clone(),
                agent_type.clone(),
                last_assistant_message.clone(),
            ),
            HookEvent::PreToolUse {
                agent_id,
                agent_type,
                ..
            }
            | HookEvent::PostToolUse {
                agent_id,
                agent_type,
                ..
            } => (agent_id.clone(), agent_type.clone(), None),
            _ => (None, None, None),
        };
        Self {
            session_id,
            nergal_session_id: None,
            event_type: event_type.into(),
            tool_name,
            tool_input,
            stop_reason,
            transcript_path,
            background_tasks,
            session_crons,
            agent_id,
            agent_type,
            agent_message,
            effort_level: event.effort_level(),
            agent_tokens: None,
        }
    }

    /// Fills what only the subagent's own transcript knows: the final text when the
    /// hook payload carries none (agent stopped mid-run) and the token count.
    fn attach_subagent_transcript(&mut self, event: &HookEvent) {
        let HookEvent::SubagentStop {
            agent_transcript_path: Some(path),
            ..
        } = event
        else {
            return;
        };
        let summary = read_subagent_summary(Path::new(path));
        self.agent_tokens = summary.tokens;
        if self.agent_message.as_deref().is_none_or(str::is_empty) {
            self.agent_message = summary.last_text;
        }
    }
}

/// CC fires subagent hooks for internal agents too; without an `agent_type`
/// they would surface as unlabelled rows, so they are dropped before any side effect.
fn is_droppable_subagent_event(event: &HookEvent) -> bool {
    match event {
        HookEvent::SubagentStart { agent_type, .. }
        | HookEvent::SubagentStop { agent_type, .. } => {
            agent_type.as_deref().is_none_or(str::is_empty)
        }
        _ => false,
    }
}

/// A background agent that asked for input marked the session `needs_attention`;
/// its completion is the only signal that the wait is over, since no Stop follows.
fn mcp_activity_after_completion(mode: &str, waiting_for: Option<&str>) -> Option<&'static str> {
    if mode == "needs_attention"
        && waiting_for.is_some_and(|w| w.starts_with(BACKGROUND_INPUT_WAITING_PREFIX))
    {
        Some("idle")
    } else {
        None
    }
}

/// A background agent is answered in agent view, outside this session, so the
/// foreground session's own tool calls and stops must not erase its wait.
fn preserves_background_wait(mode: &str, waiting_for: Option<&str>, event: &HookEvent) -> bool {
    mcp_activity_after_completion(mode, waiting_for).is_some()
        && !matches!(
            event,
            HookEvent::UserPromptSubmit { .. }
                | HookEvent::SessionEnd { .. }
                | HookEvent::Notification { .. }
        )
}

/// Starts the IPC server that receives hook events from the agent CLI. Bound
/// through `PlatformListener` (Unix socket / Windows named pipe); the peer is
/// gated by `PeerIdentity::matches_current_process()` on both platforms.
pub async fn start_hook_server(
    socket_path: &Path,
    app: AppHandle,
    db: SharedDb,
    plan_state: SharedPlanState,
    agent_state: AgentRuntimeState,
) -> Result<()> {
    use crate::platform::PlatformListener;

    // `PlatformListener::bind` handles the stale-endpoint probe + owner-only
    // permissions (0600 behind the 0700 dir on Unix; owner-only security
    // descriptor on Windows). A live peer surfaces as `AddrInUse`, which means
    // an instance is already serving → return Ok and let it serve.
    let listener = match PlatformListener::bind(socket_path) {
        Ok(l) => l,
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
            tracing::warn!(
                ipc_event = "bind_deferred",
                path = %socket_path.display(),
                "live hook endpoint found at startup; deferring bind"
            );
            return Ok(());
        }
        Err(e) => return Err(e.into()),
    };
    tracing::info!("hook server listening on {}", socket_path.display());

    let rejection_log: Arc<RejectionRateLimit> = Arc::new(RejectionRateLimit::new());

    loop {
        // A single bad connection (I/O error, SID-extraction failure on
        // Windows) must not kill the server — log and keep accepting.
        let (stream, peer, peer_pid) = match listener.accept().await {
            Ok(pair) => pair,
            Err(e) => {
                tracing::warn!(ipc_event = "accept_error", error = %e, "hook accept failed");
                continue;
            }
        };

        // Peer gate: reject + rate-limited log any connection from a foreign
        // principal BEFORE reading any line. Defence-in-depth behind the
        // per-user endpoint isolation (0700 dir on Unix, owner-only SD on
        // Windows). The rejection_log coalesces so a spammer cannot fill disk.
        if !peer.matches_current_process() {
            rejection_log.report(&peer.display(), "hook");
            continue; // stream dropped here → connection closed without reading
        }

        let app = app.clone();
        let db = db.clone();
        let plan_state = plan_state.clone();
        let agent_state = agent_state.clone();
        let walk_app = app.clone();
        let walk_agents = agent_state.clone();
        let walk_log = rejection_log.clone();
        let peer_start = peer_pid.and_then(crate::platform_proc::start_time_of);

        tokio::spawn(async move {
            serve_hook_connection_with(
                stream,
                move |line| {
                    let walk = walk_peer(peer_pid, &walk_app, &walk_agents, line);
                    let accepted = line_is_accepted(
                        line,
                        &walk,
                        peer_pid.zip(peer_start),
                        &walk_agents,
                        &walk_log,
                    );
                    (walk, accepted)
                },
                move |line, walk, accepted| {
                    handle_hook_line(line, &walk, accepted, &app, &db, &plan_state, &agent_state);
                },
            )
            .await;
        });
    }
}

// Only the Linux peer walk binds events.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HookBinding {
    Accept,
    Reject,
    LegacyPath,
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn bind_hook_event(
    agents: &crate::agents::state::AgentRuntimeState,
    peer_ancestors: &[u32],
    event_session: Option<&str>,
    event_kind: &str,
    named_session_live: bool,
) -> HookBinding {
    match agents.resolve_caller(None, peer_ancestors) {
        Ok(bound) if event_session == Some(bound.as_str()) => HookBinding::Accept,
        Ok(_) => HookBinding::Reject,
        // A dying agent's late SessionEnd is the only event that legitimately
        // arrives with no live shell above it.
        Err(_) if event_kind == "SessionEnd" && !named_session_live => HookBinding::LegacyPath,
        Err(_) => HookBinding::Reject,
    }
}

/// The foreground process group that owns the turn that just ended: one of the
/// hook's own ancestors' groups, and never the PTY shell's group.
#[cfg_attr(not(unix), allow(dead_code))]
pub(crate) fn turn_owner_for_stop(
    fg_pgrp: Option<i32>,
    shell_pid: u32,
    ancestor_pgrps: &[i32],
) -> Option<i32> {
    let fg = fg_pgrp?;
    let shell_is_leader = u32::try_from(fg).is_ok_and(|g| g == shell_pid);
    (!shell_is_leader && ancestor_pgrps.contains(&fg)).then_some(fg)
}

/// Reads hook lines off one connection. For each line: `identify` runs while
/// the sender is still blocked on its ack (its ancestry is only readable while
/// it lives) and decides whether the event is accepted, then the verdict is
/// written (`ack` or `reject`), then `handler` processes the line.
pub(crate) async fn serve_hook_connection_with<S, W>(
    stream: S,
    mut identify: impl FnMut(&str) -> (W, bool) + Send,
    mut handler: impl FnMut(&str, W, bool) + Send,
) where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send,
    W: Send,
{
    use tokio::io::AsyncWriteExt;
    let (read_half, mut write_half) = tokio::io::split(stream);
    let mut lines = tokio::io::BufReader::new(read_half).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let (walked, accepted) = identify(&line);
        let reply: &[u8] = if accepted { b"ack\n" } else { b"reject\n" };
        // The sender may already be gone (fire-and-forget CLI); the event still counts.
        let _ = write_half.write_all(reply).await;
        let _ = write_half.flush().await;
        handler(&line, walked, accepted);
    }
}

#[cfg(test)]
pub(crate) async fn serve_hook_connection<S>(stream: S, mut handler: impl FnMut(&str) + Send)
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send,
{
    serve_hook_connection_with(stream, |_| ((), true), move |line, (), _| handler(line)).await;
}

#[derive(Default)]
struct PeerWalk {
    #[cfg(target_os = "linux")]
    ancestors: Vec<u32>,
    #[cfg(target_os = "linux")]
    ancestor_pgrps: Vec<i32>,
    #[cfg(target_os = "linux")]
    ancestor_groups: Vec<(u32, i32)>,
    /// The session PTY's foreground group, read only for lines that can end a turn.
    #[cfg_attr(not(unix), allow(dead_code))]
    foreground: Option<i32>,
}

fn line_may_end_turn(line: &str) -> Option<String> {
    if !line.contains("\"Stop\"")
        && !line.contains("\"SessionStart\"")
        && !line.contains("agent_completed")
    {
        return None;
    }
    let parsed = serde_json::from_str::<serde_json::Value>(line).ok()?;
    let ends_turn = match parsed.get("hook_event_name").and_then(|v| v.as_str()) {
        Some("Stop" | "SessionStart") => true,
        Some("Notification") => {
            parsed.get("notification_type").and_then(|v| v.as_str()) == Some("agent_completed")
        }
        _ => false,
    };
    if !ends_turn {
        return None;
    }
    parsed
        .get("nergal_session_id")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(String::from)
}

fn walk_peer(
    peer_pid: Option<u32>,
    app: &AppHandle,
    agent_state: &AgentRuntimeState,
    line: &str,
) -> PeerWalk {
    #[cfg(target_os = "linux")]
    let (ancestors, ancestor_pgrps, ancestor_groups) = {
        let ancestors = peer_pid
            .map(|pid| crate::platform_proc::ancestors_of(pid, 16))
            .unwrap_or_default();
        let pgrps = peer_pid
            .into_iter()
            .chain(ancestors.iter().copied())
            .filter_map(crate::platform_proc::pgrp_of)
            .collect();
        let groups = ancestors
            .iter()
            .filter_map(|pid| Some((*pid, crate::platform_proc::pgrp_of(*pid)?)))
            .collect();
        (ancestors, pgrps, groups)
    };
    // Read before the ack: once the CLI exits, the foreground group may already have moved on.
    // After the ancestors, so a slow probe can never cost the walk its 250 ms ack budget.
    let foreground = line_may_end_turn(line).and_then(|sid| {
        agent_state.live_pty(&sid)?;
        app.try_state::<crate::pty::PtyManager>()?
            .try_foreground_probe(&sid)?
            .group
    });
    #[cfg(target_os = "linux")]
    {
        PeerWalk {
            ancestors,
            ancestor_pgrps,
            ancestor_groups,
            foreground,
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = peer_pid;
        PeerWalk { foreground }
    }
}

#[cfg(unix)]
fn turn_owner_of_walk(
    agent_state: &AgentRuntimeState,
    session_id: &str,
    walk: &PeerWalk,
) -> Option<crate::agents::state::TurnOwner> {
    let shell_pid = agent_state.shell_pid(session_id)?;
    #[cfg(target_os = "linux")]
    let ancestor_pgrps = walk.ancestor_pgrps.clone();
    // Identity is cooperative off Linux: no ancestry to compare, only the shell's own group
    // is excluded.
    #[cfg(not(target_os = "linux"))]
    let ancestor_pgrps: Vec<i32> = walk.foreground.into_iter().collect();
    turn_owner_for_stop(walk.foreground, shell_pid, &ancestor_pgrps)
        .map(crate::agents::state::TurnOwner::Group)
}

#[cfg(not(unix))]
fn turn_owner_of_walk(
    _agent_state: &AgentRuntimeState,
    _session_id: &str,
    _walk: &PeerWalk,
) -> Option<crate::agents::state::TurnOwner> {
    Some(crate::agents::state::TurnOwner::Completed)
}

fn record_turn_end_owner(
    agent_state: &AgentRuntimeState,
    event: &HookEvent,
    session_id: &str,
    top_level: bool,
    walk: &PeerWalk,
) -> Vec<String> {
    let ends_turn = match event {
        HookEvent::Stop { .. } | HookEvent::SessionStart { .. } => top_level,
        HookEvent::Notification {
            notification_type, ..
        } => notification_type.as_deref() == Some("agent_completed"),
        _ => false,
    };
    if !ends_turn {
        return Vec::new();
    }
    let mut released = Vec::new();
    if let (Some(pty_id), Some(owner)) = (
        agent_state.live_pty(session_id),
        turn_owner_of_walk(agent_state, session_id, walk),
    ) {
        #[cfg(unix)]
        let group = match owner {
            crate::agents::state::TurnOwner::Group(group) => Some(group),
            crate::agents::state::TurnOwner::Completed => None,
        };
        released = agent_state.record_turn_owner(session_id, &pty_id, owner);
        #[cfg(unix)]
        if let Some(identity) = group.and_then(|g| owner_identity_of_walk(g, walk)) {
            released.extend(agent_state.record_owner_identity(session_id, &pty_id, identity));
        }
    }
    released
}

#[cfg(target_os = "linux")]
fn end_owner_for_session_end(
    agent_state: &AgentRuntimeState,
    session_id: &str,
    walk: &PeerWalk,
) -> Vec<String> {
    agent_state.end_owner(session_id, &walk.ancestors)
}

#[cfg(not(target_os = "linux"))]
fn end_owner_for_session_end(
    agent_state: &AgentRuntimeState,
    session_id: &str,
    _walk: &PeerWalk,
) -> Vec<String> {
    agent_state.clear_turn_owner(session_id)
}

#[cfg(unix)]
fn owner_identity_of_walk(
    group: i32,
    walk: &PeerWalk,
) -> Option<crate::agents::state::OwnerIdentity> {
    let leader = u32::try_from(group).ok()?;
    #[cfg(target_os = "linux")]
    let mut agent_pids = agent_pids_in_group(group, &walk.ancestor_groups);
    #[cfg(not(target_os = "linux"))]
    let mut agent_pids = Vec::new();
    if !agent_pids.contains(&leader) {
        agent_pids.push(leader);
    }
    Some(crate::agents::state::OwnerIdentity {
        leader_start: crate::platform_proc::start_time_of(leader),
        agent_pids,
    })
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn agent_pids_in_group(group: i32, ancestor_groups: &[(u32, i32)]) -> Vec<u32> {
    ancestor_groups
        .iter()
        .filter(|(_, g)| *g == group)
        .map(|(pid, _)| *pid)
        .collect()
}

#[cfg(target_os = "linux")]
fn event_is_bound(
    agent_state: &AgentRuntimeState,
    walk: &PeerWalk,
    parsed: Option<&serde_json::Value>,
    nergal_sid: Option<&str>,
    rejection_log: &RejectionRateLimit,
) -> bool {
    let walk = &walk.ancestors;
    let kind = parsed
        .and_then(|v| v.get("hook_event_name"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let named_live = nergal_sid.is_some_and(|sid| agent_state.is_live(sid));
    match bind_hook_event(agent_state, walk, nergal_sid, kind, named_live) {
        HookBinding::Accept | HookBinding::LegacyPath => true,
        HookBinding::Reject => {
            rejection_log.report("hook event outside its session terminal", "hook");
            false
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn event_is_bound(
    _agent_state: &AgentRuntimeState,
    _walk: &PeerWalk,
    _parsed: Option<&serde_json::Value>,
    _nergal_sid: Option<&str>,
    _rejection_log: &RejectionRateLimit,
) -> bool {
    true
}

fn nergal_sid_of(parsed: Option<&serde_json::Value>) -> Option<String> {
    parsed.and_then(|v| {
        v.get("nergal_session_id")
            .and_then(|s| s.as_str())
            .filter(|s| !s.is_empty())
            .map(String::from)
    })
}

/// True when the pid the connection was accepted from now belongs to a different process: its
/// ancestry would describe the new owner of the pid, not the sender.
pub(crate) fn peer_pid_reused(recorded: Option<u64>, current: Option<u64>) -> bool {
    matches!((recorded, current), (Some(a), Some(b)) if a != b)
}

fn line_is_accepted(
    line: &str,
    walk: &PeerWalk,
    peer: Option<(u32, u64)>,
    agent_state: &AgentRuntimeState,
    rejection_log: &RejectionRateLimit,
) -> bool {
    let parsed = serde_json::from_str::<serde_json::Value>(line).ok();
    let is_control = parsed
        .as_ref()
        .and_then(|v| v.get("kind"))
        .and_then(|v| v.as_str())
        == Some("control");
    if is_control {
        return true;
    }
    if let Some((pid, recorded)) = peer
        && peer_pid_reused(Some(recorded), crate::platform_proc::start_time_of(pid))
    {
        rejection_log.report("hook peer pid was reused", "hook");
        return false;
    }
    event_is_bound(
        agent_state,
        walk,
        parsed.as_ref(),
        nergal_sid_of(parsed.as_ref()).as_deref(),
        rejection_log,
    )
}

/// A global hook of one agent can fire inside a session of another (a nested
/// `codex exec` inherits the host session id); such events must not touch the
/// host session's state.
pub(crate) fn is_foreign_agent_event(tag: Option<&str>, session_agent: Option<&str>) -> bool {
    matches!((tag, session_agent), (Some(tag), Some(agent)) if tag != agent)
}

pub(crate) fn should_drop_foreign_event(
    parsed: Option<&serde_json::Value>,
    nergal_sid: Option<&str>,
    session_agent: impl FnOnce(&str) -> Option<String>,
) -> bool {
    let tag = parsed
        .and_then(|v| v.get("nergal_agent"))
        .and_then(|v| v.as_str());
    let (Some(tag), Some(sid)) = (tag, nergal_sid) else {
        return false;
    };
    is_foreign_agent_event(Some(tag), session_agent(sid).as_deref())
}

fn foreign_to_session(
    db: &SharedDb,
    parsed: Option<&serde_json::Value>,
    nergal_sid: Option<&str>,
) -> bool {
    should_drop_foreign_event(parsed, nergal_sid, |sid| {
        db.lock()
            .ok()
            .and_then(|g| g.find_session(sid).ok().flatten())
            .map(|row| row.agent_id)
    })
}

/// A nested `claude -p` run reports its own mode; only the session's main agent counts.
pub(crate) fn record_permission_mode_of_main_agent(
    agent_state: &AgentRuntimeState,
    nergal_sid: &str,
    raw: &serde_json::Value,
    top_level: bool,
) {
    if top_level {
        record_permission_mode(agent_state, nergal_sid, raw);
    }
}

/// Read from the raw JSON because the `HookEvent` variants drop the field.
pub(crate) fn record_permission_mode(
    agent_state: &AgentRuntimeState,
    nergal_sid: &str,
    raw: &serde_json::Value,
) {
    let carries_mode = matches!(
        raw.get("hook_event_name").and_then(|v| v.as_str()),
        Some("SessionStart" | "UserPromptSubmit" | "Stop" | "PreToolUse")
    );
    let from_subagent = raw
        .get("agent_id")
        .and_then(|v| v.as_str())
        .is_some_and(|id| !id.is_empty());
    if !carries_mode || from_subagent {
        return;
    }
    if let Some(mode) = raw.get("permission_mode").and_then(|v| v.as_str()) {
        agent_state.set_permission_mode(nergal_sid, mode);
    }
}

fn handle_hook_line(
    line: &str,
    walk: &PeerWalk,
    accepted: bool,
    app: &AppHandle,
    db: &SharedDb,
    plan_state: &SharedPlanState,
    agent_state: &AgentRuntimeState,
) {
    // Peek at the `kind` discriminator so control messages
    // (e.g. {"kind":"control","op":"rescan_agents"}) don't fall
    // into the hook-event parser. Missing `kind` is treated as
    // `hook_event` for backward compat with installed CC hook
    // pipelines (Decision 14).
    let parsed = serde_json::from_str::<serde_json::Value>(line).ok();
    let kind = parsed
        .as_ref()
        .and_then(|v| v.get("kind"))
        .and_then(|v| v.as_str())
        .unwrap_or("hook_event");

    if kind == "control" {
        let app = app.clone();
        let agent_state = agent_state.clone();
        tokio::spawn(async move {
            process_control_message(&app, &agent_state, parsed.as_ref()).await;
        });
        return;
    }

    // Treat empty string the same as missing: an empty NERGAL_SESSION_ID
    // env var is functionally equivalent to no env var, and registering
    // "" as a session would silently swallow every later event for it.
    let nergal_sid = nergal_sid_of(parsed.as_ref());

    if !accepted {
        return;
    }

    if foreign_to_session(db, parsed.as_ref(), nergal_sid.as_deref()) {
        tracing::debug!("dropping hook event tagged for a different agent than its session");
        return;
    }

    let top_level = match (parsed.as_ref(), nergal_sid.as_deref()) {
        (Some(raw), Some(sid)) => {
            let chain = parse_agent_chain(raw);
            let shell_pid = agent_state.shell_pid(sid);
            if let (Some(c), Some(shell)) = (chain.as_ref(), shell_pid)
                && !c.complete
                && !c.entries.iter().any(|(pid, _)| *pid == shell)
            {
                tracing::warn!(
                    session_id = %sid,
                    "agent chain lacks the PTY shell pid; treating the event as top-level"
                );
            }
            is_top_level_chain(chain.as_ref(), shell_pid)
        }
        _ => true,
    };

    if let (Some(raw), Some(sid)) = (parsed.as_ref(), nergal_sid.as_deref()) {
        record_permission_mode_of_main_agent(agent_state, sid, raw, top_level);
    }

    match serde_json::from_str::<HookEvent>(line) {
        Ok(event) => {
            if let Some(sid) = nergal_sid.as_deref() {
                let mut released = record_turn_end_owner(agent_state, &event, sid, top_level, walk);
                if let HookEvent::SessionEnd { reason, .. } = &event
                    && crate::hooks::events::disarms_on_session_end(top_level, reason.as_deref())
                {
                    released.extend(end_owner_for_session_end(agent_state, sid, walk));
                }
                crate::pty::requeue_released(app, sid, released);
            }
            process_event(
                app,
                &event,
                db,
                plan_state,
                agent_state,
                nergal_sid.as_deref(),
                top_level,
            );
        }
        Err(e) => {
            tracing::warn!("failed to parse hook event: {e}");
        }
    }
}

/// The shell outlives the agent, so the PTY EOF alone never ends the browser permission of an
/// agent that exits or crashes inside it.
pub(crate) fn revoke_browser_on_session_end(
    host: &dyn crate::browser_agent::host::BrowserAgentHost,
    agent_state: &AgentRuntimeState,
    session: &str,
    top_level: bool,
    reason: Option<&str>,
) {
    if crate::hooks::events::disarms_on_session_end(top_level, reason)
        && agent_state.live_pty(session).is_some()
    {
        crate::browser_agent::commands::agent_exited(host, session);
    }
}

/// Handle a `kind=control` message off the hook socket. Today the only op is
/// `rescan_agents`: re-runs the registry's filesystem detection and emits an
/// `agents:detected` event to the frontend with the fresh list. Future ops
/// (shutdown, status, …) extend the match.
async fn process_control_message(
    app: &AppHandle,
    agent_state: &AgentRuntimeState,
    payload: Option<&serde_json::Value>,
) {
    let op = payload
        .and_then(|v| v.get("op"))
        .and_then(|v| v.as_str())
        .unwrap_or("");

    match op {
        "rescan_agents" => rescan_agents(app, agent_state).await,
        other => {
            tracing::warn!(op = other, "unknown control op; ignoring");
        }
    }
}

/// Re-runs the registry's filesystem detection, refreshes the Codex hook-trust status and emits
/// `agents:detected` with the fresh list. Shared by the CLI control message and the
/// `refresh_agents` command.
pub async fn rescan_agents(app: &AppHandle, agent_state: &AgentRuntimeState) {
    let detections = agent_state.registry.scan().await;
    #[derive(Clone, serde::Serialize)]
    struct Entry {
        id: String,
        installed: bool,
        binary_path: Option<String>,
        config_path: Option<String>,
        version: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        hook_status: Option<&'static str>,
    }
    crate::agents::codex::hook_trust::request_refresh(app, agent_state);
    let payload: Vec<Entry> = detections
        .into_iter()
        .map(|(id, det)| Entry {
            hook_status: (id == crate::agents::AgentId::codex())
                .then(|| agent_state.codex_hook_status())
                .flatten()
                .map(|s| s.as_str()),
            id: id.as_str().to_string(),
            installed: det.installed,
            binary_path: det.binary_path.map(|p| p.display().to_string()),
            config_path: det.config_path.map(|p| p.display().to_string()),
            version: det.version,
        })
        .collect();
    let _ = app.emit("agents:detected", payload);
    tracing::info!("rescan-agents: emitted agents:detected");
}

/// Drains the EventSink that adapters feed (OpenCode SSE, Pi JSONL tail).
/// Each translated [`HookEvent`] is routed through [`process_event`] using
/// the event's own session_id as the nergal_session_id (adapters embed it
/// when they construct the event). The task runs for the lifetime of the
/// app and exits when all senders drop.
pub fn spawn_adapter_event_consumer(
    app: AppHandle,
    db: SharedDb,
    plan_state: SharedPlanState,
    agent_state: AgentRuntimeState,
    mut rx: tokio::sync::mpsc::UnboundedReceiver<HookEvent>,
) {
    tauri::async_runtime::spawn(async move {
        while let Some(event) = rx.recv().await {
            let csid = event.session_id().to_string();
            if let HookEvent::AgentThreadId { thread_id, .. } = &event {
                match db.lock() {
                    Ok(g) => record_agent_thread_id(&g, &csid, thread_id),
                    Err(e) => tracing::warn!("db lock poisoned recording a thread id: {e}"),
                }
                continue;
            }
            process_event(
                &app,
                &event,
                &db,
                &plan_state,
                &agent_state,
                Some(&csid),
                true,
            );
        }
    });
}

/// #2 session log: resolve the workspace obsidian config + session for the
/// active hook, but only when the session_log channel is set. None → skip.
fn session_log_cfg(
    db: &SharedDb,
    csid: Option<&str>,
) -> Option<(
    crate::obsidian::config::ResolvedObsidianConfig,
    crate::models::Session,
)> {
    let csid = csid?;
    let guard = db.lock().ok()?;
    let session = guard.find_session(csid).ok()??;
    let cfg =
        crate::obsidian::config::resolve(&session.workspace_id, |w| guard.get_obsidian_config(w))
            .ok()?;
    cfg.session_log_path.as_deref().filter(|s| !s.is_empty())?;
    Some((cfg, session))
}

/// One activity line per loggable event; None for events the log skips.
/// SessionStart/SessionEnd are special-cased in their match arms.
fn session_log_line(event: &HookEvent) -> Option<String> {
    fn file_of(input: &serde_json::Value) -> Option<&str> {
        input
            .get("file_path")
            .or_else(|| input.get("path"))
            .and_then(|v| v.as_str())
    }
    match event {
        HookEvent::PreToolUse {
            tool_name,
            tool_input,
            ..
        } => Some(match tool_name.as_str() {
            "Edit" | "Write" | "MultiEdit" | "NotebookEdit" | "Update" => file_of(tool_input)
                .map_or_else(|| format!("Tool {tool_name}"), |f| format!("Edit {f}")),
            "Read" => {
                file_of(tool_input).map_or_else(|| "Read".to_string(), |f| format!("Read {f}"))
            }
            other => format!("Tool {other}"),
        }),
        HookEvent::Stop { stop_reason, .. } => stop_reason
            .as_deref()
            .filter(|r| !r.is_empty())
            .map(|r| format!("Stop (reason: {r})")),
        HookEvent::TaskCreated { task_subject, .. } => task_subject
            .as_deref()
            .map(|s| format!("Task created: \"{s}\"")),
        HookEvent::TaskCompleted { task_subject, .. } => task_subject
            .as_deref()
            .map(|s| format!("Task completed: \"{s}\"")),
        HookEvent::UserPromptSubmit { .. } => Some("Prompt submitted".to_string()),
        HookEvent::PlanReview { .. } => Some("Plan ready".to_string()),
        HookEvent::FileChanged {
            file_path,
            event_type,
            ..
        } => file_path
            .as_deref()
            .map(|f| format!("{} {f}", event_type.as_deref().unwrap_or("Changed"))),
        HookEvent::PermissionDenied {
            tool_name, reason, ..
        } => Some(format!(
            "Permission denied: {} — {}",
            tool_name.as_deref().unwrap_or("?"),
            reason.as_deref().unwrap_or("—")
        )),
        _ => None,
    }
}

fn model_cache() -> &'static std::sync::Mutex<std::collections::HashMap<String, String>> {
    static C: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, String>>> =
        std::sync::OnceLock::new();
    C.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

/// The model is only known once StatusLine/AgentStatus arrives (after
/// SessionStart), so it lands in the log footer, not the header.
fn cache_model(csid: Option<&str>, model_name: &Option<String>) {
    if let (Some(csid), Some(m)) = (csid, model_name.as_deref())
        && !m.is_empty()
        && let Ok(mut c) = model_cache().lock()
    {
        c.insert(csid.to_string(), m.to_string());
    }
}

/// Mirrors the frontend `prSignature`: a GitLab merge request cannot be
/// fetched by `gh`, so it maps to "none" like an absent PR.
pub(crate) fn pr_signature(pr: &Option<GithubPr>) -> String {
    match pr {
        Some(GithubPr {
            number: Some(n),
            kind: None,
            ..
        }) => format!("pr:{n}"),
        _ => "none".to_string(),
    }
}

fn pr_signature_cache() -> &'static std::sync::Mutex<std::collections::HashMap<String, String>> {
    static C: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, String>>> =
        std::sync::OnceLock::new();
    C.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

/// The status line ticks far more often than the PR changes, so only a
/// signature change is worth a log line.
fn log_pr_signature_change(session_id: &str, pr: &Option<GithubPr>) {
    let signature = pr_signature(pr);
    let Ok(mut c) = pr_signature_cache().lock() else {
        return;
    };
    if c.get(session_id) != Some(&signature) {
        tracing::info!(session_id, %signature, "statusline PR signature changed");
        c.insert(session_id.to_string(), signature);
    }
}

fn cached_model(csid: &str) -> Option<String> {
    model_cache().lock().ok().and_then(|c| c.get(csid).cloned())
}

/// Read phase of the log footer: whether the session_log channel is active,
/// and (if so) the completed-task count. `None` short-circuits the write
/// phase (channel unset) without touching the DB.
pub(crate) fn gather_footer_tasks_done(
    db: &crate::db::Database,
    cfg: &crate::obsidian::config::ResolvedObsidianConfig,
    csid: &str,
) -> Option<usize> {
    cfg.session_log_path.as_deref().filter(|s| !s.is_empty())?;
    Some(
        db.get_visible_tasks(csid)
            .map(|ts| {
                ts.iter()
                    .filter(|t| matches!(t.status, crate::tasks::TaskStatus::Completed))
                    .count()
            })
            .unwrap_or(0),
    )
}

/// Write phase: no `&Database` — the model comes from the in-process cache.
/// Dedup contract: callers MUST have already won `claim_finalization(csid)`
/// before invoking this — it appends the footer unconditionally, so a second
/// unclaimed call would write a duplicate.
pub(crate) fn write_footer(
    cfg: &crate::obsidian::config::ResolvedObsidianConfig,
    csid: &str,
    tasks_done: usize,
) {
    let _ = crate::obsidian::channels::SessionLogWriter::end_session(
        cfg,
        cached_model(csid).as_deref(),
        &[],
        tasks_done,
    );
}

/// Drops the per-session state the daemon caches, at session end.
pub(crate) fn release_session_caches(_csid: &str) {}

/// Session obsidian finalization: write the #2 log footer and, if the moc
/// channel is set, snapshot the session (detached runner, or inline when the
/// startup probe found bg processing unavailable). Deduped so the SessionEnd
/// hook and the PTY-EOF trigger produce exactly one snapshot per session.
pub(crate) fn finalize_session_obsidian(db: &SharedDb, csid: Option<&str>) {
    let Some(csid) = csid else { return };
    if let Ok(mut c) = pr_signature_cache().lock() {
        c.remove(csid);
    }
    if !crate::obsidian::post_session::claim_finalization(csid) {
        return;
    }
    // Gather every DB-derived input under one guard, then drop it before the
    // footer/MOC file I/O and (in the bg branch) the detached spawn — both
    // branches used to hold the guard asymmetrically; now neither does.
    let (session, cfg, footer_tasks_done, has_moc, bg, moc_inputs) = {
        let guard = match db.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        let session = match guard.find_session(csid) {
            Ok(Some(s)) => s,
            _ => return,
        };
        let cfg = match crate::obsidian::config::resolve(&session.workspace_id, |w| {
            guard.get_obsidian_config(w)
        }) {
            Ok(c) => c,
            Err(_) => return,
        };
        let footer_tasks_done = gather_footer_tasks_done(&guard, &cfg, csid);
        let has_moc = cfg.moc_path.as_deref().filter(|s| !s.is_empty()).is_some();
        let bg = has_moc && crate::obsidian::post_session::runner_available();
        let moc_inputs = if has_moc && !bg {
            crate::obsidian::moc::MocBuilder::gather(&session.id, &cfg, &guard)
                .ok()
                .flatten()
        } else {
            None
        };
        (session, cfg, footer_tasks_done, has_moc, bg, moc_inputs)
    }; // guard dropped here

    if let Some(tasks_done) = footer_tasks_done {
        write_footer(&cfg, csid, tasks_done);
    }
    if has_moc {
        if bg {
            let _ = crate::obsidian::post_session::write_marker(
                &session.id,
                &session.workspace_id,
                &session.agent_id,
                "SessionEnd",
            );
            let _ = crate::obsidian::post_session::spawn_runner_detached();
        } else if let Some(inputs) = moc_inputs
            && let Ok(Some(moc)) = inputs.render_and_write(&cfg)
        {
            let _ = crate::obsidian::moc::BacklinkUpdater::propagate(&moc, &cfg);
        }
    }
    if let Ok(mut c) = model_cache().lock() {
        c.remove(csid);
    }
}

/// CC's candidate plansDirectory paths for a session, most-specific first.
/// CC writes the plan markdown to one of these: modern CC defaults to the
/// home-global `~/.claude/plans` (the only one that exists on Windows), older
/// CC used the project-local `<cwd>/.claude/plans`. Resolving the session's cwd
/// first preserves the project-local case; the home default covers modern CC.
/// A workspace-level `plans_dir` override is prepended (additive: where to look,
/// not where CC writes). Relative `plansDirectory` values are searched under
/// both cwd and home so resolution is robust across agent host OSes.
fn cc_plan_dirs(db: &SharedDb, nergal_session_id: Option<&str>) -> Vec<PathBuf> {
    let home = dirs::home_dir();
    let mut dirs: Vec<PathBuf> = Vec::new();

    if let Some(csid) = nergal_session_id
        && let Ok(db_guard) = db.lock()
        && let Ok(Some(session)) = db_guard.find_session(csid)
    {
        let cwd = session.worktree_path.or_else(|| {
            db_guard
                .workspace_repo_path(&session.workspace_id)
                .ok()
                .flatten()
        });

        // Workspace-level override is prepended — additive, searched first. A
        // relative override resolves against the workspace cwd (its natural base).
        if let Ok(Some(ov)) = db_guard.get_workspace_plans_dir(&session.workspace_id) {
            let p = PathBuf::from(&ov);
            let abs = if p.is_absolute() {
                p
            } else if let Some(ref cwd) = cwd {
                cwd.join(&ov)
            } else {
                p
            };
            dirs.push(abs);
        }

        if let Some(ref cwd) = cwd {
            for d in crate::agents::claude_code::plans_path::candidate_dirs(cwd, home.as_deref()) {
                if !dirs.contains(&d) {
                    dirs.push(d);
                }
            }
        }
    }

    if let Some(ref h) = home {
        let global = h.join(".claude").join("plans");
        if !dirs.contains(&global) {
            dirs.push(global);
        }
    }

    dirs
}

/// Resolve the plan to surface for an ExitPlanMode / PlanReview event, preferring
/// the exact source over the newest-mtime heuristic:
///   1. `tool_input["plan_path"]` — an explicit path, honored if ever provided.
///   2. `tool_input["plan"]` — the markdown CC delivers inline in the hook
///      payload: the precise text the agent emitted, with no filesystem race.
///      Its backing file is located by *content identity* so the edit/re-inject
///      round-trip writes back to the right plan; if CC hasn't flushed the file
///      yet, the inline content is still shown with the newest file as a
///      best-effort writable path.
///   3. Legacy fallback: newest `.md` across the candidate dirs.
fn resolve_active_plan(
    tool_input: &serde_json::Value,
    dirs: &[PathBuf],
) -> Option<(PathBuf, String)> {
    use crate::agents::claude_code::plan::{PlanManager, find_plan_file_by_content};

    let newest = |dirs: &[PathBuf]| -> Option<PathBuf> {
        dirs.iter().find_map(|d| {
            PlanManager::new(d.clone())
                .find_latest_plan()
                .ok()
                .flatten()
        })
    };

    if let Some(path) = tool_input.get("plan_path").and_then(|v| v.as_str()) {
        let path = PathBuf::from(path);
        let content = std::fs::read_to_string(&path).ok()?;
        return Some((path, content));
    }

    if let Some(content) = tool_input
        .get("plan")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
    {
        for dir in dirs {
            if let Some(path) = find_plan_file_by_content(dir, content) {
                return Some((path, content.to_string()));
            }
        }
        let path = newest(dirs).unwrap_or_default();
        return Some((path, content.to_string()));
    }

    let path = newest(dirs)?;
    let content = std::fs::read_to_string(&path).ok()?;
    Some((path, content))
}

pub(crate) fn parse_agent_chain(raw: &serde_json::Value) -> Option<AgentChain> {
    let entries = raw
        .get("agent_chain")?
        .as_array()?
        .iter()
        .map(|item| {
            let pid = u32::try_from(item.get("pid")?.as_u64()?).ok()?;
            let claude = item.get("claude")?.as_bool()?;
            Some((pid, claude))
        })
        .collect::<Option<Vec<_>>>()?;
    let complete = raw
        .get("agent_chain_complete")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    Some(AgentChain { entries, complete })
}

/// Pull-based summaries: `Stop` only writes the cheap, LLM-free pull-marker.
/// Written regardless of the summary opt-in since it is just a pointer; only a
/// top-level Stop moves it. The path is guarded because the marker feeds an
/// on-demand file read to an LLM backend, and a crafted same-uid hook payload
/// must not steer the summarizer at an arbitrary file (e.g. a secret).
fn record_stop_marker(
    db: &crate::db::Database,
    session_id: &str,
    transcript_path: Option<&str>,
    top_level: bool,
) {
    if !top_level {
        return;
    }
    let Some(path) = transcript_path.filter(|p| p.ends_with(".jsonl")) else {
        return;
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    if let Err(e) = db.set_session_transcript(session_id, path, now) {
        tracing::warn!(session_id = %session_id, "persisting pull-marker failed: {e:#}");
    }
}

/// A hook fired by a `claude` nested under the session's own `claude` (e.g. a
/// `claude -p` run from a tool shell) inherits `NERGAL_SESSION_ID` and must not
/// write the session's identity.
pub(crate) fn is_top_level_chain(chain: Option<&AgentChain>, shell_pid: Option<u32>) -> bool {
    let (Some(chain), Some(shell_pid)) = (chain, shell_pid) else {
        return true;
    };
    let Some(shell_idx) = chain.entries.iter().position(|(pid, _)| *pid == shell_pid) else {
        return !chain.complete;
    };
    let mut runs = 0;
    let mut in_run = false;
    for (_, claude) in &chain.entries[..shell_idx] {
        if *claude && !in_run {
            runs += 1;
        }
        in_run = *claude;
    }
    runs < 2
}

pub(crate) fn record_cc_conversation_id(
    db: &crate::db::Database,
    nergal_session_id: &str,
    event: &HookEvent,
) {
    let HookEvent::SessionStart { session_id } = event else {
        return;
    };
    if !crate::agents::claude_code::conversation::is_valid_conversation_id(session_id) {
        return;
    }
    let row = match db.find_session(nergal_session_id) {
        Ok(Some(row)) => row,
        Ok(None) => return,
        Err(e) => {
            tracing::warn!(session_id = %nergal_session_id, "reading session for conversation id failed: {e:#}");
            return;
        }
    };
    if row.agent_id != AgentId::claude_code().as_str()
        || row.agent_internal_session_id.as_deref() == Some(session_id.as_str())
    {
        return;
    }
    if let Err(e) = db.update_agent_internal_session_id(nergal_session_id, session_id) {
        tracing::warn!(session_id = %nergal_session_id, "persisting conversation id failed: {e:#}");
    }
}

/// Binds a Codex session to the thread its rollout reported. Skips a thread
/// another session row already stores: one thread belongs to one session.
pub(crate) fn record_agent_thread_id(
    db: &crate::db::Database,
    nergal_session_id: &str,
    thread_id: &str,
) {
    if uuid::Uuid::parse_str(thread_id).is_err() {
        return;
    }
    let row = match db.find_session(nergal_session_id) {
        Ok(Some(row)) => row,
        Ok(None) => return,
        Err(e) => {
            tracing::warn!(session_id = %nergal_session_id, "reading session for thread id failed: {e:#}");
            return;
        }
    };
    if row.agent_id != AgentId::codex().as_str()
        || row.agent_internal_session_id.as_deref() == Some(thread_id)
    {
        return;
    }
    match db.session_id_for_internal_id(thread_id) {
        Ok(Some(owner)) if owner != nergal_session_id => {
            tracing::debug!(session_id = %nergal_session_id, "thread id already stored on another session");
            return;
        }
        Ok(_) => {}
        Err(e) => {
            tracing::warn!(session_id = %nergal_session_id, "looking up thread id owner failed: {e:#}");
            return;
        }
    }
    if let Err(e) = db.update_agent_internal_session_id(nergal_session_id, thread_id) {
        tracing::warn!(session_id = %nergal_session_id, "persisting thread id failed: {e:#}");
    }
}

#[cfg(unix)]
fn release_plan_review(path: Option<PathBuf>) {
    let Some(path) = path else { return };
    std::thread::spawn(move || {
        if let Err(e) = crate::plan_fifo::write_plan_decision(
            &path,
            b"{\"released\":true}",
            std::time::Duration::from_secs(1),
        ) {
            tracing::warn!("releasing plan review {}: {e}", path.display());
        }
    });
}

#[cfg(not(unix))]
fn release_plan_review(_path: Option<PathBuf>) {}

/// Releases the plan review the agent is blocked on and empties the session's review slot, so a
/// review that ends without a decision leaves nothing for ctl or the panel to act on.
pub(crate) fn close_plan_review(
    agent_state: &AgentRuntimeState,
    plan_state: &SharedPlanState,
    nergal_session_id: &str,
) {
    release_plan_review(
        agent_state
            .claude_code
            .release_pending_plan_fifo(nergal_session_id),
    );
    if let Ok(mut state) = plan_state.lock() {
        state.get_or_create(nergal_session_id).clear_review_plan();
    }
}

pub(crate) fn handle_plan_review(
    emit: &dyn Fn(&str, serde_json::Value),
    db: &SharedDb,
    plan_state: &SharedPlanState,
    agent_state: &AgentRuntimeState,
    event: &HookEvent,
    nergal_session_id: Option<&str>,
    ipc_dir: Option<&std::path::Path>,
) {
    let (tool_input, session_id, fifo_path) = match event {
        HookEvent::PreToolUse {
            tool_name,
            tool_input,
            session_id,
            ..
        } if tool_name == "ExitPlanMode" => (tool_input, session_id, None),
        HookEvent::PlanReview {
            tool_input,
            session_id,
            fifo_path,
            ..
        } => (tool_input, session_id, Some(fifo_path)),
        _ => return,
    };
    let key = nergal_session_id.unwrap_or(session_id);
    let reviewing = fifo_path.is_some();

    let mut resolved = None;
    if let Ok(mut state) = plan_state.lock() {
        if reviewing {
            state.get_or_create(key).clear_review_plan();
        }
        let mut dirs = cc_plan_dirs(db, nergal_session_id);
        let runtime_dir = state.get_or_create(key).plans_dir.clone();
        if !dirs.contains(&runtime_dir) {
            dirs.push(runtime_dir);
        }
        if let Some((path, content)) = resolve_active_plan(tool_input, &dirs) {
            let runtime = state.get_or_create(key);
            runtime.set_plan(path.clone(), content.clone());
            if reviewing {
                runtime.set_review_plan(path.clone(), content.clone());
            }
            resolved = Some((path, content));
        }
    }

    let decision_path = fifo_path.map(|fifo_path| {
        tracing::debug!("PlanReview: fifo_path={fifo_path}");
        register_review_fifo(agent_state, nergal_session_id, fifo_path, ipc_dir)
    });

    match resolved {
        Some((path, content)) => {
            let mut payload = serde_json::json!({
                "path": path.display().to_string(),
                "content": content,
                "session_id": key,
            });
            if let Some(decision_path) = decision_path {
                payload["decision_path"] = serde_json::Value::String(decision_path);
            }
            emit("plan:ready", payload);
        }
        None if reviewing => tracing::warn!(
            "PlanReview: no active plan resolved, the hook waits with no review in the panel"
        ),
        None => {}
    }
}

#[cfg(unix)]
fn register_review_fifo(
    agent_state: &AgentRuntimeState,
    nergal_session_id: Option<&str>,
    fifo_path: &str,
    ipc_dir: Option<&std::path::Path>,
) -> String {
    let decision = crate::plan_fifo::review_decision_path(fifo_path, ipc_dir);
    if decision.is_none() && ipc_dir.is_some() {
        tracing::warn!("PlanReview: FIFO {fifo_path} is outside the IPC dir, not registering");
    }
    if let (Some(path), Some(csid)) = (&decision, nergal_session_id) {
        let new_path = std::path::PathBuf::from(path);
        let replaced = agent_state
            .claude_code
            .register_pending_plan_fifo(csid, new_path.clone());
        release_plan_review(replaced.filter(|old| *old != new_path));
    }
    decision.unwrap_or_default()
}

#[cfg(not(unix))]
fn register_review_fifo(
    agent_state: &AgentRuntimeState,
    nergal_session_id: Option<&str>,
    fifo_path: &str,
    _ipc_dir: Option<&std::path::Path>,
) -> String {
    if let Some(csid) = nergal_session_id {
        let new_path = std::path::PathBuf::from(fifo_path);
        let replaced = agent_state
            .claude_code
            .register_pending_plan_fifo(csid, new_path.clone());
        release_plan_review(replaced.filter(|old| *old != new_path));
    }
    fifo_path.to_string()
}

fn process_event(
    app: &AppHandle,
    event: &HookEvent,
    db: &SharedDb,
    plan_state: &SharedPlanState,
    agent_state: &AgentRuntimeState,
    nergal_session_id: Option<&str>,
    top_level: bool,
) {
    if is_droppable_subagent_event(event) {
        return;
    }
    if nergal_session_id.is_none() {
        tracing::warn!(
            event_type = ?std::any::type_name_of_val(event),
            "dropping hook event: missing nergal_session_id (env var not propagated through PTY shell?)",
        );
        return;
    }

    // Capture background tasks / crons + the closing summary (CC v2.1.150+) so
    // the MCP descriptor can surface them. Every Stop overwrites: empty arrays
    // must clear a prior snapshot (a finished/killed bg task has to stop showing
    // as running), so there is deliberately no "skip empty payloads" gate.
    if top_level
        && let HookEvent::Stop {
            session_id,
            background_tasks,
            session_crons,
            last_assistant_message,
            transcript_path,
            ..
        } = event
    {
        let csid = nergal_session_id.unwrap_or(session_id);
        agent_state.end_turn(
            csid,
            &agent_state.owner_key(csid),
            crate::agents::state::TurnStream::Hooks,
        );
        agent_state.set_session_background(csid, background_tasks.clone(), session_crons.clone());
        agent_state.set_session_last_message(csid, last_assistant_message.clone());
        if let Ok(guard) = db.lock() {
            record_stop_marker(&guard, csid, transcript_path.as_deref(), true);
        }
    }

    if top_level
        && let Some(csid) = nergal_session_id
        && matches!(event, HookEvent::UserPromptSubmit { .. })
    {
        agent_state.begin_turn(
            csid,
            &agent_state.owner_key(csid),
            crate::agents::state::TurnStream::Hooks,
        );
    }

    if top_level
        && let Some(csid) = nergal_session_id
        && let Ok(guard) = db.lock()
    {
        record_cc_conversation_id(&guard, csid, event);
    }

    // Resolve the owning adapter for this session (cache → DB-fallback path
    // lands once the DB schema carries agent_id; until then unknown sessions
    // are tagged claude-code defensively to preserve current behavior). Drop
    // events whose session is fully unknown — they are orphans.
    if let Some(csid) = nergal_session_id
        && agent_state.resolve(csid).is_none()
    {
        tracing::warn!(
            nergal_session_id = %csid,
            event_type = ?std::any::type_name_of_val(event),
            "hook event for session not in agent cache; assuming claude-code (foundation transitional)"
        );
        agent_state.register_session(csid, AgentId::claude_code());
    }

    if let Some(csid) = nergal_session_id {
        let closes_review = match event {
            HookEvent::PostToolUse {
                tool_name,
                agent_id: None,
                ..
            } => tool_name == "ExitPlanMode",
            HookEvent::Stop { .. } | HookEvent::SessionEnd { .. } => true,
            _ => false,
        };
        if closes_review {
            close_plan_review(agent_state, plan_state, csid);
        }
        if let HookEvent::PostToolUse {
            tool_name,
            session_id,
            agent_id: None,
            ..
        } = event
            && tool_name == "ExitPlanMode"
        {
            #[derive(Clone, serde::Serialize)]
            struct ReviewClosed {
                session_id: String,
            }
            let _ = app.emit(
                "plan:review-closed",
                ReviewClosed {
                    session_id: nergal_session_id.unwrap_or(session_id).to_string(),
                },
            );
        }
    }

    // Mirror the frontend `modeMapAtom` into the runtime side-map so the MCP
    // descriptor reports live mode + last_activity instead of the frozen DB
    // row. Telemetry-only events (`mcp_mode` → None) leave the prior state.
    if let Some(csid) = nergal_session_id {
        if let Some(mode) = event.mcp_mode() {
            let keep_wait = agent_state.session_activity(csid).is_some_and(|prev| {
                preserves_background_wait(&prev.mode, prev.waiting_for.as_deref(), event)
            });
            if !keep_wait {
                agent_state.record_activity(csid, mode, event.waiting_for().as_deref());
            }
        }
        // Touched files come from PreToolUse: it is registered unmatched so it
        // fires for every tool (Read included), whereas the PostToolUse hook is
        // matcher-filtered to writes — relying on it would miss reads. Carry the
        // tool name so the descriptor shows how each path was touched.
        let tool_ctx = match event {
            HookEvent::PreToolUse {
                tool_name,
                tool_input,
                ..
            }
            | HookEvent::PostToolUse {
                tool_name,
                tool_input,
                ..
            } => Some((tool_name.as_str(), tool_input)),
            HookEvent::PermissionDenied {
                tool_name,
                tool_input,
                ..
            } => Some((tool_name.as_deref().unwrap_or("tool"), tool_input)),
            _ => None,
        };
        if let Some((tool, input)) = tool_ctx
            && let Some(path) = file_path_from_tool_input(input)
        {
            agent_state.record_touched_file(csid, path, tool);
        }
    }

    // Cross-session delivery liveness drain (cross-session-messaging, finding 3):
    // a `Stop` is the working→idle transition, so deliver any messages that
    // queued while this session was working — for ALL agents, not just CC.
    // `drain_idle` gates on the kill-switch (passed in) and only wakes when the
    // pending queue is non-empty, so this is a no-op when the feature is off or
    // nothing queued. Gated to `Stop` (not `SessionEnd`) so a teardown never
    // wakes a dying PTY.
    if top_level
        && let Some(csid) = nergal_session_id
        && matches!(event, HookEvent::Stop { .. })
        && crate::mcp::messaging::stop_drain_allowed(
            agent_state
                .program_status(csid)
                .as_ref()
                .map(|o| &o.status.state),
        )
    {
        let bridge = crate::mcp::delivery::AppBridge::new(app.clone());
        let cross_session_enabled = crate::config::Config::load().cross_session.enabled;
        // At most ONE PTY paste per idle transition: two bracketed pastes
        // back-to-back race each other's `\r` submit (the second lands before
        // the first's turn starts), leaving a note stuck in the prompt. So the
        // worktree-outcome drain only runs when the cross-session drain pasted
        // nothing this Stop; otherwise it waits for the next idle.
        let delivered = crate::mcp::delivery::drain_idle(db, &bridge, csid, cross_session_enabled);
        if delivered == 0 {
            crate::mcp::messaging::schedule_readiness_poll_for_app(app, csid);
        }
        if delivered == 0
            && let Some(gate) = app.try_state::<crate::mcp::worktree_sessions::WorktreeGateState>()
        {
            crate::mcp::worktree_sessions::drain_worktree_outcomes(&gate, &bridge, csid);
        }
        agent_state.note_launch_stop(csid);
        crate::mcp::delivery::drain_launch_rename(db, &bridge, agent_state, csid);
    }

    let mut frontend_event = FrontendHookEvent::from_hook(event);
    frontend_event.attach_subagent_transcript(event);
    frontend_event.nergal_session_id = nergal_session_id.map(String::from);
    let _ = app.emit("hook:event", &frontend_event);

    // #2 continuous session log — best-effort append for loggable events.
    if let Some(line) = session_log_line(event)
        && let Some((cfg, _)) = session_log_cfg(db, nergal_session_id)
    {
        let _ = crate::obsidian::channels::SessionLogWriter::append_event(&cfg, &line);
    }

    match event {
        HookEvent::SessionStart { session_id } => {
            #[derive(Clone, serde::Serialize)]
            struct SessionStartPayload {
                id: String,
                active: bool,
                cwd: Option<String>,
            }
            let cwd = std::env::current_dir()
                .ok()
                .map(|p| p.display().to_string());
            let _ = app.emit(
                "session:start",
                SessionStartPayload {
                    id: session_id.clone(),
                    active: true,
                    cwd,
                },
            );

            if let Some((cfg, session)) = session_log_cfg(db, nergal_session_id) {
                // Worktree sessions log their worktree; direct sessions fall back
                // to the workspace repo path so Cwd is never a bare "?".
                let log_cwd = session
                    .worktree_path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .or_else(|| {
                        db.lock()
                            .ok()
                            .and_then(|g| {
                                g.workspace_repo_path(&session.workspace_id).ok().flatten()
                            })
                            .map(|p| p.display().to_string())
                    });
                let model = nergal_session_id.and_then(cached_model);
                let _ = crate::obsidian::channels::SessionLogWriter::start_session(
                    &cfg,
                    &session.name,
                    &session.agent_id,
                    model.as_deref(),
                    log_cwd.as_deref(),
                );
            }
        }

        HookEvent::SessionEnd { session_id, reason } => {
            if let Some(csid) = nergal_session_id
                && let Some(browser) = app
                    .try_state::<std::sync::Arc<crate::browser_agent::app_host::AppBrowserAgentHost>>()
            {
                revoke_browser_on_session_end(
                    &**browser,
                    agent_state,
                    csid,
                    top_level,
                    reason.as_deref(),
                );
            }
            if let Some(csid) = nergal_session_id
                && crate::hooks::events::disarms_on_session_end(top_level, reason.as_deref())
            {
                // A late SessionEnd from a dead process must not disarm the newer live PTY.
                if let Some(live) = agent_state.live_pty(csid)
                    && agent_state.program_status_armed(csid, &live)
                {
                    agent_state.disarm_program_status(csid);
                }
            }
            let _ = app.emit("session:end", session_id);
            finalize_session_obsidian(db, nergal_session_id);
        }

        HookEvent::PreToolUse { tool_name, .. } => {
            tracing::debug!("PreToolUse: tool_name={tool_name}");

            handle_plan_review(
                &|name, payload| {
                    let _ = app.emit(name, payload);
                },
                db,
                plan_state,
                agent_state,
                event,
                nergal_session_id,
                crate::platform::ipc_dir().ok().as_deref(),
            );
        }

        HookEvent::PostToolUse {
            tool_name,
            tool_input,
            session_id,
            agent_id,
            ..
        } => {
            tracing::debug!("PostToolUse: tool_name={tool_name}");
            let csid = nergal_session_id.unwrap_or(session_id);
            if tool_name == "AskUserQuestion" {
                #[derive(Clone, serde::Serialize)]
                struct AskUserResolvedPayload {
                    session_id: String,
                }
                let _ = app.emit(
                    "ask:user-resolved",
                    AskUserResolvedPayload {
                        session_id: csid.to_string(),
                    },
                );
            }
            process_task_event(app, tool_name, tool_input, csid, agent_id.as_deref(), db);
            process_file_event(app, tool_name, tool_input, csid);
        }

        HookEvent::Stop {
            session_id,
            transcript_path: Some(path),
            ..
        } => {
            let scan =
                crate::agents::claude_code::cost::scan_transcript(&std::path::PathBuf::from(path));
            let cost = scan.cost;

            let csid = nergal_session_id.unwrap_or(session_id);
            if let Ok(db_guard) = db.lock()
                && let Err(e) = db_guard.upsert_cost(csid, &cost)
            {
                tracing::warn!("upsert_cost failed for session {csid}: {e}");
            }

            #[derive(Clone, serde::Serialize)]
            struct CostUpdate {
                session_id: String,
                input_tokens: u64,
                output_tokens: u64,
                cache_read: u64,
                cache_write: u64,
                total_usd: f64,
            }
            let _ = app.emit(
                "cost:update",
                CostUpdate {
                    session_id: csid.to_string(),
                    input_tokens: cost.input_tokens,
                    output_tokens: cost.output_tokens,
                    cache_read: cost.cache_read_tokens,
                    cache_write: cost.cache_write_tokens,
                    total_usd: cost.total_usd,
                },
            );

            if let Some(effort) = scan.last_effort {
                #[derive(Clone, serde::Serialize)]
                struct EffortLastResponse {
                    session_id: String,
                    effort: String,
                }
                let _ = app.emit(
                    "effort:last-response",
                    EffortLastResponse {
                        session_id: csid.to_string(),
                        effort,
                    },
                );
            }
        }

        HookEvent::Stop {
            transcript_path: None,
            ..
        } => {}

        HookEvent::TaskCompleted { .. } => {}

        HookEvent::TaskCreated {
            session_id,
            tool_input,
            ..
        } => {
            let csid = nergal_session_id.unwrap_or(session_id);
            process_task_event(app, "TaskCreate", tool_input, csid, None, db);
        }

        // Tolerated no-op: the send-gate was removed (2026-06-11), but a
        // stale `nergal hook send user-prompt` entry may keep firing until
        // `nergal hook setup` purges it from the user's settings.
        HookEvent::UserPromptSubmit { .. } => {}

        HookEvent::PlanReview { .. } => {
            handle_plan_review(
                &|name, payload| {
                    let _ = app.emit(name, payload);
                },
                db,
                plan_state,
                agent_state,
                event,
                nergal_session_id,
                crate::platform::ipc_dir().ok().as_deref(),
            );
        }

        HookEvent::CwdChanged { session_id, cwd } => {
            tracing::debug!("CwdChanged: cwd={cwd:?}");

            #[derive(Clone, serde::Serialize)]
            struct CwdChangedPayload {
                session_id: String,
                cwd: String,
            }
            if let Some(dir) = cwd {
                let _ = app.emit(
                    "cwd:changed",
                    CwdChangedPayload {
                        session_id: nergal_session_id.unwrap_or(session_id).to_string(),
                        cwd: dir.clone(),
                    },
                );
            }
        }

        HookEvent::FileChanged {
            session_id,
            file_path,
            event_type,
        } => {
            tracing::debug!("FileChanged: path={file_path:?} type={event_type:?}");

            #[derive(Clone, serde::Serialize)]
            struct FileChangedPayload {
                session_id: String,
                path: String,
                change_type: String,
            }
            if let Some(path) = file_path {
                let _ = app.emit(
                    "file:changed",
                    FileChangedPayload {
                        session_id: nergal_session_id.unwrap_or(session_id).to_string(),
                        path: path.clone(),
                        change_type: event_type.clone().unwrap_or_default(),
                    },
                );
            }
        }

        HookEvent::PermissionDenied {
            session_id,
            tool_name,
            reason,
            ..
        } => {
            tracing::info!("PermissionDenied: tool={tool_name:?} reason={reason:?}");

            #[derive(Clone, serde::Serialize)]
            struct PermissionDeniedPayload {
                session_id: String,
                tool_name: Option<String>,
                reason: Option<String>,
            }
            let _ = app.emit(
                "permission:denied",
                PermissionDeniedPayload {
                    session_id: nergal_session_id.unwrap_or(session_id).to_string(),
                    tool_name: tool_name.clone(),
                    reason: reason.clone(),
                },
            );
        }

        HookEvent::StatusLine {
            session_id,
            model_id,
            model_name,
            context_used_pct,
            context_window_size,
            rate_5h_pct,
            rate_5h_resets_at,
            rate_7d_pct,
            rate_7d_resets_at,
            ..
        } => {
            // Legacy CC statusline payload — translate into the agent-agnostic
            // AgentStatus shape so the frontend has a single listener. Kept
            // for back-compat while installed statusline scripts still emit
            // the old hook_event_name.
            cache_model(nergal_session_id, model_name);
            emit_agent_status(
                app,
                AgentStatusEmit {
                    session_id: nergal_session_id.unwrap_or(session_id),
                    agent_id: Some("claude-code"),
                    model_id: model_id.clone(),
                    model_name: model_name.clone(),
                    session_started_at: None,
                    context_used_pct: *context_used_pct,
                    context_window_size: *context_window_size,
                    rate_5h_pct: *rate_5h_pct,
                    rate_5h_resets_at: *rate_5h_resets_at,
                    rate_7d_pct: *rate_7d_pct,
                    rate_7d_resets_at: *rate_7d_resets_at,
                    effort_level: None,
                    prompt_cache: None,
                    github_pr: None,
                },
            );
        }

        HookEvent::AgentStatus {
            session_id,
            agent_id,
            model_id,
            model_name,
            session_started_at,
            context_used_pct,
            context_window_size,
            rate_5h_pct,
            rate_5h_resets_at,
            rate_7d_pct,
            rate_7d_resets_at,
            effort_level,
            prompt_cache,
            github_pr,
        } => {
            cache_model(nergal_session_id, model_name);
            log_pr_signature_change(nergal_session_id.unwrap_or(session_id), github_pr);
            emit_agent_status(
                app,
                AgentStatusEmit {
                    session_id: nergal_session_id.unwrap_or(session_id),
                    agent_id: agent_id.as_deref(),
                    model_id: model_id.clone(),
                    model_name: model_name.clone(),
                    session_started_at: *session_started_at,
                    context_used_pct: *context_used_pct,
                    context_window_size: *context_window_size,
                    rate_5h_pct: *rate_5h_pct,
                    rate_5h_resets_at: *rate_5h_resets_at,
                    rate_7d_pct: *rate_7d_pct,
                    rate_7d_resets_at: *rate_7d_resets_at,
                    effort_level: effort_level.clone(),
                    prompt_cache: prompt_cache.as_deref().cloned(),
                    github_pr: github_pr.clone(),
                },
            );
        }

        HookEvent::AgentThreadId { .. } => {}

        HookEvent::AskUser {
            session_id,
            tool_input: _,
            fifo_path: _,
        } => {
            #[derive(Clone, serde::Serialize)]
            struct AskUserPendingPayload {
                session_id: String,
            }
            let _ = app.emit(
                "ask:user-pending",
                AskUserPendingPayload {
                    session_id: nergal_session_id.unwrap_or(session_id).to_string(),
                },
            );
        }

        HookEvent::Notification {
            session_id,
            notification_type,
            message,
        } => {
            tracing::debug!("Notification: type={notification_type:?} message={message:?}");
            let csid = nergal_session_id.unwrap_or(session_id);
            if notification_type.as_deref() == Some("agent_completed") {
                #[derive(Clone, serde::Serialize)]
                struct BackgroundCompletedPayload {
                    session_id: String,
                    message: Option<String>,
                }
                let _ = app.emit(
                    "agent:background-completed",
                    BackgroundCompletedPayload {
                        session_id: csid.to_string(),
                        message: message.clone(),
                    },
                );
                if let Some(activity) = agent_state.session_activity(csid)
                    && let Some(mode) = mcp_activity_after_completion(
                        &activity.mode,
                        activity.waiting_for.as_deref(),
                    )
                {
                    let busy_before = crate::mcp::messaging::delivery_busy(agent_state, csid);
                    agent_state.record_activity(csid, mode, None);
                    if crate::mcp::messaging::ready_transition(
                        busy_before,
                        crate::mcp::messaging::delivery_busy(agent_state, csid),
                    ) {
                        crate::mcp::messaging::schedule_ready_drain_for_app(app, csid);
                    }
                }
            } else {
                #[derive(Clone, serde::Serialize)]
                struct AttentionPendingPayload {
                    session_id: String,
                    notification_type: Option<String>,
                    message: Option<String>,
                }
                let _ = app.emit(
                    "attention:pending",
                    AttentionPendingPayload {
                        session_id: csid.to_string(),
                        notification_type: notification_type.clone(),
                        message: message.clone(),
                    },
                );
            }
        }

        HookEvent::SubagentStart { .. } | HookEvent::SubagentStop { .. } => {}
    }
}

/// Inputs for [`emit_agent_status`]. Borrows where it can so the caller
/// (the dispatcher's match arm) doesn't have to clone everything.
pub(crate) struct AgentStatusEmit<'a> {
    pub session_id: &'a str,
    pub agent_id: Option<&'a str>,
    pub model_id: Option<String>,
    pub model_name: Option<String>,
    pub session_started_at: Option<u64>,
    pub context_used_pct: Option<f64>,
    pub context_window_size: Option<u64>,
    pub rate_5h_pct: Option<f64>,
    pub rate_5h_resets_at: Option<u64>,
    pub rate_7d_pct: Option<f64>,
    pub rate_7d_resets_at: Option<u64>,
    pub effort_level: Option<String>,
    pub prompt_cache: Option<PromptCacheStatus>,
    pub github_pr: Option<GithubPr>,
}

#[derive(Clone, serde::Serialize)]
pub(crate) struct AgentStatusPayload {
    session_id: String,
    agent_id: Option<String>,
    model_id: Option<String>,
    model_name: Option<String>,
    session_started_at: Option<u64>,
    context_used_pct: Option<f64>,
    context_window_size: Option<u64>,
    rate_5h_pct: Option<f64>,
    rate_5h_resets_at: Option<u64>,
    rate_7d_pct: Option<f64>,
    rate_7d_resets_at: Option<u64>,
    effort_level: Option<String>,
    prompt_cache: Option<PromptCacheStatus>,
    github_pr: Option<GithubPr>,
}

pub(crate) fn agent_status_payload(status: AgentStatusEmit<'_>) -> AgentStatusPayload {
    AgentStatusPayload {
        session_id: status.session_id.to_string(),
        agent_id: status.agent_id.map(str::to_string),
        model_id: status.model_id,
        model_name: status.model_name,
        session_started_at: status.session_started_at,
        context_used_pct: status.context_used_pct,
        context_window_size: status.context_window_size,
        rate_5h_pct: status.rate_5h_pct,
        rate_5h_resets_at: status.rate_5h_resets_at,
        rate_7d_pct: status.rate_7d_pct,
        rate_7d_resets_at: status.rate_7d_resets_at,
        effort_level: status.effort_level,
        prompt_cache: status.prompt_cache,
        github_pr: status.github_pr,
    }
}

/// Emit `agent:status-update` to the frontend. Single emit path so every
/// adapter (CC statusline script, Pi/Codex Cost translation, future
/// OpenCode SSE) reaches the frontend through the same listener.
pub(crate) fn emit_agent_status(app: &AppHandle, status: AgentStatusEmit<'_>) {
    let _ = app.emit("agent:status-update", agent_status_payload(status));
}

/// The file a tool's input names, if any. Permissive across the common key
/// spellings so non-CC agents (Pi, Codex) surface too. Shared by the
/// writes-only panel emitter and the MCP `recently_touched_files` capture.
fn file_path_from_tool_input(tool_input: &serde_json::Value) -> Option<&str> {
    tool_input
        .get("file_path")
        .or_else(|| tool_input.get("filePath"))
        .or_else(|| tool_input.get("path"))
        .and_then(|v| v.as_str())
}

/// Extracts file_path from any tool whose input names a file and emits
/// files:modified. Detection is permissive (presence of `file_path` /
/// `filePath` / `path` in the input) rather than a hardcoded tool-name
/// allowlist, so non-CC agents (Pi, Codex) — whose tools are named
/// differently — still surface their file edits.
fn process_file_event(
    app: &AppHandle,
    tool_name: &str,
    tool_input: &serde_json::Value,
    session_id: &str,
) {
    // Skip read-only tools so the panel doesn't flood with files we only
    // looked at. Anything not on this list and that exposes a file_path is
    // assumed to be a write.
    let is_read_only = matches!(tool_name, "Read" | "Glob" | "Grep" | "LS");
    if is_read_only {
        return;
    }

    let Some(path) = file_path_from_tool_input(tool_input) else {
        return;
    };

    #[derive(Clone, serde::Serialize)]
    struct FileModified {
        session_id: String,
        path: String,
        tool: String,
    }

    tracing::debug!("file modified: {path} by {tool_name}");
    let _ = app.emit(
        "files:modified",
        FileModified {
            session_id: session_id.to_string(),
            path: path.to_string(),
            tool: tool_name.to_string(),
        },
    );

    // Notify OpenSpec panel when specs are modified
    if path.contains("/openspec/") {
        let _ = app.emit("openspec:changed", ());
    }
}

fn apply_codex_update_plan(
    app: &AppHandle,
    tool_input: &serde_json::Value,
    session_id: &str,
    payload_agent_id: Option<&str>,
    db: &SharedDb,
) {
    use crate::agents::codex::plan_tasks::{
        apply_codex_plan, codex_plan_applies, plan_tasks_from_input,
    };

    let Ok(db_guard) = db.lock() else {
        return;
    };
    let Ok(Some(session)) = db_guard.find_session(session_id) else {
        return;
    };
    if !codex_plan_applies(&session.agent_id, payload_agent_id, "update_plan") {
        if session.agent_id == crate::agents::AgentId::codex().as_str() {
            tracing::debug!("update_plan ignored: sub-agent event ({payload_agent_id:?})");
        }
        return;
    }
    let Some(tasks) = plan_tasks_from_input(session_id, tool_input) else {
        let raw = tool_input.to_string();
        let shown: String = raw.chars().take(500).collect();
        tracing::debug!("update_plan parser returned None, tool_input={shown}");
        return;
    };
    let plan_tasks = apply_codex_plan(&db_guard, session_id, tasks);
    let plan_ids: std::collections::HashSet<String> =
        plan_tasks.iter().map(|t| t.id.clone()).collect();
    let mut visible: Vec<crate::tasks::Task> = db_guard
        .get_visible_tasks(session_id)
        .unwrap_or_default()
        .into_iter()
        .filter(|t| !plan_ids.contains(&t.id))
        .collect();
    visible.extend(plan_tasks);
    drop(db_guard);

    #[derive(Clone, serde::Serialize)]
    struct TasksUpdate {
        session_id: String,
        tasks: Vec<crate::tasks::Task>,
    }
    let _ = app.emit(
        "tasks:update",
        TasksUpdate {
            session_id: session_id.to_string(),
            tasks: visible,
        },
    );
}

/// Routes task-related tool events to SQLite.
fn process_task_event(
    app: &AppHandle,
    tool_name: &str,
    tool_input: &serde_json::Value,
    session_id: &str,
    payload_agent_id: Option<&str>,
    db: &SharedDb,
) {
    if tool_name == "update_plan" {
        apply_codex_update_plan(app, tool_input, session_id, payload_agent_id, db);
        return;
    }

    // TodoWrite is a full-replacement operation: the `todos` array is CC's
    // authoritative state for the session. There is no `command` field — the
    // old branch that checked for one silently dropped every TodoWrite event,
    // which is the root cause of BUG-07(a).
    if tool_name == "TodoWrite" {
        let Some(todos) = tool_input.get("todos").and_then(|v| v.as_array()) else {
            return;
        };

        let new_tasks: Vec<crate::tasks::Task> = todos
            .iter()
            .filter_map(|t| {
                let id = t.get("id").and_then(|v| v.as_str())?.to_string();
                // CC uses "content"; fall back to "subject" for non-CC adapters.
                let subject = t
                    .get("content")
                    .or_else(|| t.get("subject"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let description = t
                    .get("description")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let status = match t
                    .get("status")
                    .and_then(|v| v.as_str())
                    .unwrap_or("pending")
                {
                    "completed" | "done" => crate::tasks::TaskStatus::Completed,
                    "in_progress" => crate::tasks::TaskStatus::InProgress,
                    _ => crate::tasks::TaskStatus::Pending,
                };
                Some(crate::tasks::Task {
                    id,
                    subject,
                    description,
                    status,
                    active_form: None,
                    blocked_by: vec![],
                })
            })
            .collect();

        let incoming_ids: std::collections::HashSet<&str> =
            new_tasks.iter().map(|t| t.id.as_str()).collect();

        let visible: Vec<crate::tasks::Task>;

        if let Ok(db_guard) = db.lock() {
            // User-tombstoned IDs must not be resurrected even when CC still
            // carries the task in its in-memory list after "Clear completed".
            let tombstoned: std::collections::HashSet<String> = db_guard
                .get_tombstoned_task_ids(session_id)
                .unwrap_or_default()
                .into_iter()
                .collect();

            // Tombstone any visible task CC dropped from its list.
            if let Ok(existing) = db_guard.get_visible_tasks(session_id) {
                for task in &existing {
                    if !incoming_ids.contains(task.id.as_str()) {
                        let _ = db_guard.mark_task_deleted(session_id, &task.id);
                    }
                }
            }

            for task in &new_tasks {
                if !tombstoned.contains(&task.id) {
                    let _ = db_guard.upsert_task(session_id, task);
                }
            }

            visible = new_tasks
                .into_iter()
                .filter(|t| !tombstoned.contains(&t.id))
                .collect();
        } else {
            visible = new_tasks;
        }

        #[derive(Clone, serde::Serialize)]
        struct TasksUpdate {
            session_id: String,
            tasks: Vec<crate::tasks::Task>,
        }
        let _ = app.emit(
            "tasks:update",
            TasksUpdate {
                session_id: session_id.to_string(),
                tasks: visible,
            },
        );
        return;
    }

    let (is_task_create, is_task_update) = if tool_name == "TodoUpdate" || tool_name == "Task" {
        let command = tool_input
            .get("command")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        (
            command == "create" || command == "add",
            command == "update" || command == "delete" || command == "complete",
        )
    } else {
        (tool_name == "TaskCreate", tool_name == "TaskUpdate")
    };

    if !is_task_create && !is_task_update {
        return;
    }

    let mut store = crate::tasks::TaskStore::new();

    if let Ok(db_guard) = db.lock()
        && let Ok(existing) = db_guard.get_visible_tasks(session_id)
    {
        for task in existing {
            store.import_task(task);
        }
    }

    if is_task_create {
        store.apply_create(tool_input);
    } else {
        let matched = store.apply_update(tool_input);
        if !matched {
            // Surface mismatches so a future BUG-21-style repro has a log
            // trail showing which taskId we couldn't find — silent drops
            // hid the issue last quarter.
            let task_id = tool_input
                .get("taskId")
                .and_then(|v| v.as_str())
                .unwrap_or("<missing>");
            let known_ids: Vec<&str> = store.all_tasks().map(|t| t.id.as_str()).collect();
            tracing::warn!(
                "task update missed: tool={tool_name} taskId={task_id} known={known_ids:?}"
            );
        }
    }

    if let Ok(db_guard) = db.lock() {
        for task in store.all_tasks() {
            let _ = db_guard.upsert_task(session_id, task);
        }
    }

    let tasks: Vec<_> = store.visible_tasks().cloned().collect();
    #[derive(Clone, serde::Serialize)]
    struct TasksUpdate {
        session_id: String,
        tasks: Vec<crate::tasks::Task>,
    }
    let _ = app.emit(
        "tasks:update",
        TasksUpdate {
            session_id: session_id.to_string(),
            tasks,
        },
    );
}

// `process_event`'s full dispatch (the match arms above) takes `&AppHandle`,
// `&SharedDb`, `&SharedPlanState`, `&AgentRuntimeState` together and emits
// through the live Tauri event bus; the crate has no `tauri::test` mocking
// feature enabled anywhere (`Cargo.toml`'s `tauri` dependency declares
// `features = []`, and no test in the codebase constructs an `AppHandle`),
// so driving the full side-effecting router is out of reach without adding
// that seam. What IS reachable — and is exactly the event→action *decision*
// surface the router computes before any side effect fires — are the pure
// helpers below: `FrontendHookEvent::from_hook` (the shape emitted for every
// hook event variant on `hook:event`), `resolve_active_plan` (the plan-review
// resolution priority, the highest-blast-radius branch per design D1),
// `session_log_line` (the #2 log line per event), and `file_path_from_tool_input`
// (the file-touch extraction shared by the panel emitter and MCP capture).
// Untested: DB writes, agent_state mutations, and the actual `app.emit` calls
// inside `process_event`'s match arms — those require either a live app or a
// `route_event(event, ctx) -> Vec<Action>` extraction (design D2), which is a
// substantially larger, non-behavior-preserving restructuring of a ~400-line
// effect-per-branch function and was judged out of scope for this pass.
#[cfg(test)]
#[path = "server_identity_tests.rs"]
mod identity_tests;

#[cfg(test)]
#[path = "hook_identity_tests.rs"]
mod hook_identity_tests;

#[cfg(test)]
#[path = "agent_owner_tests.rs"]
mod agent_owner_tests;

#[cfg(test)]
#[path = "pr_signature_tests.rs"]
mod pr_signature_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // -- resolve_active_plan: task 1.2 (active plan found / absent / ambiguous) --

    #[test]
    fn resolve_active_plan_uses_explicit_plan_path_when_present() {
        let dir = tempfile::tempdir().unwrap();
        let plan_path = dir.path().join("explicit.md");
        std::fs::write(&plan_path, "explicit content").unwrap();
        let tool_input = json!({ "plan_path": plan_path.display().to_string() });

        let result = resolve_active_plan(&tool_input, &[]);

        assert_eq!(result, Some((plan_path, "explicit content".to_string())));
    }

    #[test]
    fn resolve_active_plan_none_when_explicit_path_unreadable() {
        let tool_input = json!({ "plan_path": "/nonexistent/dir/plan.md" });

        assert!(resolve_active_plan(&tool_input, &[]).is_none());
    }

    #[test]
    fn resolve_active_plan_finds_correct_dir_by_content_match() {
        // Ambiguous case: two candidate dirs, only the second holds the file whose
        // content matches — proves content-identity search, not "first dir wins".
        let dir_a = tempfile::tempdir().unwrap();
        let dir_b = tempfile::tempdir().unwrap();
        std::fs::write(dir_a.path().join("other.md"), "unrelated plan").unwrap();
        let target = dir_b.path().join("target.md");
        std::fs::write(&target, "the real plan text").unwrap();

        let tool_input = json!({ "plan": "the real plan text" });
        let dirs = vec![dir_a.path().to_path_buf(), dir_b.path().to_path_buf()];
        let result = resolve_active_plan(&tool_input, &dirs);

        assert_eq!(result, Some((target, "the real plan text".to_string())));
    }

    #[test]
    fn resolve_active_plan_falls_back_to_inline_content_when_no_file_matches() {
        // CC delivered the plan text inline but hasn't flushed it to disk yet —
        // still returns the content with a best-effort (possibly default) path.
        let dir = tempfile::tempdir().unwrap();
        let tool_input = json!({ "plan": "not yet flushed to disk" });
        let dirs = vec![dir.path().to_path_buf()];

        let result = resolve_active_plan(&tool_input, &dirs);

        assert_eq!(
            result,
            Some((PathBuf::default(), "not yet flushed to disk".to_string()))
        );
    }

    #[test]
    fn resolve_active_plan_treats_empty_plan_string_as_missing() {
        let dir = tempfile::tempdir().unwrap();
        let plan_path = dir.path().join("only.md");
        std::fs::write(&plan_path, "only content").unwrap();
        let tool_input = json!({ "plan": "" });
        let dirs = vec![dir.path().to_path_buf()];

        let result = resolve_active_plan(&tool_input, &dirs);

        assert_eq!(result, Some((plan_path, "only content".to_string())));
    }

    #[test]
    fn resolve_active_plan_legacy_fallback_uses_newest_md_file() {
        let dir = tempfile::tempdir().unwrap();
        let plan_path = dir.path().join("legacy.md");
        std::fs::write(&plan_path, "legacy content").unwrap();
        let tool_input = json!({});
        let dirs = vec![dir.path().to_path_buf()];

        let result = resolve_active_plan(&tool_input, &dirs);

        assert_eq!(result, Some((plan_path, "legacy content".to_string())));
    }

    #[test]
    fn resolve_active_plan_none_when_nothing_to_resolve() {
        let dir = tempfile::tempdir().unwrap();
        let tool_input = json!({});

        assert!(resolve_active_plan(&tool_input, &[dir.path().to_path_buf()]).is_none());
        assert!(resolve_active_plan(&tool_input, &[]).is_none());
    }

    // -- FrontendHookEvent::from_hook: event→emitted-shape mapping for every variant --

    #[test]
    fn from_hook_maps_every_event_variant_to_its_event_type() {
        let cases: Vec<(HookEvent, &str)> = vec![
            (
                HookEvent::SessionStart {
                    session_id: "s".into(),
                },
                "session_start",
            ),
            (
                HookEvent::SessionEnd {
                    session_id: "s".into(),
                    reason: None,
                },
                "session_end",
            ),
            (
                HookEvent::PreToolUse {
                    session_id: "s".into(),
                    tool_name: "Read".into(),
                    tool_input: json!({"a": 1}),
                    agent_id: None,
                    agent_type: None,
                },
                "pre_tool_use",
            ),
            (
                HookEvent::PostToolUse {
                    session_id: "s".into(),
                    tool_name: "Read".into(),
                    tool_input: json!({}),
                    tool_result: None,
                    agent_id: None,
                    agent_type: None,
                },
                "post_tool_use",
            ),
            (
                HookEvent::Stop {
                    session_id: "s".into(),
                    stop_reason: Some("end_turn".into()),
                    transcript_path: Some("/t.jsonl".into()),
                    background_tasks: vec![],
                    session_crons: vec![],
                    last_assistant_message: None,
                },
                "stop",
            ),
            (
                HookEvent::TaskCompleted {
                    session_id: "s".into(),
                    task_id: None,
                    task_subject: Some("Fix bug".into()),
                },
                "task_completed",
            ),
            (
                HookEvent::UserPromptSubmit {
                    session_id: "s".into(),
                },
                "user_prompt_submit",
            ),
            (
                HookEvent::TaskCreated {
                    session_id: "s".into(),
                    task_id: None,
                    task_subject: Some("New task".into()),
                    tool_input: json!({}),
                },
                "task_created",
            ),
            (
                HookEvent::PlanReview {
                    session_id: "s".into(),
                    tool_name: "ExitPlanMode".into(),
                    tool_input: json!({}),
                    fifo_path: "/f".into(),
                },
                "plan_review",
            ),
            (
                HookEvent::AskUser {
                    session_id: "s".into(),
                    tool_input: json!({}),
                    fifo_path: "/f".into(),
                },
                "ask_user",
            ),
            (
                HookEvent::Notification {
                    session_id: "s".into(),
                    notification_type: Some("permission_prompt".into()),
                    message: None,
                },
                "notification",
            ),
            (
                HookEvent::CwdChanged {
                    session_id: "s".into(),
                    cwd: Some("/cwd".into()),
                },
                "cwd_changed",
            ),
            (
                HookEvent::FileChanged {
                    session_id: "s".into(),
                    file_path: Some("/f.rs".into()),
                    event_type: Some("modified".into()),
                },
                "file_changed",
            ),
            (
                HookEvent::PermissionDenied {
                    session_id: "s".into(),
                    tool_name: Some("Bash".into()),
                    tool_input: json!({}),
                    reason: Some("no".into()),
                },
                "permission_denied",
            ),
            (
                HookEvent::StatusLine {
                    session_id: "s".into(),
                    model_id: None,
                    model_name: None,
                    context_used_pct: None,
                    context_remaining_pct: None,
                    context_window_size: None,
                    rate_5h_pct: None,
                    rate_5h_resets_at: None,
                    rate_7d_pct: None,
                    rate_7d_resets_at: None,
                    duration_ms: None,
                    api_duration_ms: None,
                    lines_added: None,
                    lines_removed: None,
                },
                "statusline",
            ),
            (
                HookEvent::AgentStatus {
                    session_id: "s".into(),
                    agent_id: None,
                    model_id: None,
                    model_name: None,
                    session_started_at: None,
                    context_used_pct: None,
                    context_window_size: None,
                    rate_5h_pct: None,
                    rate_5h_resets_at: None,
                    rate_7d_pct: None,
                    rate_7d_resets_at: None,
                    effort_level: None,
                    prompt_cache: None,
                    github_pr: None,
                },
                "agent_status",
            ),
            (
                HookEvent::SubagentStart {
                    session_id: "s".into(),
                    agent_id: Some("a1".into()),
                    agent_type: Some("Explore".into()),
                },
                "subagent_start",
            ),
            (
                HookEvent::SubagentStop {
                    session_id: "s".into(),
                    agent_id: Some("a1".into()),
                    agent_type: Some("Explore".into()),
                    last_assistant_message: None,
                    effort: serde_json::Value::Null,
                    agent_transcript_path: None,
                },
                "subagent_stop",
            ),
        ];

        assert_eq!(
            cases.len(),
            18,
            "every HookEvent variant must appear exactly once above"
        );

        for (event, expected_type) in cases {
            let fe = FrontendHookEvent::from_hook(&event);
            assert_eq!(fe.event_type, expected_type);
            assert_eq!(fe.session_id, "s");
        }
    }

    #[test]
    fn from_hook_stop_carries_reason_and_transcript_path() {
        let event = HookEvent::Stop {
            session_id: "s".into(),
            stop_reason: Some("end_turn".into()),
            transcript_path: Some("/tmp/t.jsonl".into()),
            background_tasks: vec![],
            session_crons: vec![],
            last_assistant_message: None,
        };

        let fe = FrontendHookEvent::from_hook(&event);

        assert_eq!(fe.stop_reason.as_deref(), Some("end_turn"));
        assert_eq!(fe.transcript_path.as_deref(), Some("/tmp/t.jsonl"));
        assert!(fe.tool_name.is_none());
    }

    #[test]
    fn from_hook_permission_denied_reuses_the_stop_reason_slot_for_reason() {
        // PermissionDenied has no dedicated "reason" field on FrontendHookEvent —
        // it's carried in stop_reason. Locking this down so a future refactor of
        // the flat frontend shape doesn't silently drop it.
        let event = HookEvent::PermissionDenied {
            session_id: "s".into(),
            tool_name: Some("Bash".into()),
            tool_input: json!({"command": "rm -rf /"}),
            reason: Some("destructive command".into()),
        };

        let fe = FrontendHookEvent::from_hook(&event);

        assert_eq!(fe.tool_name.as_deref(), Some("Bash"));
        assert_eq!(fe.stop_reason.as_deref(), Some("destructive command"));
        assert_eq!(fe.tool_input, Some(json!({"command": "rm -rf /"})));
    }

    #[test]
    fn from_hook_subagent_start_serializes_agent_identity() {
        let event = HookEvent::SubagentStart {
            session_id: "s".into(),
            agent_id: Some("a1".into()),
            agent_type: Some("Explore".into()),
        };

        let v = serde_json::to_value(FrontendHookEvent::from_hook(&event)).unwrap();

        assert_eq!(v["event_type"], "subagent_start");
        assert_eq!(v["agent_id"], "a1");
        assert_eq!(v["agent_type"], "Explore");
        assert!(v.get("agent_message").is_none());
        assert!(v.get("effort_level").is_none());
    }

    #[test]
    fn from_hook_subagent_stop_serializes_message_and_effort() {
        let event = HookEvent::SubagentStop {
            session_id: "s".into(),
            agent_id: Some("a1".into()),
            agent_type: Some("Plan".into()),
            last_assistant_message: Some("plan ready".into()),
            effort: json!({"level": "high"}),
            agent_transcript_path: None,
        };

        let v = serde_json::to_value(FrontendHookEvent::from_hook(&event)).unwrap();

        assert_eq!(v["event_type"], "subagent_stop");
        assert_eq!(v["agent_id"], "a1");
        assert_eq!(v["agent_type"], "Plan");
        assert_eq!(v["agent_message"], "plan ready");
        assert_eq!(v["effort_level"], "high");
    }

    fn subagent_stop_with_transcript(message: Option<&str>, path: &str) -> HookEvent {
        HookEvent::SubagentStop {
            session_id: "s".into(),
            agent_id: Some("a1".into()),
            agent_type: Some("Explore".into()),
            last_assistant_message: message.map(str::to_string),
            effort: serde_json::Value::Null,
            agent_transcript_path: Some(path.into()),
        }
    }

    fn transcript_file(text: &str) -> tempfile::NamedTempFile {
        use std::io::Write;
        let mut f = tempfile::NamedTempFile::new().unwrap();
        writeln!(
            f,
            r#"{{"type":"assistant","message":{{"id":"m","content":[{{"type":"text","text":"{text}"}}],"usage":{{"input_tokens":2,"cache_creation_input_tokens":8,"cache_read_input_tokens":90,"output_tokens":5}}}}}}"#
        )
        .unwrap();
        f
    }

    #[test]
    fn subagent_stop_without_message_takes_transcript_text_and_tokens() {
        let f = transcript_file("last words");
        let event = subagent_stop_with_transcript(Some(""), f.path().to_str().unwrap());
        let mut fe = FrontendHookEvent::from_hook(&event);
        fe.attach_subagent_transcript(&event);
        assert_eq!(fe.agent_message.as_deref(), Some("last words"));
        assert_eq!(fe.agent_tokens, Some(100));
    }

    #[test]
    fn subagent_stop_keeps_payload_message_over_transcript_text() {
        let f = transcript_file("from transcript");
        let event = subagent_stop_with_transcript(Some("from payload"), f.path().to_str().unwrap());
        let mut fe = FrontendHookEvent::from_hook(&event);
        fe.attach_subagent_transcript(&event);
        assert_eq!(fe.agent_message.as_deref(), Some("from payload"));
        assert_eq!(fe.agent_tokens, Some(100));
    }

    #[test]
    fn subagent_stop_with_unreadable_transcript_leaves_fields_absent() {
        let event = subagent_stop_with_transcript(None, "/nonexistent/agent.jsonl");
        let mut fe = FrontendHookEvent::from_hook(&event);
        fe.attach_subagent_transcript(&event);
        let v = serde_json::to_value(&fe).unwrap();
        assert!(v.get("agent_message").is_none());
        assert!(v.get("agent_tokens").is_none());
    }

    #[test]
    fn from_hook_subagent_stop_omits_absent_optionals() {
        let event = HookEvent::SubagentStop {
            session_id: "s".into(),
            agent_id: None,
            agent_type: None,
            last_assistant_message: None,
            effort: serde_json::Value::Null,
            agent_transcript_path: None,
        };

        let v = serde_json::to_value(FrontendHookEvent::from_hook(&event)).unwrap();

        for key in ["agent_id", "agent_type", "agent_message", "effort_level"] {
            assert!(v.get(key).is_none(), "{key} must be absent");
        }
    }

    #[test]
    fn from_hook_tool_events_omit_agent_keys_when_absent() {
        let pre = HookEvent::PreToolUse {
            session_id: "s".into(),
            tool_name: "Read".into(),
            tool_input: json!({}),
            agent_id: None,
            agent_type: None,
        };
        let post = HookEvent::PostToolUse {
            session_id: "s".into(),
            tool_name: "Read".into(),
            tool_input: json!({}),
            tool_result: None,
            agent_id: None,
            agent_type: None,
        };

        for event in [pre, post] {
            let v = serde_json::to_value(FrontendHookEvent::from_hook(&event)).unwrap();
            for key in ["agent_id", "agent_type", "agent_message", "effort_level"] {
                assert!(v.get(key).is_none(), "{key} must be absent");
            }
        }
    }

    #[test]
    fn from_hook_tool_events_forward_agent_keys_when_present() {
        let pre = HookEvent::PreToolUse {
            session_id: "s".into(),
            tool_name: "SubagentHandback".into(),
            tool_input: json!({"message": "report"}),
            agent_id: Some("a1".into()),
            agent_type: Some("Explore".into()),
        };
        let post = HookEvent::PostToolUse {
            session_id: "s".into(),
            tool_name: "Bash".into(),
            tool_input: json!({}),
            tool_result: None,
            agent_id: Some("a1".into()),
            agent_type: None,
        };

        let v = serde_json::to_value(FrontendHookEvent::from_hook(&pre)).unwrap();
        assert_eq!(v["agent_id"], "a1");
        assert_eq!(v["agent_type"], "Explore");
        let v = serde_json::to_value(FrontendHookEvent::from_hook(&post)).unwrap();
        assert_eq!(v["agent_id"], "a1");
        assert!(v.get("agent_type").is_none());
    }

    #[test]
    fn pre_tool_use_payload_deserializes_agent_fields() {
        let json = r#"{"hook_event_name":"PreToolUse","session_id":"s","tool_name":"Bash","agent_id":"a1","agent_type":"Explore"}"#;
        match serde_json::from_str::<HookEvent>(json).unwrap() {
            HookEvent::PreToolUse {
                agent_id,
                agent_type,
                ..
            } => {
                assert_eq!(agent_id.as_deref(), Some("a1"));
                assert_eq!(agent_type.as_deref(), Some("Explore"));
            }
            _ => panic!("expected PreToolUse"),
        }
    }

    #[test]
    fn subagent_events_without_agent_type_are_droppable() {
        let start = |t: Option<&str>| HookEvent::SubagentStart {
            session_id: "s".into(),
            agent_id: Some("a1".into()),
            agent_type: t.map(str::to_string),
        };
        let stop = |t: Option<&str>| HookEvent::SubagentStop {
            session_id: "s".into(),
            agent_id: Some("a1".into()),
            agent_type: t.map(str::to_string),
            last_assistant_message: None,
            effort: serde_json::Value::Null,
            agent_transcript_path: None,
        };

        assert!(is_droppable_subagent_event(&start(None)));
        assert!(is_droppable_subagent_event(&start(Some(""))));
        assert!(is_droppable_subagent_event(&stop(None)));
        assert!(is_droppable_subagent_event(&stop(Some(""))));
        assert!(!is_droppable_subagent_event(&start(Some("Explore"))));
        assert!(!is_droppable_subagent_event(&stop(Some("Explore"))));
    }

    #[test]
    fn non_subagent_events_are_never_droppable() {
        let events = vec![
            HookEvent::SessionStart {
                session_id: "s".into(),
            },
            HookEvent::PreToolUse {
                session_id: "s".into(),
                tool_name: "Agent".into(),
                tool_input: json!({}),
                agent_id: None,
                agent_type: None,
            },
            HookEvent::Notification {
                session_id: "s".into(),
                notification_type: None,
                message: None,
            },
        ];
        for ev in events {
            assert!(!is_droppable_subagent_event(&ev));
        }
    }

    #[test]
    fn background_input_wait_resets_to_idle_on_completion() {
        assert_eq!(
            mcp_activity_after_completion(
                "needs_attention",
                Some("background agent: Pick a branch")
            ),
            Some("idle")
        );
        assert_eq!(
            mcp_activity_after_completion("needs_attention", Some("background agent")),
            Some("idle")
        );
    }

    #[test]
    fn other_waits_survive_background_completion() {
        assert_eq!(
            mcp_activity_after_completion("needs_attention", Some("permission for Bash")),
            None
        );
        assert_eq!(
            mcp_activity_after_completion("needs_attention", Some("plan review")),
            None
        );
        assert_eq!(
            mcp_activity_after_completion("needs_attention", Some("answering a question")),
            None
        );
        assert_eq!(mcp_activity_after_completion("needs_attention", None), None);
    }

    #[test]
    fn background_completion_leaves_non_attention_modes_alone() {
        assert_eq!(
            mcp_activity_after_completion("running", Some("background agent: x")),
            None
        );
        assert_eq!(
            mcp_activity_after_completion("idle", Some("background agent")),
            None
        );
    }

    // -- session_log_line: the #2 log line per event --

    #[test]
    fn session_log_line_formats_edit_tools_with_file_path() {
        let event = HookEvent::PreToolUse {
            session_id: "s".into(),
            tool_name: "Edit".into(),
            tool_input: json!({ "file_path": "src/main.rs" }),
            agent_id: None,
            agent_type: None,
        };

        assert_eq!(
            session_log_line(&event).as_deref(),
            Some("Edit src/main.rs")
        );
    }

    #[test]
    fn session_log_line_formats_read_without_path_as_bare_read() {
        let event = HookEvent::PreToolUse {
            session_id: "s".into(),
            tool_name: "Read".into(),
            tool_input: json!({}),
            agent_id: None,
            agent_type: None,
        };

        assert_eq!(session_log_line(&event).as_deref(), Some("Read"));
    }

    #[test]
    fn session_log_line_formats_unknown_tools_generically() {
        let event = HookEvent::PreToolUse {
            session_id: "s".into(),
            tool_name: "Bash".into(),
            tool_input: json!({}),
            agent_id: None,
            agent_type: None,
        };

        assert_eq!(session_log_line(&event).as_deref(), Some("Tool Bash"));
    }

    #[test]
    fn session_log_line_skips_empty_stop_reason() {
        let event = HookEvent::Stop {
            session_id: "s".into(),
            stop_reason: Some("".into()),
            transcript_path: None,
            background_tasks: vec![],
            session_crons: vec![],
            last_assistant_message: None,
        };

        assert!(session_log_line(&event).is_none());
    }

    #[test]
    fn session_log_line_formats_permission_denied_with_fallbacks() {
        let event = HookEvent::PermissionDenied {
            session_id: "s".into(),
            tool_name: None,
            tool_input: json!({}),
            reason: None,
        };

        assert_eq!(
            session_log_line(&event).as_deref(),
            Some("Permission denied: ? — —")
        );
    }

    #[test]
    fn session_log_line_none_for_unloggable_events() {
        let event = HookEvent::CwdChanged {
            session_id: "s".into(),
            cwd: Some("/x".into()),
        };

        assert!(session_log_line(&event).is_none());
    }

    // -- file_path_from_tool_input: key-spelling fallback --

    #[test]
    fn file_path_from_tool_input_prefers_file_path_key() {
        let input = json!({ "file_path": "a.rs", "filePath": "b.rs", "path": "c.rs" });

        assert_eq!(file_path_from_tool_input(&input), Some("a.rs"));
    }

    #[test]
    fn file_path_from_tool_input_falls_back_through_key_variants() {
        assert_eq!(
            file_path_from_tool_input(&json!({ "filePath": "b.rs" })),
            Some("b.rs")
        );
        assert_eq!(
            file_path_from_tool_input(&json!({ "path": "c.rs" })),
            Some("c.rs")
        );
        assert_eq!(file_path_from_tool_input(&json!({})), None);
    }

    #[test]
    fn background_wait_survives_turn_events_of_the_foreground_session() {
        let wait = Some("background agent: Pick a branch");
        let pre = HookEvent::PreToolUse {
            session_id: "s".into(),
            tool_name: "Read".into(),
            tool_input: json!({}),
            agent_id: None,
            agent_type: None,
        };
        let stop = HookEvent::Stop {
            session_id: "s".into(),
            stop_reason: None,
            transcript_path: None,
            background_tasks: vec![],
            session_crons: vec![],
            last_assistant_message: None,
        };
        assert!(preserves_background_wait("needs_attention", wait, &pre));
        assert!(preserves_background_wait("needs_attention", wait, &stop));
    }

    #[test]
    fn background_wait_yields_to_prompt_submit_session_end_and_notifications() {
        let wait = Some("background agent");
        let submit = HookEvent::UserPromptSubmit {
            session_id: "s".into(),
        };
        let end = HookEvent::SessionEnd {
            session_id: "s".into(),
            reason: None,
        };
        let notif = HookEvent::Notification {
            session_id: "s".into(),
            notification_type: Some("permission_prompt".into()),
            message: None,
        };
        assert!(!preserves_background_wait("needs_attention", wait, &submit));
        assert!(!preserves_background_wait("needs_attention", wait, &end));
        assert!(!preserves_background_wait("needs_attention", wait, &notif));
    }

    #[test]
    fn non_background_waits_are_never_preserved() {
        let pre = HookEvent::PreToolUse {
            session_id: "s".into(),
            tool_name: "Read".into(),
            tool_input: json!({}),
            agent_id: None,
            agent_type: None,
        };
        assert!(!preserves_background_wait(
            "needs_attention",
            Some("permission for Bash"),
            &pre
        ));
        assert!(!preserves_background_wait("running", None, &pre));
    }
}

#[cfg(test)]
#[path = "hook_reject_tests.rs"]
mod hook_reject_tests;

#[cfg(test)]
#[path = "plan_review_slot_tests.rs"]
mod plan_review_slot_tests;

#[cfg(test)]
#[path = "agent_thread_id_tests.rs"]
mod agent_thread_id_tests;

#[cfg(test)]
#[path = "server_foreign_agent_tests.rs"]
mod foreign_agent_tests;

#[cfg(test)]
#[path = "server_foreign_drop_tests.rs"]
mod foreign_drop_tests;

#[cfg(test)]
#[path = "server_permission_mode_tests.rs"]
mod permission_mode_tests;
#[cfg(test)]
#[path = "server_session_start_mode_tests.rs"]
mod session_start_mode_tests;

#[cfg(test)]
#[path = "server_browser_revoke_ver7_tests.rs"]
mod browser_revoke_ver7_tests;
#[cfg(test)]
#[path = "plan_review_tests.rs"]
mod plan_review_tests;

#[cfg(test)]
#[path = "server_release_caches_tests.rs"]
mod release_caches_tests;
