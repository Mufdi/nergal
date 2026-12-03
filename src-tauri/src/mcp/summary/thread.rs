//! Background summary of a closed cross-session thread.

use std::sync::{Arc, OnceLock};

use anyhow::Result;
use async_trait::async_trait;
use dashmap::DashSet;
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager};

use crate::agents::state::AgentRuntimeState;
use crate::config::{Config, SummaryBackend};
use crate::db::SharedDb;

pub const THREAD_INSTRUCTION: &str = "You are summarizing a conversation between coding-agent \
sessions. In one sentence of at most 140 characters, state what the sessions agreed on or are \
doing. Plain text only: no preamble, no markdown, no quotes.";

const THREAD_LABEL: &str = "THREAD MESSAGES";

/// The instruction asks for 140; the cap guards a model that ignores it.
const SUMMARY_MAX_CHARS: usize = 280;

/// Same tail budget as session transcripts: the newest exchange carries the outcome.
const THREAD_BUDGET_BYTES: usize = 48_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreadSummaryOutcome {
    Stored,
    Skipped,
    Failed,
}

#[async_trait]
pub trait ThreadSummaryEnv: Send + Sync {
    fn feature_enabled(&self) -> bool;
    /// `None` when the session's project cannot be resolved.
    fn summary_backend(&self, session_id: &str) -> Option<SummaryBackend>;
    fn session_name(&self, session_id: &str) -> Option<String>;
    fn agent_cli_binary(&self) -> Option<String> {
        None
    }
    async fn summarize(&self, instruction: &str, text: &str) -> Result<String>;
    fn emit(&self, event: &str, payload: Value);
}

/// A body with a line break could forge another session's `<name>: <body>` line.
fn flatten_lines(body: &str) -> String {
    body.split(['\r', '\n', '\u{2028}', '\u{2029}', '\u{0085}'])
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn in_flight() -> &'static DashSet<String> {
    static M: OnceLock<DashSet<String>> = OnceLock::new();
    M.get_or_init(DashSet::new)
}

/// Keeps whole trailing lines within the budget; a single oversized line is cut at a char boundary.
fn tail_lines(lines: &[String], budget: usize) -> String {
    let mut kept: Vec<&str> = Vec::new();
    let mut used = 0usize;
    for line in lines.iter().rev() {
        let cost = line.len() + usize::from(!kept.is_empty());
        if used + cost > budget {
            if kept.is_empty() {
                let mut start = line.len() - budget.min(line.len());
                while !line.is_char_boundary(start) {
                    start += 1;
                }
                kept.push(&line[start..]);
            }
            break;
        }
        used += cost;
        kept.push(line);
    }
    kept.reverse();
    kept.join("\n")
}

/// Only Claude Code can be started with no tools, and the thread text is untrusted.
fn tool_free_backend(env: &dyn ThreadSummaryEnv, participants: &[String]) -> bool {
    let uses_agent_cli = participants
        .iter()
        .any(|p| env.summary_backend(p) == Some(SummaryBackend::AgentCli));
    if !uses_agent_cli {
        return true;
    }
    env.agent_cli_binary().is_none_or(|binary| {
        std::path::Path::new(&binary)
            .file_name()
            .and_then(|n| n.to_str())
            == Some("claude")
    })
}

pub async fn run_thread_summary(
    db: &SharedDb,
    env: &dyn ThreadSummaryEnv,
    thread_id: &str,
    upto: u64,
) -> ThreadSummaryOutcome {
    if !env.feature_enabled() {
        return ThreadSummaryOutcome::Skipped;
    }
    let loaded = {
        let Ok(guard) = db.lock() else {
            return ThreadSummaryOutcome::Skipped;
        };
        guard
            .get_cross_session_thread(thread_id)
            .and_then(|thread| {
                let Some(thread) = thread else {
                    return Ok(None);
                };
                let messages =
                    guard.cross_session_messages_between(thread_id, thread.summarized_at, upto)?;
                Ok(Some((thread, messages)))
            })
    };
    let (thread, messages) = match loaded {
        Ok(Some(found)) => found,
        Ok(None) => return ThreadSummaryOutcome::Skipped,
        Err(e) => {
            tracing::warn!(thread_id, "loading thread for summary failed: {e:#}");
            return ThreadSummaryOutcome::Failed;
        }
    };
    let opted_in = thread.participants.iter().all(|p| {
        matches!(
            env.summary_backend(p),
            Some(SummaryBackend::AgentCli | SummaryBackend::ApiKey)
        )
    });
    if !opted_in || messages.is_empty() {
        return ThreadSummaryOutcome::Skipped;
    }
    if !tool_free_backend(env, &thread.participants) {
        return ThreadSummaryOutcome::Skipped;
    }

    let lines: Vec<String> = messages
        .iter()
        .map(|m| {
            let who = env
                .session_name(&m.from_session)
                .unwrap_or_else(|| m.from_session.chars().take(8).collect());
            format!("{who}: {}", flatten_lines(&m.body))
        })
        .collect();
    let mut text = match thread.summary.as_deref() {
        Some(prev) if !prev.is_empty() => format!("Previous summary: {prev}\n\n"),
        _ => String::new(),
    };
    text.push_str(&tail_lines(&lines, THREAD_BUDGET_BYTES));

    let Ok(_permit) = super::runner::gen_semaphore().acquire().await else {
        return ThreadSummaryOutcome::Skipped;
    };
    let summary = match env.summarize(THREAD_INSTRUCTION, &text).await {
        Ok(s) if !s.trim().is_empty() => {
            s.trim().chars().take(SUMMARY_MAX_CHARS).collect::<String>()
        }
        Ok(_) => {
            tracing::warn!(thread_id, "thread summary came back empty");
            return ThreadSummaryOutcome::Failed;
        }
        Err(e) => {
            tracing::warn!(thread_id, "thread summary failed: {e:#}");
            return ThreadSummaryOutcome::Failed;
        }
    };
    let stored = match db.lock() {
        Ok(guard) => guard.set_cross_session_thread_summary(thread_id, &summary, upto),
        Err(_) => Err(anyhow::anyhow!("db lock poisoned")),
    };
    if let Err(e) = stored {
        tracing::warn!(thread_id, "persisting thread summary failed: {e:#}");
        return ThreadSummaryOutcome::Failed;
    }
    env.emit(
        "crossmsg:thread-summarized",
        json!({ "thread_id": thread_id }),
    );
    ThreadSummaryOutcome::Stored
}

