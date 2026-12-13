#![allow(dead_code)]
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::hooks::state::HookState;

/// Send a `{"kind":"control","op":"rescan_agents"}` control message to the
/// hook socket. The running nergal picks it up and re-scans the registry,
/// updating the available agents view. No-op (best effort) if nergal isn't
/// running — the connection error is surfaced to the caller.
pub fn send_rescan_agents(socket_path: &Path) -> Result<()> {
    write_event_and_wait_ack(socket_path, r#"{"kind":"control","op":"rescan_agents"}"#)
}

/// Reads stdin JSON, validates it, sends to the hook socket as a single line.
pub fn send_hook_event(socket_path: &Path, agent: Option<&str>) -> Result<Outcome> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .context("reading stdin")?;

    send_hook_event_with(
        socket_path,
        &input,
        agent,
        std::env::var("NERGAL_SESSION_ID").ok(),
        |key| crate::platform_proc::ancestor_env(&[key], 8),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Sent,
    Quiet,
}

pub fn agent_tag_from_args(args: &[String]) -> Option<String> {
    args.windows(2)
        .find(|pair| pair[0] == "--agent")
        .map(|pair| pair[1].clone())
        .filter(|tag| !tag.is_empty())
}

/// Global agent hooks fire in every run of the agent, so a missing socket or
/// session id means "not a Nergal session" and must not surface as a hook error.
pub fn send_hook_event_with(
    socket_path: &Path,
    input: &str,
    agent: Option<&str>,
    env_sid: Option<String>,
    ancestor_lookup: impl FnOnce(&str) -> Option<String>,
) -> Result<Outcome> {
    let mut json: serde_json::Value =
        serde_json::from_str(input.trim()).context("stdin is not valid JSON")?;

    // The ancestor walk refreshes every process, so only pay for it when a
    // listener exists.
    if cfg!(unix) && !socket_path.exists() {
        return Ok(Outcome::Quiet);
    }

    let session_id = env_sid.filter(|sid| !sid.is_empty()).or_else(|| {
        // Codex may sanitize the hook environment; Claude Code always
        // keeps it, so an untagged call skips the costly process walk.
        agent.and_then(|_| ancestor_lookup("NERGAL_SESSION_ID").filter(|sid| !sid.is_empty()))
    });
    let Some(session_id) = session_id else {
        return Ok(Outcome::Quiet);
    };

    if let Some(obj) = json.as_object_mut() {
        obj.insert(
            "nergal_session_id".to_string(),
            serde_json::Value::String(session_id),
        );
        if let Some(agent) = agent {
            obj.insert(
                "nergal_agent".to_string(),
                serde_json::Value::String(agent.to_string()),
            );
        }
    }

    if wants_agent_chain(&json) {
        attach_agent_chain(&mut json, &crate::platform_proc::agent_chain());
    }

    let payload = serde_json::to_string(&json).context("serializing JSON")?;

    match write_event_and_wait_ack(socket_path, &payload) {
        Ok(()) => Ok(Outcome::Sent),
        Err(e) if is_listener_gone(&e) => Ok(Outcome::Quiet),
        Err(e) => Err(e),
    }
}

fn is_listener_gone(error: &anyhow::Error) -> bool {
    error.chain().any(|cause| {
        cause.downcast_ref::<std::io::Error>().is_some_and(|io| {
            matches!(
                io.kind(),
                std::io::ErrorKind::ConnectionRefused | std::io::ErrorKind::NotFound
            )
        })
    })
}

const ACK_WAIT: std::time::Duration = std::time::Duration::from_millis(250);

/// Writes one event line and waits briefly for the server's ack line.
pub fn write_event_and_wait_ack(socket_path: &Path, payload: &str) -> Result<()> {
    let mut stream = crate::platform::sync_connect(socket_path)
        .with_context(|| format!("connecting to {}", socket_path.display()))?;
    stream
        .write_all(payload.as_bytes())
        .context("writing to socket")?;
    stream.write_all(b"\n").context("writing newline")?;
    stream.flush().context("flushing socket")?;
    wait_for_ack(&mut stream);
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AckVerdict {
    Ack,
    Reject,
    Missing,
}

fn parse_ack(reply: &[u8]) -> AckVerdict {
    match reply.split(|b| *b == b'\n').next().map(<[u8]>::trim_ascii) {
        Some(b"ack") => AckVerdict::Ack,
        Some(b"reject") => AckVerdict::Reject,
        _ => AckVerdict::Missing,
    }
}

/// The server walks this process's ancestry before acking, so the sender must
/// stay alive until the ack lands; a missing ack only costs the timeout.
#[cfg(unix)]
fn wait_for_ack(stream: &mut std::os::unix::net::UnixStream) -> AckVerdict {
    const MAX_REPLY: usize = 16;
    if stream.set_read_timeout(Some(ACK_WAIT)).is_err() {
        return AckVerdict::Missing;
    }
    let mut reply = Vec::with_capacity(MAX_REPLY);
    let mut byte = [0u8; 1];
    while reply.len() < MAX_REPLY {
        match stream.read(&mut byte) {
            Ok(1) if byte[0] == b'\n' => break,
            Ok(1) => reply.push(byte[0]),
            _ => break,
        }
    }
    parse_ack(&reply)
}

/// Windows has no read timeout on the named-pipe `File`, and a blocking read
/// could hang a hook; the platform is frozen, so it does not wait.
#[cfg(not(unix))]
fn wait_for_ack<S>(_stream: &mut S) -> AckVerdict {
    AckVerdict::Missing
}

fn wants_agent_chain(payload: &serde_json::Value) -> bool {
    matches!(
        payload.get("hook_event_name").and_then(|v| v.as_str()),
        Some("SessionStart" | "Stop")
    )
}

fn attach_agent_chain(payload: &mut serde_json::Value, chain: &crate::platform_proc::AgentChain) {
    if !wants_agent_chain(payload) {
        return;
    }
    let Some(obj) = payload.as_object_mut() else {
        return;
    };
    obj.insert(
        "agent_chain".to_string(),
        serde_json::Value::Array(
            chain
                .entries
                .iter()
                .map(|(pid, claude)| serde_json::json!({ "pid": pid, "claude": claude }))
                .collect(),
        ),
    );
    obj.insert(
        "agent_chain_complete".to_string(),
        serde_json::Value::Bool(chain.complete),
    );
}

/// Checks for pending plan edits and/or annotation feedback and injects
/// instructions into the prompt via stdout JSON mutation.
///
/// Reads HookState once to avoid race conditions between separate take calls.
/// If nothing is pending, passes through silently (exit 0).
pub fn inject_edits() -> Result<()> {
    let mut state = HookState::read()?;
    let edit_path = state.pending_plan_edit.take();
    let annotations = state.pending_annotations.take();

    if edit_path.is_none() && annotations.is_none() {
        return Ok(());
    }

    state.write()?;

    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .context("reading stdin for inject-edits")?;

    let mut json: serde_json::Value =
        serde_json::from_str(input.trim()).context("stdin is not valid JSON")?;

    let mut parts = Vec::new();
    if let Some(path) = edit_path {
        parts.push(format!(
            "Re-read the updated plan at {} and incorporate the user's inline edits.",
            path.display()
        ));
    }
    if let Some(feedback) = annotations {
        parts.push(feedback);
    }
    let instruction = format!("\n\n{}", parts.join("\n\n"));

    if let Some(message) = json.get_mut("message") {
        if let Some(s) = message.as_str() {
            *message = serde_json::Value::String(format!("{s}{instruction}"));
        }
    } else {
        json["message"] = serde_json::Value::String(instruction.trim_start().to_string());
    }

    let output = serde_json::to_string(&json).context("serializing modified JSON")?;
    std::io::stdout()
        .write_all(output.as_bytes())
        .context("writing to stdout")?;

    Ok(())
}

/// FIFO guard — unlinks the FIFO on drop (RAII cleanup).
///
/// Also treats a pre-existing FIFO as hostile: the constructor removes any
/// pre-existing path before use so a stale/pre-seeded decision from a crashed
/// run or a recycled PID cannot be read as a live answer.
struct FifoGuard(PathBuf);

impl FifoGuard {
    /// Create a FIFO at `path`, removing any pre-existing file first.
    ///
    /// WHY remove pre-existing: a stale FIFO from a crashed run could still
    /// hold a forged `allow` written by an attacker who guessed the path.
    /// Unconditional removal-on-entry closes this pre-seeding attack.
    #[cfg(unix)]
    fn create(path: PathBuf) -> anyhow::Result<Self> {
        if path.exists() {
            std::fs::remove_file(&path).with_context(|| {
                format!("removing hostile pre-existing FIFO {}", path.display())
            })?;
        }
        std::process::Command::new("mkfifo")
            .arg(&path)
            .status()
            .context("creating FIFO")?;
        Ok(Self(path))
    }
}

impl Drop for FifoGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Human-scale wall-clock backstop for the plan-review blocking wait.
/// The deliberation can legitimately take minutes; this avoids hanging forever
/// when neither the GUI death detector nor the human resolves the prompt.
const PLAN_REVIEW_WALL_CLOCK_SECS: u64 = 30 * 60; // 30 minutes

/// Liveness poll cadence for the blocking FIFO read.
///
/// WHY ~1s not infinite: a writerless read-only FIFO returns `POLLHUP`
/// continuously on Linux (and with platform-divergent semantics on macOS), so
/// `poll(-1)` would busy-spin or stall the liveness check. An explicit timeout
/// drives the cadence; each tick checks GUI liveness via the pid+starttime
/// token and falls through to deny on detected death.
#[cfg(unix)]
const POLL_TIMEOUT_MS: i32 = 1000;

/// Synchronous plan review for PermissionRequest[ExitPlanMode] hook.
///
/// Reads the PermissionRequest event from stdin, sends it to the GUI via
/// Unix socket, then blocks on a FIFO until the user approves or denies.
/// Outputs the PermissionRequest decision JSON to stdout.
///
/// FIFO hardening (Decision 5):
/// (a) FIFO lives in the per-user 0700 IPC dir — only same-uid can write.
/// (b) Liveness-aware blocking: poll with ~1s timeout + pid+starttime check
///     per tick so GUI death resolves to safe deny without hanging forever.
/// (c) RAII guard unlinks the FIFO on entry (hostile-preexisting) and exit.
/// The full FIFO→PlatformStream unification is sequenced with Windows (where
/// mkfifo does not exist); see design Decision 5 for the deferred roadmap.
pub fn plan_review(socket_path: &Path) -> Result<()> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .context("reading stdin for plan-review")?;

    let stdin_json: serde_json::Value =
        serde_json::from_str(input.trim()).context("stdin is not valid JSON")?;

    let nergal_id = std::env::var("NERGAL_SESSION_ID").unwrap_or_default();
    if nergal_id.is_empty() {
        // No session: print nothing so CC falls through to its own prompt
        return Ok(());
    }

    // FIFO lives in the per-user 0700 IPC dir so only a same-uid process
    // can open it for writing — closes the forged-allow approval-gate hole.
    let pid = std::process::id();
    let fifo_path =
        crate::platform::plan_review_fifo_path(pid).context("resolving plan-review FIFO path")?;

    // RAII guard: removes any pre-existing hostile FIFO + unlinks on exit.
    #[cfg(unix)]
    let _guard = FifoGuard::create(fifo_path.clone())?;
    // Windows: the CLI hosts the gate via an owner-only named-pipe server
    // (Decision 6). `sync_listen` (CreateNamedPipeW) MUST complete BEFORE the
    // PlanReview notification is sent so the GUI never races a not-yet-created
    // pipe (Decision 6 ordering invariant, mirroring Unix mkfifo-before-send).
    #[cfg(windows)]
    let mut pipe_server = crate::platform::sync_listen(&fifo_path)?;

    // Build PlanReview event for the socket server
    let session_id = stdin_json
        .get("session_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let tool_name = stdin_json
        .get("tool_name")
        .and_then(|v| v.as_str())
        .unwrap_or("ExitPlanMode")
        .to_string();
    let tool_input = stdin_json
        .get("tool_input")
        .cloned()
        .unwrap_or(serde_json::Value::Object(serde_json::Map::new()));

    let socket_msg = serde_json::json!({
        "hook_event_name": "PlanReview",
        "session_id": session_id,
        "tool_name": tool_name,
        "tool_input": tool_input,
        "fifo_path": fifo_path.display().to_string(),
        "nergal_session_id": nergal_id,
    });

    let payload = serde_json::to_string(&socket_msg).context("serializing socket message")?;
    let mut stream = crate::platform::sync_connect(socket_path)
        .with_context(|| format!("connecting to {}", socket_path.display()))?;
    stream
        .write_all(payload.as_bytes())
        .context("writing to socket")?;
    stream.write_all(b"\n").context("writing newline")?;
    stream.flush().context("flushing socket")?;
    // A rejected review has no UI to answer it: stay silent so Claude Code uses its own prompt
    // instead of this process blocking on a FIFO nobody writes.
    if wait_for_ack(&mut stream) == AckVerdict::Reject {
        return Ok(());
    }
    drop(stream);

    // Liveness-aware blocking read from the endpoint.
    // Read the GUI liveness token written at startup by the Nergal GUI.
    // gui_pid_dir() is the same dir the GUI wrote to on both platforms (on
    // Unix it equals the FIFO's parent IPC dir; on Windows the FIFO path is a
    // pipe name with no usable parent, so resolve the token dir explicitly).
    let gui_dir = crate::platform::gui_pid_dir().context("resolving gui.pid dir")?;
    let gui_token = crate::platform::read_gui_pid(&gui_dir);

    #[cfg(unix)]
    {
        let decision_str = blocking_fifo_read_liveness_aware(&fifo_path, gui_token)?;
        print_plan_review_output(&parse_plan_review_decision(&decision_str)?, &tool_input)?;
    }
    #[cfg(windows)]
    {
        let decision_str = blocking_pipe_read_liveness_aware(&mut pipe_server, gui_token)?;
        print_plan_review_output(&parse_plan_review_decision(&decision_str)?, &tool_input)?;
    }

    Ok(())
}

/// Maps a decision JSON string — a real FIFO/pipe decision or one of the
/// liveness-aware readers' safe-deny sentinels — to a single stdout action.
/// `plan_review()` is the only caller and the only stdout writer; extracted as
/// a pure function so the single-decision invariant (never two concatenated
/// `hookSpecificOutput` objects) is unit-testable without a real FIFO/timer.
#[derive(Debug, PartialEq)]
enum PlanReviewDecision {
    Allow,
    Deny(String),
    Released,
}

fn parse_plan_review_decision(decision_str: &str) -> Result<PlanReviewDecision> {
    let decision: serde_json::Value =
        serde_json::from_str(decision_str.trim()).context("parsing decision JSON")?;
    if decision.get("released").and_then(|v| v.as_bool()) == Some(true) {
        return Ok(PlanReviewDecision::Released);
    }
    let approved = decision
        .get("approved")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    if approved {
        return Ok(PlanReviewDecision::Allow);
    }
    let message = decision
        .get("message")
        .and_then(|v| v.as_str())
        .unwrap_or("Plan changes requested")
        .to_string();
    Ok(PlanReviewDecision::Deny(message))
}

/// Blocking FIFO read with GUI liveness awareness.
///
/// Opens the FIFO non-blocking (`O_RDONLY | O_NONBLOCK`) and polls with an
/// explicit ~1s timeout per tick. On each timeout:
///   - Checks GUI liveness via the pid+starttime token.
///   - `ESRCH` or start-time mismatch → safe deny (process dead / pid recycled).
///   - GUI alive + human still deciding → keep waiting.
///   - Wall-clock backstop (30 min) → log + safe deny.
///
/// WHY poll() not poll(-1)/POLLHUP: a writerless read-only FIFO returns
/// POLLHUP continuously → busy-spin or stalled liveness check with edge-wait.
/// An explicit timeout budget drives the cadence cleanly.
///
/// WHY not EOF-as-death-signal: the FIFO is connectionless during deliberation
/// (no writer is attached while the human is deciding) so there is no EOF
/// signal to observe. This mechanism is the FIFO-iteration substitute for the
/// connection-close signal that PlatformStream would provide.
#[cfg(unix)]
fn blocking_fifo_read_liveness_aware(
    fifo_path: &Path,
    gui_token: Option<(u32, u64)>,
) -> anyhow::Result<String> {
    use std::os::unix::io::RawFd;

    let path_cstr = std::ffi::CString::new(fifo_path.to_str().unwrap_or_default())
        .context("FIFO path is not a valid C string")?;

    // O_RDONLY | O_NONBLOCK: opens without blocking on the writer side.
    let fd: RawFd = unsafe { libc::open(path_cstr.as_ptr(), libc::O_RDONLY | libc::O_NONBLOCK) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error())
            .context("opening FIFO for liveness-aware read");
    }

    // RAII: close the fd on exit
    struct FdGuard(RawFd);
    impl Drop for FdGuard {
        fn drop(&mut self) {
            unsafe { libc::close(self.0) };
        }
    }
    let _fd_guard = FdGuard(fd);

    let deadline =
        std::time::Instant::now() + std::time::Duration::from_secs(PLAN_REVIEW_WALL_CLOCK_SECS);
    let mut buf = Vec::new();

    loop {
        // Check wall-clock backstop before polling
        let remaining = deadline
            .checked_duration_since(std::time::Instant::now())
            .unwrap_or_default();
        if remaining.is_zero() {
            tracing::warn!(
                ipc_event = "dead_peer_deny",
                "plan-review wall-clock backstop reached; resolving to safe deny"
            );
            // Return-only: plan_review() is the sole stdout writer (single-decision invariant).
            let sentinel = serde_json::json!({
                "approved": false,
                "message": "Plan review timed out — please resubmit"
            });
            return Ok(sentinel.to_string());
        }

        let mut pfd = libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        };

        let ret = unsafe { libc::poll(&mut pfd, 1, POLL_TIMEOUT_MS) };

        if ret < 0 {
            let err = std::io::Error::last_os_error();
            if err.kind() == std::io::ErrorKind::Interrupted {
                continue; // EINTR — retry
            }
            return Err(err).context("poll on FIFO");
        }

        if ret == 0 || (pfd.revents & libc::POLLIN) == 0 {
            // Timeout tick (or POLLHUP with no data — ignore POLLHUP: a
            // writerless FIFO returns it continuously; it is not a death signal).
            // Check GUI liveness.
            if let Some((pid, start_time)) = gui_token
                && !crate::platform::check_gui_liveness(pid, start_time)
            {
                // GUI dead — safe deny so the agent loop is not hung.
                // Return-only: plan_review() is the sole stdout writer.
                let sentinel = serde_json::json!({
                    "approved": false,
                    "message": "Nergal GUI is no longer running — plan review cancelled"
                });
                return Ok(sentinel.to_string());
            }
            // GUI alive (or unknown) — keep waiting
            continue;
        }

        // POLLIN: data available; read it
        let mut chunk = [0u8; 4096];
        let n = unsafe { libc::read(fd, chunk.as_mut_ptr() as *mut libc::c_void, chunk.len()) };
        if n < 0 {
            let err = std::io::Error::last_os_error();
            if err.kind() == std::io::ErrorKind::WouldBlock {
                continue;
            }
            return Err(err).context("reading from FIFO");
        }
        if n == 0 {
            // EOF — writer closed; decision is in `buf`
            break;
        }
        buf.extend_from_slice(&chunk[..n as usize]);
        // Check for a complete JSON-parseable payload (the GUI writes atomically)
        if serde_json::from_slice::<serde_json::Value>(&buf).is_ok() {
            break;
        }
    }

    String::from_utf8(buf).context("FIFO decision is not UTF-8")
}

