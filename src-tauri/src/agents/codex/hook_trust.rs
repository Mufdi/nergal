//! Read-only check of whether Codex trusts and runs Nergal's hooks.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tauri::{AppHandle, Emitter};

use crate::agents::AgentId;
use crate::agents::state::AgentRuntimeState;

const PROBE_TIMEOUT: Duration = Duration::from_secs(5);
const NERGAL_HOOK_PREFIX: &str = "nergal hook";
const BUSY_SIGNAL_EVENTS: [&str; 3] = ["userPromptSubmit", "preToolUse", "stop"];

const INITIALIZE_ID: u64 = 1;
const FEATURES_ID: u64 = 2;
const HOOKS_ID: u64 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookStatus {
    Ok,
    NeedsAttention,
    Unknown,
}

impl HookStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::NeedsAttention => "needs_attention",
            Self::Unknown => "unknown",
        }
    }
}

fn nergal_hooks(hooks_list_result: &Value) -> Vec<&Value> {
    let Some(entries) = hooks_list_result.get("data").and_then(Value::as_array) else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|entry| entry.get("hooks").and_then(Value::as_array))
        .flatten()
        .filter(|hook| {
            hook.get("command")
                .and_then(Value::as_str)
                .is_some_and(|c| c.starts_with(NERGAL_HOOK_PREFIX))
        })
        .collect()
}

fn is_trusted(hook: &Value) -> bool {
    matches!(
        hook.get("trustStatus").and_then(Value::as_str),
        Some("trusted" | "managed")
    )
}

pub fn classify(hooks_list_result: &Value) -> HookStatus {
    let hooks = nergal_hooks(hooks_list_result);
    if hooks.is_empty() {
        return HookStatus::Unknown;
    }
    let runs = |hook: &&Value| {
        is_trusted(hook) && hook.get("enabled").and_then(Value::as_bool) == Some(true)
    };
    let any_untrusted = hooks.iter().any(|h| !is_trusted(h));
    let busy_set_runs = BUSY_SIGNAL_EVENTS.iter().all(|event| {
        hooks
            .iter()
            .any(|h| h.get("eventName").and_then(Value::as_str) == Some(event) && runs(h))
    });
    if any_untrusted || !busy_set_runs {
        HookStatus::NeedsAttention
    } else {
        HookStatus::Ok
    }
}

pub fn hooks_feature_enabled(feature_list_result: &Value) -> Option<bool> {
    feature_list_result
        .get("data")?
        .as_array()?
        .iter()
        .find(|f| f.get("name").and_then(Value::as_str) == Some("hooks"))?
        .get("enabled")?
        .as_bool()
}

pub fn classify_with_feature(
    hooks_list_result: &Value,
    feature_enabled: Option<bool>,
) -> HookStatus {
    match (classify(hooks_list_result), feature_enabled) {
        (HookStatus::Unknown, _) => HookStatus::Unknown,
        (_, Some(false)) => HookStatus::NeedsAttention,
        (status, _) => status,
    }
}

fn request(id: u64, method: &str, params: Value) -> String {
    json!({ "id": id, "method": method, "params": params }).to_string()
}

fn send_handshake_and_queries(stdin: &mut impl Write, home: &Path) -> std::io::Result<()> {
    let lines = [
        request(
            INITIALIZE_ID,
            "initialize",
            json!({ "clientInfo": { "name": "nergal", "version": env!("CARGO_PKG_VERSION") } }),
        ),
        json!({ "method": "initialized" }).to_string(),
        request(FEATURES_ID, "experimentalFeature/list", json!({})),
        request(HOOKS_ID, "hooks/list", json!({ "cwds": [home] })),
    ];
    for line in lines {
        writeln!(stdin, "{line}")?;
    }
    stdin.flush()
}

/// Asks `codex app-server` over stdio for the hook listing; it never writes Codex's config. The
/// child is always killed, so a silent or hung binary costs at most `timeout`.
pub fn probe(codex_bin: &Path, home: &Path, timeout: Duration) -> HookStatus {
    let mut command = Command::new(codex_bin);
    command
        .arg("app-server")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(dir) = dirs::home_dir() {
        command.current_dir(dir);
    }
    // The npm wrapper launches the native app-server as a child: only a group kill reaches it.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let Ok(mut child) = command.spawn() else {
        return HookStatus::Unknown;
    };
    let status = probe_child(&mut child, home, timeout);
    kill_probe_tree(&mut child);
    let _ = child.wait();
    status
}