/// Returns at once; a close while a run for the same thread is in flight is dropped, and the next
/// close covers the gap through `summarized_at`.
pub fn spawn_thread_summary(
    db: SharedDb,
    env: Arc<dyn ThreadSummaryEnv>,
    thread_id: &str,
    upto: u64,
) {
    if !in_flight().insert(thread_id.to_string()) {
        return;
    }
    let thread_id = thread_id.to_string();
    tauri::async_runtime::spawn(async move {
        run_thread_summary(&db, env.as_ref(), &thread_id, upto).await;
        in_flight().remove(&thread_id);
    });
}

pub struct AppThreadSummaryEnv {
    app: AppHandle,
    workspaces: OnceLock<Vec<crate::models::Workspace>>,
}

impl AppThreadSummaryEnv {
    pub fn new(app: AppHandle) -> Self {
        Self {
            app,
            workspaces: OnceLock::new(),
        }
    }

    fn workspaces(&self) -> Option<&[crate::models::Workspace]> {
        if self.workspaces.get().is_none() {
            let db = self.app.try_state::<SharedDb>()?;
            let loaded = db.lock().ok()?.get_workspaces().ok()?;
            let _ = self.workspaces.set(loaded);
        }
        self.workspaces.get().map(Vec::as_slice)
    }
}

#[async_trait]
impl ThreadSummaryEnv for AppThreadSummaryEnv {
    fn feature_enabled(&self) -> bool {
        Config::load().cross_session.enabled
    }

    fn summary_backend(&self, session_id: &str) -> Option<SummaryBackend> {
        let ws = self
            .workspaces()?
            .iter()
            .find(|w| w.sessions.iter().any(|s| s.id == session_id))?;
        Some(Config::load().effective_summary_backend(&ws.repo_path))
    }

    fn session_name(&self, session_id: &str) -> Option<String> {
        self.workspaces()?
            .iter()
            .flat_map(|w| &w.sessions)
            .find(|s| s.id == session_id)
            .map(|s| s.name.clone())
            .filter(|n| !n.trim().is_empty())
    }

    fn agent_cli_binary(&self) -> Option<String> {
        let cfg = Config::load();
        self.app
            .try_state::<AgentRuntimeState>()
            .and_then(|agents| {
                agents.headless_print_command(cfg.default_agent.as_deref().unwrap_or("claude-code"))
            })
            .map(|cmd| cmd.binary)
    }

    async fn summarize(&self, instruction: &str, text: &str) -> Result<String> {
        let cfg = Config::load();
        let agent_cmd = self
            .app
            .try_state::<AgentRuntimeState>()
            .and_then(|agents| {
                agents.headless_print_command(cfg.default_agent.as_deref().unwrap_or("claude-code"))
            });
        let summary = super::summarize_text(
            cfg.summary.backend,
            &cfg.summary,
            agent_cmd,
            instruction,
            THREAD_LABEL,
            text,
        )
        .await?;
        Ok(summary.text)
    }

    fn emit(&self, event: &str, payload: Value) {
        let _ = self.app.emit(event, payload);
    }
}

#[cfg(test)]
#[path = "thread_tests.rs"]
mod thread_tests;

#[cfg(test)]
#[path = "thread_rereview_tests.rs"]
mod thread_rereview_tests;