/// Windows analog of `blocking_fifo_read_liveness_aware`: the CLI hosts the gate
/// pipe and polls `accept_with_timeout(~1s)`, running the SAME `gui.pid`
/// liveness check + wall-clock backstop between waits (Decision 6). On connect
/// it re-verifies the peer is the same principal (defence-in-depth behind the
/// owner-only SD), then reads the decision JSON the GUI wrote.
#[cfg(windows)]
fn blocking_pipe_read_liveness_aware(
    server: &mut crate::platform::SyncPipeServer,
    gui_token: Option<(u32, u64)>,
) -> anyhow::Result<String> {
    use std::io::Read;
    const TICK_MS: u32 = 1000;
    let deadline =
        std::time::Instant::now() + std::time::Duration::from_secs(PLAN_REVIEW_WALL_CLOCK_SECS);

    loop {
        if std::time::Instant::now() >= deadline {
            tracing::warn!(
                ipc_event = "dead_peer_deny",
                "plan-review wall-clock backstop reached; resolving to safe deny"
            );
            // Return-only: plan_review() is the sole stdout writer (single-decision invariant).
            let sentinel = serde_json::json!({
                "approved": false,
                "message": "Plan review timed out — please resubmit"
            });
            return Ok(sentinel.to_string());
        }

        match server.accept_with_timeout(TICK_MS)? {
            None => {
                // No client yet — check GUI liveness (mirrors the Unix tick).
                if let Some((pid, start_time)) = gui_token
                    && !crate::platform::check_gui_liveness(pid, start_time)
                {
                    // Return-only: plan_review() is the sole stdout writer.
                    let sentinel = serde_json::json!({
                        "approved": false,
                        "message": "Nergal GUI is no longer running — plan review cancelled"
                    });
                    return Ok(sentinel.to_string());
                }
                // GUI alive (or unknown) — keep waiting.
            }
            Some((mut stream, peer)) => {
                // Same-principal wall (defence-in-depth behind the owner-only SD).
                if !peer.matches_current_process() {
                    tracing::warn!(
                        ipc_event = "peer_rejected",
                        principal = %peer.display(),
                        "plan-review connection from a foreign principal — denying"
                    );
                    // Return-only: same double-write bug as the backstop/dead-GUI
                    // branches above — plan_review() is the sole stdout writer.
                    let sentinel = serde_json::json!({
                        "approved": false,
                        "message": "Plan review rejected — connection from another user"
                    });
                    return Ok(sentinel.to_string());
                }
                let mut decision = String::new();
                stream
                    .read_to_string(&mut decision)
                    .context("reading decision from gate pipe")?;
                return Ok(decision);
            }
        }
    }
}

