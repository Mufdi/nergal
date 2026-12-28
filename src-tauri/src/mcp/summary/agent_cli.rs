//! Agent-CLI summarizer: invokes a headless agent on the user's existing
//! subscription — no API key. Verified key-free this session for all four
//! adapters (claude `-p`, pi `-p`, codex `exec`, opencode `run`).
//!
//! Each agent recovers its answer differently
//! ([`HeadlessOutput`](crate::agents::HeadlessOutput)): clean stdout (claude,
//! pi), a `--output-last-message` file (codex, whose stdout carries a banner),
//! or `--format json` JSONL (opencode). The transcript + instruction ride as
//! the single final prompt argument (the verified path), not stdin.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use async_trait::async_trait;
use tokio::process::Command;

use super::{Summarizer, Summary};
use crate::agents::{HeadlessOutput, HeadlessPrintCommand};

/// Hard cap so a hung agent never strands the in-flight guard.
const TIMEOUT: Duration = Duration::from_secs(120);

pub struct AgentCliBackend {
    cmd: HeadlessPrintCommand,
}

impl AgentCliBackend {
    pub fn new(cmd: HeadlessPrintCommand) -> Self {
        Self { cmd }
    }
}

/// Unique temp path for the codex `--output-last-message` sink. pid + counter
/// avoids collisions when two sessions summarize concurrently.
fn unique_message_path() -> std::path::PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("nergal-summary-{}-{n}.txt", std::process::id()))
}

pub(super) struct SpawnPlan {
    pub args: Vec<String>,
    pub cwd: std::path::PathBuf,
}

struct RemoveDirOnDrop(std::path::PathBuf);

