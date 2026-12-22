//! `nergal mcp` — the stdio MCP shim each agent spawns. It is a pure relay:
//! newline-delimited JSON-RPC on stdio ↔ length-framed JSON-RPC on the daemon
//! socket, one connection per request. It injects the cooperative session hint into every
//! request from its own env (inherited `NERGAL_SESSION_ID`, or CC's `CLAUDE_CODE_SESSION_ID`).
//!
//! Degraded mode (daemon unreachable): `initialize` and `tools/list` are
//! answered locally from the SAME daemon-owned source (`initialize_result` /
//! `tool_definitions`), so a degraded reply cannot drift from the real one;
//! `tools/call` returns a structured error. No hang when the daemon is down —
//! the connect attempt fails fast and only that request degrades.

use anyhow::Context;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::task::AbortHandle;

use super::transport;

/// Entry point for the `nergal mcp` subcommand. Builds a runtime and runs the
/// stdio relay loop until stdin EOF. Cross-platform: the daemon connection goes
/// through `PlatformStream` (Unix socket / Windows named pipe).
pub fn run() -> anyhow::Result<()> {
    let rt = tokio::runtime::Runtime::new().context("mcp shim runtime")?;
    rt.block_on(run_async())
}

pub(crate) fn session_hint() -> Option<String> {
    std::env::var("NERGAL_SESSION_ID")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| {
            std::env::var("CLAUDE_CODE_SESSION_ID")
                .ok()
                .filter(|s| !s.is_empty())
        })
        // Fallback: some agents (Codex) spawn MCP servers with a sanitized env,
        // so our own `NERGAL_SESSION_ID` is missing — but an ancestor process
        // (the agent itself, spawned by the PTY with the var set) still has it.
        // Walk the parent chain and recover it. macOS environ readability is
        // restricted by SIP; `None` there is expected and non-fatal.
        .or_else(|| {
            crate::platform_proc::ancestor_env(&["NERGAL_SESSION_ID", "CLAUDE_CODE_SESSION_ID"], 8)
        })
}

async fn run_async() -> anyhow::Result<()> {
    let connect: Connect<crate::platform::PlatformStream> = std::sync::Arc::new(|| {
        Box::pin(async {
            crate::platform::PlatformStream::connect(&super::socket_path())
                .await
                .ok()
        })
    });
    run_with(
        BufReader::new(tokio::io::stdin()),
        tokio::io::stdout(),
        session_hint(),
        connect,
    )
    .await
}

pub(crate) type Connect<S> = std::sync::Arc<
    dyn Fn() -> std::pin::Pin<Box<dyn std::future::Future<Output = Option<S>> + Send>>
        + Send
        + Sync,
>;

pub(crate) const MAX_IN_FLIGHT: usize = 4;

type Pending = std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, AbortHandle>>>;

/// One daemon connection per request: a `ctl` call that waits on a dialog must not hold back
/// the next tool call, and closing a connection is how the daemon learns a call was cancelled.
pub(crate) async fn run_with<R, W, S>(
    mut reader: R,
    writer: W,
    hint: Option<String>,
    connect: Connect<S>,
) -> anyhow::Result<()>
where
    R: tokio::io::AsyncBufRead + Unpin + Send + 'static,
    W: tokio::io::AsyncWrite + Unpin + Send + 'static,
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    let (out_tx, mut out_rx) = tokio::sync::mpsc::unbounded_channel::<Value>();
    let writer_task = tokio::spawn(async move {
        let mut writer = writer;
        while let Some(response) = out_rx.recv().await {
            let Ok(mut bytes) = serde_json::to_vec(&response) else {
                continue;
            };
            bytes.push(b'\n');
            if writer.write_all(&bytes).await.is_err() || writer.flush().await.is_err() {
                break;
            }
        }
    });

    let pending: Pending = Pending::default();
    let in_flight = std::sync::Arc::new(tokio::sync::Semaphore::new(MAX_IN_FLIGHT));
    let mut tasks = tokio::task::JoinSet::new();
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).await? == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(mut msg) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        let method = msg
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let Some(id) = msg.get("id").filter(|id| !id.is_null()).cloned() else {
            if method == "notifications/cancelled"
                && let Some(request_id) = msg.pointer("/params/requestId")
                && let Some(handle) = pending
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .remove(&request_id.to_string())
            {
                handle.abort();
            }
            continue;
        };

        if let Some(hint) = &hint {
            match msg.get_mut("params").and_then(Value::as_object_mut) {
                Some(params) => {
                    params.insert("_nergal_session_hint".into(), json!(hint));
                }
                None => msg["params"] = json!({ "_nergal_session_hint": hint }),
            }
        }

        let key = id.to_string();
        let received = std::time::Instant::now();
        let out = out_tx.clone();
        let connect = connect.clone();
        let in_flight = in_flight.clone();
        spawn_tracked(&mut tasks, &pending, key, async move {
            let mut msg = msg;
            // Waits its turn instead of failing; the daemon caps its connections globally, and
            // one agent must not use them all.
            let _slot = in_flight.acquire_owned().await;
            let waited = received.elapsed();
            if waited >= std::time::Duration::from_millis(1)
                && let Some(params) = msg.get_mut("params").and_then(Value::as_object_mut)
            {
                params.insert(
                    "_nergal_queued_ms".into(),
                    json!(u64::try_from(waited.as_millis()).unwrap_or(u64::MAX)),
                );
            }
            let response = match connect().await {
                Some(mut conn) => match relay(&mut conn, &msg).await {
                    Ok(response) => response,
                    Err(_) => degraded_response(&msg, Origin::detect()),
                },
                None => degraded_response(&msg, Origin::detect()),
            };
            let _ = out.send(response);
        });
    }

    tasks.shutdown().await;
    drop(out_tx);
    let _ = writer_task.await;
    Ok(())
}