/// Returns immediately so CC's TUI keeps owning the dialog; we only fire a
/// socket message so the GUI can light the session attention indicator.
pub fn notification(socket_path: &Path) -> Result<()> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .context("reading stdin for notification")?;

    let stdin_json: serde_json::Value =
        serde_json::from_str(input.trim()).context("stdin is not valid JSON")?;

    let nergal_id = std::env::var("NERGAL_SESSION_ID").unwrap_or_default();
    if nergal_id.is_empty() {
        return Ok(());
    }

    let session_id = stdin_json
        .get("session_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let notification_type = stdin_json
        .get("notification_type")
        .and_then(|v| v.as_str())
        .map(String::from);
    let message = stdin_json
        .get("message")
        .and_then(|v| v.as_str())
        .map(String::from);

    let socket_msg = serde_json::json!({
        "hook_event_name": "Notification",
        "session_id": session_id,
        "notification_type": notification_type,
        "message": message,
        "nergal_session_id": nergal_id,
    });

    let payload = serde_json::to_string(&socket_msg).context("serializing socket message")?;
    match crate::platform::sync_connect(socket_path) {
        Ok(mut stream) => {
            let _ = stream.write_all(payload.as_bytes());
            let _ = stream.write_all(b"\n");
            let _ = stream.flush();
            wait_for_ack(&mut stream);
        }
        Err(e) => {
            tracing::debug!(
                ipc_event = "notifier_connect_failed",
                path = %socket_path.display(),
                error = %e,
                "notification: connect failed (best-effort, GUI may not be running)"
            );
        }
    }

    Ok(())
}