#[cfg(unix)]
fn kill_probe_tree(child: &mut std::process::Child) {
    match i32::try_from(child.id()) {
        // SAFETY: a negative pid signals the group `process_group(0)` created for this child.
        Ok(pgid) if pgid > 1 => unsafe {
            libc::kill(-pgid, libc::SIGKILL);
        },
        _ => {
            let _ = child.kill();
        }
    }
}

#[cfg(not(unix))]
fn kill_probe_tree(child: &mut std::process::Child) {
    let _ = child.kill();
}

fn probe_child(child: &mut std::process::Child, home: &Path, timeout: Duration) -> HookStatus {
    let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
        return HookStatus::Unknown;
    };
    let (tx, rx) = mpsc::channel::<Value>();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Ok(message) = serde_json::from_str::<Value>(&line)
                && tx.send(message).is_err()
            {
                break;
            }
        }
    });
    if send_handshake_and_queries(&mut stdin, home).is_err() {
        return HookStatus::Unknown;
    }

    let deadline = Instant::now() + timeout;
    let mut hooks_result: Option<Value> = None;
    let mut feature_answered = false;
    let mut feature_enabled = None;
    while hooks_result.is_none() || !feature_answered {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let message = match rx.recv_timeout(remaining) {
            Ok(message) => message,
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => break,
        };
        match message.get("id").and_then(Value::as_u64) {
            Some(HOOKS_ID) => {
                hooks_result = message.get("result").cloned();
                if hooks_result.is_none() {
                    return HookStatus::Unknown;
                }
            }
            Some(FEATURES_ID) => {
                feature_answered = true;
                feature_enabled = message.get("result").and_then(hooks_feature_enabled);
            }
            _ => {}
        }
    }
    match hooks_result {
        Some(result) => classify_with_feature(&result, feature_enabled),
        None => HookStatus::Unknown,
    }
}

#[derive(Default)]
struct RunState {
    running: bool,
    rerun: bool,
}

/// Folds requests that arrive while a run is in flight into one rerun.
pub struct ProbeRunner {
    job: Arc<dyn Fn() + Send + Sync>,
    state: Mutex<RunState>,
}

impl ProbeRunner {
    pub fn new(job: Arc<dyn Fn() + Send + Sync>) -> Self {
        Self {
            job,
            state: Mutex::new(RunState::default()),
        }
    }

    fn with_state<T>(&self, f: impl FnOnce(&mut RunState) -> T) -> T {
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        f(&mut guard)
    }

    pub fn request(&self) {
        let start = self.with_state(|s| {
            if s.running {
                s.rerun = true;
                false
            } else {
                s.running = true;
                true
            }
        });
        if !start {
            return;
        }
        loop {
            (self.job)();
            let again = self.with_state(|s| {
                if s.rerun {
                    s.rerun = false;
                    true
                } else {
                    s.running = false;
                    false
                }
            });
            if !again {
                break;
            }
        }
    }
}

fn refresh_once(app: &AppHandle, agents: &AgentRuntimeState) {
    if let Some(adapter) = agents.registry.get(&AgentId::codex()) {
        tauri::async_runtime::block_on(adapter.refresh_version());
    }
    let status = match (which::which("codex"), dirs::home_dir()) {
        (Ok(bin), Some(home)) => probe(&bin, &home, PROBE_TIMEOUT),
        _ => HookStatus::Unknown,
    };
    agents.set_codex_hook_status(status);
    let _ = app.emit(
        "agents:hook-trust",
        json!({ "agent": "codex", "status": status.as_str() }),
    );
}

pub fn request_refresh(app: &AppHandle, agents: &AgentRuntimeState) {
    static RUNNER: OnceLock<Arc<ProbeRunner>> = OnceLock::new();
    let runner = RUNNER
        .get_or_init(|| {
            let app = app.clone();
            let agents = agents.clone();
            Arc::new(ProbeRunner::new(Arc::new(move || {
                refresh_once(&app, &agents)
            })))
        })
        .clone();
    tauri::async_runtime::spawn_blocking(move || runner.request());
}

#[cfg(test)]
#[path = "hook_trust_tests.rs"]
mod hook_trust_tests;

#[cfg(all(test, unix))]
#[path = "hook_trust_group_kill_tests.rs"]
mod hook_trust_group_kill_tests;