/// The abort handle is registered under the lock before the task can finish, so a task that
/// answers at once removes its own entry instead of racing the insert and leaving a stale
/// handle. Finished tasks are reaped so the set does not grow with every request.
fn spawn_tracked(
    tasks: &mut tokio::task::JoinSet<()>,
    pending: &Pending,
    key: String,
    work: impl std::future::Future<Output = ()> + Send + 'static,
) {
    while tasks.try_join_next().is_some() {}
    let mut registered = pending
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let registry = pending.clone();
    let done_key = key.clone();
    let handle = tasks.spawn(async move {
        work.await;
        registry
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&done_key);
    });
    registered.insert(key, handle);
}

async fn relay<S>(conn: &mut S, msg: &Value) -> anyhow::Result<Value>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let bytes = serde_json::to_vec(msg)?;
    transport::write_frame(conn, &bytes).await?;
    let frame = transport::read_frame(conn)
        .await?
        .context("daemon closed connection")?;
    Ok(serde_json::from_slice(&frame)?)
}

/// Whether the agent hosting this shim was launched by Nergal. The MCP is
/// registered user-wide, so plain-terminal agent sessions load it too; telling
/// them the daemon is "down" made agents report Nergal as broken (BUG-43).
/// `CLAUDE_CODE_SESSION_ID` can't decide this: every CC session has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    InsideNergal,
    OutsideNergal,
}

impl Origin {
    fn detect() -> Self {
        let own = std::env::var("NERGAL_SESSION_ID")
            .ok()
            .filter(|s| !s.is_empty());
        if own.is_some() || crate::platform_proc::ancestor_env(&["NERGAL_SESSION_ID"], 8).is_some()
        {
            Origin::InsideNergal
        } else {
            Origin::OutsideNergal
        }
    }
}

/// Build a local response when the daemon is unreachable. `initialize` +
/// `tools/list` mirror the daemon-owned source; everything else is an error.
fn degraded_response(msg: &Value, origin: Origin) -> Value {
    let id = msg.get("id").cloned().unwrap_or(Value::Null);
    let method = msg.get("method").and_then(|m| m.as_str()).unwrap_or("");
    match method {
        "initialize" => json!({ "jsonrpc": "2.0", "id": id, "result": super::initialize_result() }),
        "tools/list" => {
            json!({ "jsonrpc": "2.0", "id": id, "result": { "tools": super::tool_definitions() } })
        }
        "tools/call" => {
            let (message, reason) = match origin {
                Origin::InsideNergal => ("nergal MCP daemon unreachable", "daemon_down"),
                Origin::OutsideNergal => (
                    "nergal MCP is only available in agent sessions launched by Nergal; this session runs outside the app, so nothing is wrong with Nergal",
                    "outside_nergal",
                ),
            };
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": -32001, "message": message, "data": { "reason": reason } },
            })
        }
        other => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": format!("method unavailable in degraded mode: {other}") },
        }),
    }
}

/// Extract `key`'s value from a NUL-separated `/proc/<pid>/environ` buffer.
/// Pure helper kept for the unit tests below; runtime env recovery now goes
/// through `platform_proc::ancestor_env` which uses `sysinfo` cross-platform.
#[cfg(test)]
fn find_in_environ(data: &[u8], key: &str) -> Option<String> {
    let prefix = format!("{key}=");
    data.split(|&b| b == 0)
        .filter_map(|chunk| std::str::from_utf8(chunk).ok())
        .find_map(|kv| kv.strip_prefix(&prefix).map(str::to_string))
        .filter(|v| !v.is_empty())
}

#[cfg(test)]
#[path = "shim_tracking_tests.rs"]
mod tracking_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_in_environ_extracts_value() {
        let buf = b"PATH=/usr/bin\0NERGAL_SESSION_ID=abc-123\0HOME=/home/x\0";
        assert_eq!(
            find_in_environ(buf, "NERGAL_SESSION_ID"),
            Some("abc-123".to_string())
        );
        assert_eq!(find_in_environ(buf, "MISSING"), None);
        // An empty value is treated as absent.
        assert_eq!(
            find_in_environ(b"NERGAL_SESSION_ID=\0", "NERGAL_SESSION_ID"),
            None
        );
    }

    #[test]
    fn degraded_initialize_mirrors_daemon_source() {
        let m = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} });
        let r = degraded_response(&m, Origin::InsideNergal);
        assert_eq!(
            r["result"]["protocolVersion"],
            super::super::MCP_PROTOCOL_VERSION
        );
    }

    #[test]
    fn degraded_tools_list_matches_registry() {
        let m = json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {} });
        let r = degraded_response(&m, Origin::InsideNergal);
        let tools: Vec<Value> = r["result"]["tools"].as_array().unwrap().clone();
        assert_eq!(tools, super::super::tool_definitions());
    }

    #[test]
    fn degraded_tools_call_inside_nergal_reports_daemon_down() {
        let m = json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "whoami" } });
        let r = degraded_response(&m, Origin::InsideNergal);
        assert_eq!(r["error"]["data"]["reason"], "daemon_down");
    }

    #[test]
    fn degraded_tools_call_outside_nergal_says_so() {
        let m = json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "name": "whoami" } });
        let r = degraded_response(&m, Origin::OutsideNergal);
        assert_eq!(r["error"]["data"]["reason"], "outside_nergal");
        assert!(
            r["error"]["message"]
                .as_str()
                .unwrap()
                .contains("launched by Nergal")
        );
    }
}

#[cfg(test)]
#[path = "shim_concurrency_tests.rs"]
mod concurrency_tests;