/// AskUserQuestion notifier (non-blocking).
///
/// CC's TUI handles the prompt natively; nergal only fires a socket message
/// so the GUI can highlight the session tab needing attention. Returns
/// immediately with empty stdout so CC proceeds.
pub fn ask_user(socket_path: &Path) -> Result<()> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .context("reading stdin for ask-user")?;

    let stdin_json: serde_json::Value =
        serde_json::from_str(input.trim()).context("stdin is not valid JSON")?;

    let nergal_id = std::env::var("NERGAL_SESSION_ID").unwrap_or_default();
    if nergal_id.is_empty() {
        return Ok(());
    }

    let session_id = stdin_json
        .get("session_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let socket_msg = serde_json::json!({
        "hook_event_name": "AskUser",
        "session_id": session_id,
        "tool_input": serde_json::Value::Object(serde_json::Map::new()),
        "nergal_session_id": nergal_id,
    });

    let payload = serde_json::to_string(&socket_msg).context("serializing socket message")?;
    match crate::platform::sync_connect(socket_path) {
        Ok(mut stream) => {
            let _ = stream.write_all(payload.as_bytes());
            let _ = stream.write_all(b"\n");
            let _ = stream.flush();
            wait_for_ack(&mut stream);
        }
        Err(e) => {
            tracing::debug!(
                ipc_event = "notifier_connect_failed",
                path = %socket_path.display(),
                error = %e,
                "ask-user: connect failed (best-effort, GUI may not be running)"
            );
        }
    }

    Ok(())
}