impl Drop for RemoveDirOnDrop {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A fresh empty directory per run, so a summarizer that does reach a tool finds nothing of the
/// app's checkout, and two runs never share state.
fn fresh_empty_dir() -> Result<std::path::PathBuf> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("nergal-summary-cwd-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir)
        .with_context(|| format!("creating summarizer working dir {}", dir.display()))?;
    Ok(dir)
}

/// The summarizer reads untrusted message bodies, so it gets no built-in tools, no MCP servers
/// and no session file. The prompt stays the last argument; `--tools` is variadic, so the flag
/// after it is what keeps it from swallowing the prompt.
pub(super) fn spawn_plan(
    cmd: &HeadlessPrintCommand,
    prompt: &str,
    message_file: Option<&std::path::Path>,
) -> Result<SpawnPlan> {
    let binary = std::path::Path::new(&cmd.binary)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let mut args = cmd.args.clone();
    let mut cwd_override = None;
    match binary {
        "claude" => args.extend(
            [
                "--tools",
                "",
                "--strict-mcp-config",
                "--no-session-persistence",
            ]
            .map(String::from),
        ),
        "codex" => {
            let cwd = fresh_empty_dir()?;
            args.extend(
                [
                    "--ignore-user-config",
                    "--ephemeral",
                    "--sandbox",
                    "read-only",
                    "--skip-git-repo-check",
                    "--cd",
                ]
                .map(String::from),
            );
            args.push(cwd.to_string_lossy().into_owned());
            cwd_override = Some(cwd);
        }
        _ => {}
    }
    if let (HeadlessOutput::LastMessageFile { flag }, Some(path)) = (&cmd.output, message_file) {
        args.push(flag.clone());
        args.push(path.to_string_lossy().into_owned());
    }
    args.push(prompt.to_string());
    Ok(SpawnPlan {
        args,
        cwd: match cwd_override {
            Some(cwd) => cwd,
            None => fresh_empty_dir()?,
        },
    })
}

/// Invisible and never part of a real path.
const MENTION_BREAK: char = '\u{2060}';

/// Claude Code attaches the file of an `@path` before the model runs, with no tool call, so
/// untrusted text could send any local file. The variable set on the child stops that too, but it
/// is undocumented and a later version may drop it.
fn break_mentions(content: &str) -> String {
    let mut out = String::with_capacity(content.len());
    let mut in_word = false;
    for c in content.chars() {
        out.push(c);
        if c == '@' && !in_word {
            out.push(MENTION_BREAK);
        }
        // Wider than the CLI's own list (white space and some CJK marks), which can grow.
        in_word = c.is_alphanumeric();
    }
    out
}

fn restore_mentions(answer: &str) -> String {
    answer.replace(&format!("@{MENTION_BREAK}"), "@")
}

#[async_trait]
impl Summarizer for AgentCliBackend {
    async fn summarize(&self, instruction: &str, label: &str, content: &str) -> Result<Summary> {
        let content = break_mentions(content);
        let prompt = format!("{instruction}\n\n---\n{label}:\n{content}");
        tracing::info!(binary = %self.cmd.binary, "running agent-CLI summarizer");

        let msg_file = match &self.cmd.output {
            HeadlessOutput::LastMessageFile { .. } => Some(unique_message_path()),
            _ => None,
        };
        let plan = spawn_plan(&self.cmd, &prompt, msg_file.as_deref())?;
        let cwd = plan.cwd.clone();
        let _cleanup = RemoveDirOnDrop(cwd.clone());

        let mut cmd = Command::new(&self.cmd.binary);
        crate::platform_spawn::NoWindow::no_window(&mut cmd);
        let child = cmd
            .args(&plan.args)
            .current_dir(&cwd)
            .env("CLAUDE_CODE_DISABLE_ATTACHMENTS", "1")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .with_context(|| {
                format!(
                    "spawning summarizer agent `{}` (is it on PATH?)",
                    self.cmd.binary
                )
            })?;

        let output = match tokio::time::timeout(TIMEOUT, child.wait_with_output()).await {
            Ok(res) => res.context("waiting on summarizer agent")?,
            Err(_) => {
                if let Some(p) = &msg_file {
                    let _ = std::fs::remove_file(p);
                }
                bail!("summarizer agent timed out after {}s", TIMEOUT.as_secs());
            }
        };
        if !output.status.success() {
            if let Some(p) = &msg_file {
                let _ = std::fs::remove_file(p);
            }
            let stderr = String::from_utf8_lossy(&output.stderr);
            bail!(
                "summarizer agent exited {}: {}",
                output.status,
                stderr.trim()
            );
        }

        let (text, token_cost) = match &self.cmd.output {
            HeadlessOutput::Stdout => (
                String::from_utf8_lossy(&output.stdout).trim().to_string(),
                None,
            ),
            HeadlessOutput::LastMessageFile { .. } => {
                let path = msg_file.expect("LastMessageFile sets msg_file");
                let body = std::fs::read_to_string(&path)
                    .with_context(|| format!("reading summarizer output {}", path.display()))?;
                let _ = std::fs::remove_file(&path);
                (body.trim().to_string(), None)
            }
            HeadlessOutput::OpencodeJsonl => {
                parse_opencode_jsonl(&String::from_utf8_lossy(&output.stdout))
            }
        };

        if text.is_empty() {
            bail!("summarizer agent produced no output");
        }
        Ok(Summary {
            text: restore_mentions(&text),
            // The binary stands in for the model: the headless CLI reports no
            // machine-readable model id.
            model: Some(self.cmd.binary.clone()),
            token_cost,
        })
    }
}

/// Concatenate the `part.text` of every `{"type":"text"}` event and sum
/// `part.tokens.total` across `step_finish` events. Malformed lines are skipped.
fn parse_opencode_jsonl(stdout: &str) -> (String, Option<i64>) {
    let mut text = String::new();
    let mut tokens: i64 = 0;
    for line in stdout.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        match v.get("type").and_then(|t| t.as_str()) {
            Some("text") => {
                if let Some(t) = v.pointer("/part/text").and_then(|t| t.as_str()) {
                    text.push_str(t);
                }
            }
            Some("step_finish") => {
                if let Some(n) = v.pointer("/part/tokens/total").and_then(|n| n.as_i64()) {
                    tokens += n;
                }
            }
            _ => {}
        }
    }
    let token_cost = (tokens > 0).then_some(tokens);
    (text.trim().to_string(), token_cost)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_opencode_text_and_tokens() {
        let jsonl = r#"{"type":"step_start","part":{}}
{"type":"text","part":{"type":"text","text":"Refactored "}}
{"type":"text","part":{"type":"text","text":"the auth flow."}}
{"type":"step_finish","part":{"tokens":{"total":1234}}}"#;
        let (text, cost) = parse_opencode_jsonl(jsonl);
        assert_eq!(text, "Refactored the auth flow.");
        assert_eq!(cost, Some(1234));
    }

    #[test]
    fn opencode_skips_malformed_lines_and_zero_tokens() {
        let jsonl = "not json\n{\"type\":\"text\",\"part\":{\"text\":\"hi\"}}\n";
        let (text, cost) = parse_opencode_jsonl(jsonl);
        assert_eq!(text, "hi");
        assert_eq!(cost, None);
    }
}