/// statusLine feeder (non-blocking, best-effort).
///
/// CC runs the configured `statusLine.command` on every render and pipes its
/// session snapshot (model, context-window usage, rate limits, effort) to
/// stdin. This is the native, cross-platform replacement for the Linux bash+jq
/// statusline feeder: it parses that snapshot, forwards it to the GUI as an
/// `AgentStatus` socket event (so Nergal's status bar updates), and echoes a
/// compact one-liner to stdout for CC's own TUI status row.
///
/// Never returns an error: a statusline command that fails its render loop
/// leaves CC's status row blank, so all failures are swallowed (and traced).
pub fn statusline(socket_path: &Path, silent: bool) {
    let mut input = String::new();
    if std::io::stdin().read_to_string(&mut input).is_err() {
        return;
    }
    let Ok(cc) = serde_json::from_str::<serde_json::Value>(input.trim()) else {
        tracing::debug!("statusline: stdin was not valid JSON");
        return;
    };

    // Forward to the GUI only for sessions Nergal owns; outside Nergal the env
    // var is absent and we just render the TUI line (mirrors `notification`).
    let nergal_id = std::env::var("NERGAL_SESSION_ID").unwrap_or_default();
    if !nergal_id.is_empty()
        && let Ok(payload) = serde_json::to_string(&statusline_to_agent_status(&cc, &nergal_id))
    {
        match crate::platform::sync_connect(socket_path) {
            Ok(mut stream) => {
                let _ = stream.write_all(payload.as_bytes());
                let _ = stream.write_all(b"\n");
                let _ = stream.flush();
                wait_for_ack(&mut stream);
            }
            Err(e) => {
                tracing::debug!(
                    ipc_event = "statusline_connect_failed",
                    error = %e,
                    "statusline: connect failed (best-effort, GUI may not be running)"
                );
            }
        }
    }

    let _ = std::io::stdout().write_all(statusline_stdout(&cc, silent).as_bytes());
}

/// CC renders our stdout as its status row. Keep it to one compact line (the
/// full breakdown lives in Nergal's own status bar), or nothing when the user
/// wants CC's row left empty.
fn statusline_stdout(cc: &serde_json::Value, silent: bool) -> String {
    if silent {
        return String::new();
    }
    statusline_tui_text(cc)
}

/// Map CC's statusLine session snapshot (documented schema) to the
/// agent-agnostic `AgentStatus` socket payload. Pure so the field paths stay
/// unit-tested against the schema. Every field is optional: CC omits
/// `rate_limits` for non-Pro/Max plans, `effort` for models without reasoning
/// effort, and the `context_window` percentages early in a session.
fn prompt_cache_status(cc: &serde_json::Value) -> serde_json::Value {
    let Some(pc) = cc.get("prompt_cache").and_then(|v| v.as_object()) else {
        return serde_json::Value::Null;
    };
    let causes: Vec<&str> = pc
        .get("last_miss_cause")
        .and_then(|c| c.get("causes"))
        .and_then(|c| c.as_array())
        .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
        .unwrap_or_default();
    serde_json::json!({
        "warm": pc.get("warm").and_then(serde_json::Value::as_bool),
        "caching_observed": pc.get("caching_observed").and_then(serde_json::Value::as_bool),
        "ttl": pc.get("ttl").and_then(|v| v.as_str()),
        "expires_at": pc.get("expires_at").and_then(serde_json::Value::as_u64),
        "requests": pc.get("requests").and_then(serde_json::Value::as_u64),
        "misses": pc.get("misses").and_then(serde_json::Value::as_u64),
        "hit_ratio": pc.get("hit_ratio").and_then(serde_json::Value::as_f64),
        "miss_recache_tokens": pc.get("miss_recache_tokens").and_then(serde_json::Value::as_u64),
        "last_miss_at": pc.get("last_miss_at").and_then(serde_json::Value::as_u64),
        "last_miss_causes": causes,
    })
}

fn github_pr_status(cc: &serde_json::Value) -> serde_json::Value {
    let Some(pr) = cc.get("pr").and_then(|v| v.as_object()) else {
        return serde_json::Value::Null;
    };
    serde_json::json!({
        "number": pr.get("number").and_then(serde_json::Value::as_u64),
        "url": pr.get("url").and_then(|v| v.as_str()),
        "review_state": pr.get("review_state").and_then(|v| v.as_str()),
        "kind": pr.get("kind").and_then(|v| v.as_str()),
    })
}

fn statusline_to_agent_status(cc: &serde_json::Value, nergal_id: &str) -> serde_json::Value {
    let model = cc.get("model");
    let ctx = cc.get("context_window");
    let rate = cc.get("rate_limits");
    let five = rate.and_then(|r| r.get("five_hour"));
    let seven = rate.and_then(|r| r.get("seven_day"));

    serde_json::json!({
        "hook_event_name": "AgentStatus",
        "session_id": cc.get("session_id").and_then(|v| v.as_str()).unwrap_or(""),
        "agent_id": "claude-code",
        "model_id": model.and_then(|m| m.get("id")).and_then(|v| v.as_str()),
        "model_name": model.and_then(|m| m.get("display_name")).and_then(|v| v.as_str()),
        "context_used_pct": ctx
            .and_then(|c| c.get("used_percentage"))
            .and_then(serde_json::Value::as_f64),
        "context_window_size": ctx
            .and_then(|c| c.get("context_window_size"))
            .and_then(serde_json::Value::as_u64),
        "rate_5h_pct": five
            .and_then(|f| f.get("used_percentage"))
            .and_then(serde_json::Value::as_f64),
        "rate_5h_resets_at": five
            .and_then(|f| f.get("resets_at"))
            .and_then(serde_json::Value::as_u64),
        "rate_7d_pct": seven
            .and_then(|s| s.get("used_percentage"))
            .and_then(serde_json::Value::as_f64),
        "rate_7d_resets_at": seven
            .and_then(|s| s.get("resets_at"))
            .and_then(serde_json::Value::as_u64),
        "effort_level": cc.get("effort").and_then(|e| e.get("level")).and_then(|v| v.as_str()),
        "prompt_cache": prompt_cache_status(cc),
        "github_pr": github_pr_status(cc),
        "nergal_session_id": nergal_id,
    })
}

/// Compact single-line text for CC's own TUI status row: model + context%.
fn statusline_tui_text(cc: &serde_json::Value) -> String {
    let mut out = String::new();
    if let Some(name) = cc
        .get("model")
        .and_then(|m| m.get("display_name"))
        .and_then(|v| v.as_str())
    {
        out.push_str(name);
    }
    if let Some(pct) = cc
        .get("context_window")
        .and_then(|c| c.get("used_percentage"))
        .and_then(serde_json::Value::as_f64)
    {
        if !out.is_empty() {
            out.push_str(" · ");
        }
        out.push_str(&format!("{}% ctx", pct.round() as i64));
    }
    out
}

/// An approval echoes the tool input as `updatedInput` so CC runs ExitPlanMode
/// with the input it asked about.
fn plan_review_output(
    decision: &PlanReviewDecision,
    tool_input: &serde_json::Value,
) -> Option<serde_json::Value> {
    let decision = match decision {
        PlanReviewDecision::Allow => serde_json::json!({
            "behavior": "allow",
            "updatedInput": tool_input
        }),
        PlanReviewDecision::Deny(message) => serde_json::json!({
            "behavior": "deny",
            "message": message
        }),
        PlanReviewDecision::Released => return None,
    };
    Some(serde_json::json!({
        "hookSpecificOutput": {
            "hookEventName": "PermissionRequest",
            "decision": decision
        }
    }))
}

fn print_plan_review_output(
    decision: &PlanReviewDecision,
    tool_input: &serde_json::Value,
) -> Result<()> {
    let Some(output) = plan_review_output(decision, tool_input) else {
        return Ok(());
    };
    std::io::stdout()
        .write_all(serde_json::to_string(&output)?.as_bytes())
        .context("writing plan review decision to stdout")?;
    Ok(())
}

#[cfg(test)]
#[path = "cli_chain_tests.rs"]
mod chain_tests;

#[cfg(test)]
#[path = "cli_plan_review_output_tests.rs"]
mod plan_review_output_tests;

#[cfg(test)]
mod tests {
    use super::*;

    // Mirrors the documented Claude Code statusLine stdin schema. Pro/Max
    // accounts include `rate_limits`; reasoning-effort models include `effort`.
    fn full_cc_snapshot() -> serde_json::Value {
        serde_json::json!({
            "session_id": "sess-abc",
            "cwd": "/proj",
            "model": { "id": "claude-opus-4-8", "display_name": "Opus" },
            "context_window": {
                "context_window_size": 200000,
                "used_percentage": 8,
                "remaining_percentage": 92
            },
            "rate_limits": {
                "five_hour": { "used_percentage": 23.5, "resets_at": 1738425600u64 },
                "seven_day": { "used_percentage": 41.2, "resets_at": 1738857600u64 }
            },
            "effort": { "level": "high" }
        })
    }

    #[test]
    fn maps_full_snapshot_to_agent_status() {
        let out = statusline_to_agent_status(&full_cc_snapshot(), "nergal-1");
        assert_eq!(out["hook_event_name"], "AgentStatus");
        assert_eq!(out["session_id"], "sess-abc");
        assert_eq!(out["agent_id"], "claude-code");
        assert_eq!(out["model_id"], "claude-opus-4-8");
        assert_eq!(out["model_name"], "Opus");
        assert_eq!(out["context_used_pct"], 8.0);
        assert_eq!(out["context_window_size"], 200000);
        assert_eq!(out["rate_5h_pct"], 23.5);
        assert_eq!(out["rate_5h_resets_at"], 1738425600u64);
        assert_eq!(out["rate_7d_pct"], 41.2);
        assert_eq!(out["rate_7d_resets_at"], 1738857600u64);
        assert_eq!(out["effort_level"], "high");
        assert_eq!(out["nergal_session_id"], "nergal-1");
    }

    #[test]
    fn omitted_rate_limits_and_effort_become_null() {
        // Free-tier, no reasoning effort: CC omits `rate_limits` and `effort`.
        let snapshot = serde_json::json!({
            "session_id": "s",
            "model": { "id": "m", "display_name": "M" },
            "context_window": { "used_percentage": 12, "context_window_size": 200000 }
        });
        let out = statusline_to_agent_status(&snapshot, "n");
        assert!(out["rate_5h_pct"].is_null());
        assert!(out["rate_5h_resets_at"].is_null());
        assert!(out["rate_7d_pct"].is_null());
        assert!(out["effort_level"].is_null());
        // Present fields still map.
        assert_eq!(out["model_name"], "M");
        assert_eq!(out["context_used_pct"], 12.0);
    }

    #[test]
    fn empty_snapshot_yields_only_invariant_fields() {
        let out = statusline_to_agent_status(&serde_json::json!({}), "n");
        assert_eq!(out["hook_event_name"], "AgentStatus");
        assert_eq!(out["session_id"], "");
        assert!(out["model_id"].is_null());
        assert!(out["context_used_pct"].is_null());
        assert_eq!(out["nergal_session_id"], "n");
    }

    fn full_prompt_cache() -> serde_json::Value {
        serde_json::json!({
            "warm": true,
            "caching_observed": true,
            "ttl": "1h",
            "expires_at": 1738429200u64,
            "requests": 14,
            "misses": 2,
            "hit_ratio": 0.91,
            "miss_recache_tokens": 310200,
            "last_miss_at": 1738425230u64,
            "last_miss_cause": { "causes": ["tools_changed"], "tools_added": 2 }
        })
    }

    #[test]
    fn prompt_cache_status_maps_full_object_field_by_field() {
        let cc = serde_json::json!({ "prompt_cache": full_prompt_cache() });
        assert_eq!(
            prompt_cache_status(&cc),
            serde_json::json!({
                "warm": true,
                "caching_observed": true,
                "ttl": "1h",
                "expires_at": 1738429200u64,
                "requests": 14,
                "misses": 2,
                "hit_ratio": 0.91,
                "miss_recache_tokens": 310200,
                "last_miss_at": 1738425230u64,
                "last_miss_causes": ["tools_changed"]
            })
        );
    }

    #[test]
    fn prompt_cache_status_is_null_when_absent_or_not_an_object() {
        assert!(prompt_cache_status(&serde_json::json!({})).is_null());
        assert!(prompt_cache_status(&serde_json::json!({ "prompt_cache": null })).is_null());
        assert!(prompt_cache_status(&serde_json::json!({ "prompt_cache": "warm" })).is_null());
    }

    #[test]
    fn prompt_cache_status_keeps_every_key_with_nulls_for_missing_fields() {
        let cc = serde_json::json!({
            "prompt_cache": { "warm": false, "hit_ratio": null, "last_miss_cause": null }
        });
        assert_eq!(
            prompt_cache_status(&cc),
            serde_json::json!({
                "warm": false,
                "caching_observed": null,
                "ttl": null,
                "expires_at": null,
                "requests": null,
                "misses": null,
                "hit_ratio": null,
                "miss_recache_tokens": null,
                "last_miss_at": null,
                "last_miss_causes": []
            })
        );
    }

    #[test]
    fn prompt_cache_status_nulls_mistyped_fields_and_joins_several_causes() {
        let cc = serde_json::json!({
            "prompt_cache": {
                "warm": "yes",
                "requests": "14",
                "last_miss_cause": { "causes": ["tools_changed", "system_prompt_changed"] }
            }
        });
        let out = prompt_cache_status(&cc);
        assert!(out["warm"].is_null());
        assert!(out["requests"].is_null());
        assert_eq!(
            out["last_miss_causes"],
            serde_json::json!(["tools_changed", "system_prompt_changed"])
        );
    }

    #[test]
    fn prompt_cache_status_ignores_non_array_causes() {
        let cc = serde_json::json!({
            "prompt_cache": { "last_miss_cause": { "causes": "tools_changed" } }
        });
        assert_eq!(
            prompt_cache_status(&cc)["last_miss_causes"],
            serde_json::json!([])
        );
    }

    #[test]
    fn agent_status_payload_carries_prompt_cache_object() {
        let mut snapshot = full_cc_snapshot();
        snapshot["prompt_cache"] = full_prompt_cache();
        let out = statusline_to_agent_status(&snapshot, "n");
        assert_eq!(out["prompt_cache"]["hit_ratio"], 0.91);
        assert_eq!(out["prompt_cache"]["warm"], true);
        assert_eq!(
            out["prompt_cache"]["last_miss_causes"],
            serde_json::json!(["tools_changed"])
        );
    }

    #[test]
    fn agent_status_payload_prompt_cache_is_null_for_older_cc() {
        let out = statusline_to_agent_status(&full_cc_snapshot(), "n");
        assert!(out.get("prompt_cache").is_some_and(|v| v.is_null()));
        assert_eq!(out["effort_level"], "high");
    }

    #[test]
    fn tui_text_combines_model_and_context() {
        assert_eq!(statusline_tui_text(&full_cc_snapshot()), "Opus · 8% ctx");
    }

    #[test]
    fn tui_text_model_only_when_context_absent() {
        let snapshot = serde_json::json!({ "model": { "display_name": "Sonnet" } });
        assert_eq!(statusline_tui_text(&snapshot), "Sonnet");
    }

    #[test]
    fn tui_text_empty_for_empty_snapshot() {
        assert_eq!(statusline_tui_text(&serde_json::json!({})), "");
    }

    #[test]
    fn silent_statusline_writes_nothing_for_the_tui() {
        assert_eq!(statusline_stdout(&full_cc_snapshot(), true), "");
    }

    #[test]
    fn default_statusline_echoes_the_tui_line() {
        assert_eq!(
            statusline_stdout(&full_cc_snapshot(), false),
            "Opus · 8% ctx"
        );
    }

    #[test]
    fn wall_clock_sentinel_maps_to_single_deny_with_timeout_message() {
        let sentinel = r#"{"approved":false,"message":"Plan review timed out — please resubmit"}"#;
        assert_eq!(
            parse_plan_review_decision(sentinel).unwrap(),
            PlanReviewDecision::Deny("Plan review timed out — please resubmit".to_string())
        );
    }

    #[test]
    fn dead_gui_sentinel_maps_to_single_deny_with_gui_gone_message() {
        let sentinel = r#"{"approved":false,"message":"Nergal GUI is no longer running — plan review cancelled"}"#;
        assert_eq!(
            parse_plan_review_decision(sentinel).unwrap(),
            PlanReviewDecision::Deny(
                "Nergal GUI is no longer running — plan review cancelled".to_string()
            )
        );
    }

    #[test]
    fn foreign_principal_sentinel_maps_to_single_deny_with_rejection_message() {
        let sentinel =
            r#"{"approved":false,"message":"Plan review rejected — connection from another user"}"#;
        assert_eq!(
            parse_plan_review_decision(sentinel).unwrap(),
            PlanReviewDecision::Deny(
                "Plan review rejected — connection from another user".to_string()
            )
        );
    }

    #[test]
    fn approved_decision_maps_to_allow() {
        assert_eq!(
            parse_plan_review_decision(r#"{"approved":true}"#).unwrap(),
            PlanReviewDecision::Allow
        );
    }

    #[test]
    fn missing_message_falls_back_to_default_deny_text() {
        assert_eq!(
            parse_plan_review_decision(r#"{"approved":false}"#).unwrap(),
            PlanReviewDecision::Deny("Plan changes requested".to_string())
        );
    }
}

#[cfg(test)]
#[path = "statusline_pr_tests.rs"]
mod statusline_pr_tests;

#[cfg(all(test, unix))]
#[path = "cli_ack_tests.rs"]
mod cli_ack_tests;

#[cfg(all(test, unix))]
#[path = "cli_reject_tests.rs"]
mod cli_reject_tests;

#[cfg(all(test, unix))]
#[path = "cli_send_tests.rs"]
mod cli_send_tests;

#[cfg(test)]
#[path = "cli_permission_mode_tests.rs"]
mod cli_permission_mode_tests;
