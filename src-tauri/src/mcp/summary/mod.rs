//! Opt-in AI session summaries (phase 6).
//!
//! Off by default. Two mutually-exclusive backends, chosen via the single
//! [`SummaryBackend`](crate::config::SummaryBackend) config enum:
//! - `AgentCli` — headless agent on the user's subscription, no API key.
//! - `ApiKey`   — provider-agnostic OpenAI-compatible HTTP, key in the keyring.
//!
//! The read path never invokes a backend; generation runs detached on `Stop`
//! and writes the `session_summaries` table the descriptor reads from.

mod agent_cli;
mod api_key;
pub mod isolated;
pub mod runner;
mod secret;
pub mod thread;
pub mod translate;

use std::path::Path;

use anyhow::{Result, anyhow, bail};
use async_trait::async_trait;

pub use secret::{clear_api_key, has_api_key, load_api_key, store_api_key};

use crate::agents::{HeadlessOutput, HeadlessPrintCommand};
use crate::config::{Config, ConfigHandle, SummaryBackend, SummaryConfig};
use agent_cli::AgentCliBackend;
use api_key::ApiKeyBackend;

/// Instruction handed to every backend. The transcript rides as the user/stdin
/// payload; this keeps the model focused on a terse, factual recap.
pub(super) const INSTRUCTION: &str = "You are summarizing a coding-agent session transcript. \
In 2-3 sentences, state concretely what the session accomplished: the task, the \
files or components changed, and the outcome. No preamble, no bullet points, no \
markdown headers — just the summary prose.";

const TRANSCRIPT_LABEL: &str = "SESSION TRANSCRIPT";

/// Max transcript bytes fed to a backend (~12k tokens at ~4 bytes/token). The
/// tail is kept, since the most recent turns carry the session's conclusion.
const TRANSCRIPT_BUDGET_BYTES: usize = 48_000;

/// Rollouts grow to hundreds of MiB; only the tail is ever condensed, so the
/// seek bound keeps the detached task's memory flat.
const CODEX_ROLLOUT_WINDOW_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranscriptFormat {
    /// Raw-tail input used by every non-Codex agent (Claude Code, OpenCode, Pi); the
    /// name is kept because the variant predates the other agents.
    ClaudeCode,
    CodexRollout,
}

/// A generated summary plus optional usage accounting.
#[derive(Debug, Clone)]
pub struct Summary {
    pub text: String,
    pub model: Option<String>,
    /// Total tokens billed when the backend reports usage; `None` for the
    /// headless agent CLI, which surfaces no machine-readable usage.
    pub token_cost: Option<i64>,
}

#[async_trait]
trait Summarizer {
    async fn summarize(&self, instruction: &str, label: &str, content: &str) -> Result<Summary>;
}

/// Read + truncate the transcript and run the selected backend. The caller is
/// responsible for having resolved `backend` via
/// [`Config::effective_summary_backend`](crate::config::Config::effective_summary_backend);
/// `Off` is rejected here as a guard.
pub async fn summarize_transcript(
    backend: SummaryBackend,
    cfg: &SummaryConfig,
    agent_cmd: Option<HeadlessPrintCommand>,
    transcript_path: &Path,
    format: TranscriptFormat,
) -> Result<Summary> {
    let path = transcript_path.to_path_buf();
    let transcript = tokio::task::spawn_blocking(move || summary_input(&path, format))
        .await
        .map_err(|e| anyhow!("reading transcript task failed: {e}"))??;
    if transcript.trim().is_empty() {
        bail!("transcript is empty");
    }
    run_backend(
        backend,
        cfg,
        agent_cmd,
        INSTRUCTION,
        TRANSCRIPT_LABEL,
        &transcript,
    )
    .await
}

pub async fn summarize_text(
    backend: SummaryBackend,
    cfg: &SummaryConfig,
    agent_cmd: Option<HeadlessPrintCommand>,
    instruction: &str,
    label: &str,
    text: &str,
) -> Result<Summary> {
    run_backend(backend, cfg, agent_cmd, instruction, label, text).await
}

/// The explicit summary command wins over the default agent's verified headless command.
fn resolve_agent_command(
    cfg: &SummaryConfig,
    default: Option<HeadlessPrintCommand>,
) -> Option<HeadlessPrintCommand> {
    match cfg.agent_command.as_deref().map(str::trim) {
        Some(bin) if !bin.is_empty() => Some(HeadlessPrintCommand {
            binary: bin.to_string(),
            args: vec!["-p".to_string()],
            output: HeadlessOutput::Stdout,
        }),
        _ => default,
    }
}

async fn run_backend(
    backend: SummaryBackend,
    cfg: &SummaryConfig,
    agent_cmd: Option<HeadlessPrintCommand>,
    instruction: &str,
    label: &str,
    content: &str,
) -> Result<Summary> {
    match backend {
        SummaryBackend::Off => bail!("summaries are disabled for this session"),
        SummaryBackend::AgentCli => {
            let cmd = resolve_agent_command(cfg, agent_cmd).ok_or_else(|| {
                anyhow!(
                    "the default agent has no verified headless summary mode — \
                     set a summary command, switch the default agent, \
                     or use API-key mode"
                )
            })?;
            AgentCliBackend::new(cmd)
                .summarize(instruction, label, content)
                .await
        }
        SummaryBackend::ApiKey => {
            // Validate cheap config before the keyring lookup so missing
            // endpoint/model surface a clear error without a secret-service hit.
            let base = cfg
                .api_base_url
                .clone()
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| anyhow!("API-key mode enabled but no base URL configured"))?;
            let model = cfg
                .api_model
                .clone()
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| anyhow!("API-key mode enabled but no model configured"))?;
            let key =
                load_api_key()?.ok_or_else(|| anyhow!("API-key mode enabled but no key stored"))?;
            ApiKeyBackend::new(base, model, key)
                .summarize(instruction, label, content)
                .await
        }
    }
}

/// Everything the Settings UI needs to render the two summary switches. The
/// API key itself is never returned — only whether one is stored.
#[derive(serde::Serialize)]
pub struct SummarySettings {
    pub backend: SummaryBackend,
    pub agent_command: Option<String>,
    pub api_base_url: Option<String>,
    pub api_model: Option<String>,
    pub has_api_key: bool,
    pub disabled_projects: Vec<String>,
    pub translation_language: Option<String>,
}

impl SummarySettings {
    pub fn from_config(cfg: SummaryConfig, has_api_key: bool) -> Self {
        Self {
            backend: cfg.backend,
            agent_command: cfg.agent_command,
            api_base_url: cfg.api_base_url,
            api_model: cfg.api_model,
            has_api_key,
            disabled_projects: cfg.disabled_projects,
            translation_language: cfg.translation_language,
        }
    }
}

#[tauri::command]
pub fn summary_get_settings() -> Result<SummarySettings, String> {
    Ok(SummarySettings::from_config(
        Config::load().summary,
        has_api_key().unwrap_or(false),
    ))
}

/// Fields left `None` keep their stored value; `Some(None)` clears an optional one.
#[derive(Default)]
pub struct SummaryPatch {
    pub backend: Option<SummaryBackend>,
    pub agent_command: Option<Option<String>>,
    pub api_base_url: Option<Option<String>>,
    pub api_model: Option<Option<String>>,
    pub translation_language: Option<Option<String>>,
}

pub fn summary_set_core(handle: &ConfigHandle, patch: SummaryPatch) -> Result<(), String> {
    handle.update(|config| {
        let summary = &mut config.summary;
        if let Some(backend) = patch.backend {
            summary.backend = backend;
        }
        if let Some(value) = patch.agent_command {
            summary.agent_command = value;
        }
        if let Some(value) = patch.api_base_url {
            summary.api_base_url = value;
        }
        if let Some(value) = patch.api_model {
            summary.api_model = value;
        }
        if let Some(value) = patch.translation_language {
            summary.translation_language = value;
        }
        Ok(())
    })
}

/// Persist the summary backend choice + its fields. Mutual exclusivity is
/// structural: `backend` is a single enum value, so there is no way to enable
/// both modes at once. The API key is set separately via [`set_summary_api_key`].
#[tauri::command]
pub fn summary_set_settings(
    backend: SummaryBackend,
    agent_command: Option<String>,
    api_base_url: Option<String>,
    api_model: Option<String>,
) -> Result<(), String> {
    summary_set_core(
        &ConfigHandle::app(),
        SummaryPatch {
            backend: Some(backend),
            agent_command: Some(agent_command),
            api_base_url: Some(api_base_url),
            api_model: Some(api_model),
            translation_language: None,
        },
    )
}

pub fn summary_set_translation_language_core(
    handle: &ConfigHandle,
    language: Option<String>,
) -> Result<(), String> {
    let language = language
        .map(|language| language.trim().to_string())
        .filter(|language| !language.is_empty());
    if language
        .as_deref()
        .is_some_and(|l| !translate::valid_language(l))
    {
        return Err(translate::BAD_LANGUAGE.to_string());
    }
    summary_set_core(
        handle,
        SummaryPatch {
            translation_language: Some(language),
            ..SummaryPatch::default()
        },
    )
}

#[tauri::command]
pub fn summary_set_translation_language(language: Option<String>) -> Result<(), String> {
    summary_set_translation_language_core(&ConfigHandle::app(), language)
}

pub fn summary_set_project_disabled_core(
    handle: &ConfigHandle,
    project_path: &str,
    disabled: bool,
) -> Result<String, String> {
    let key = Config::canonicalize_project_path(std::path::Path::new(project_path));
    let stored = key.clone();
    handle.update(move |config| {
        let list = &mut config.summary.disabled_projects;
        let present = list.iter().any(|p| p == &stored);
        if disabled && !present {
            list.push(stored);
        } else if !disabled && present {
            list.retain(|p| p != &stored);
        }
        Ok(())
    })?;
    Ok(key)
}

#[tauri::command]
pub fn summary_set_project_disabled(project_path: String, disabled: bool) -> Result<(), String> {
    summary_set_project_disabled_core(&ConfigHandle::app(), &project_path, disabled).map(|_| ())
}

#[tauri::command]
pub fn set_summary_api_key(key: String) -> Result<(), String> {
    store_api_key(&key).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
pub fn clear_summary_api_key() -> Result<(), String> {
    clear_api_key().map_err(|e| format!("{e:#}"))
}

#[tauri::command]
pub fn has_summary_api_key() -> Result<bool, String> {
    has_api_key().map_err(|e| format!("{e:#}"))
}

fn summary_input(path: &Path, format: TranscriptFormat) -> Result<String> {
    match format {
        TranscriptFormat::ClaudeCode => read_tail(path, TRANSCRIPT_BUDGET_BYTES),
        TranscriptFormat::CodexRollout => condense_codex_rollout(path),
    }
}

fn condense_codex_rollout(path: &Path) -> Result<String> {
    let mut file = std::fs::File::open(path)
        .map_err(|e| anyhow!("reading transcript {}: {e}", path.display()))?;
    let len = file
        .metadata()
        .map_err(|e| anyhow!("reading transcript {}: {e}", path.display()))?
        .len();
    let tail = read_tail_from(&mut file, len, CODEX_ROLLOUT_WINDOW_BYTES)
        .map_err(|e| anyhow!("reading transcript {}: {e}", path.display()))?;
    let bytes = codex_conversation(&tail).into_bytes();
    let bytes_len = bytes.len() as u64;
    // Trimming through the reader avoids slicing the String by byte index,
    // which would panic on a multibyte cut inside the detached task.
    read_tail_from(
        &mut std::io::Cursor::new(bytes),
        bytes_len,
        TRANSCRIPT_BUDGET_BYTES,
    )
}

/// Empty when no user or assistant text was found: tool names alone are not a
/// conversation worth summarizing.
fn codex_conversation(tail: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut has_text = false;
    for raw in tail.lines() {
        if !raw.contains("\"response_item\"") {
            continue;
        }
        let Ok(value) = serde_json::from_str::<serde_json::Value>(raw) else {
            continue;
        };
        if value.get("type").and_then(|t| t.as_str()) != Some("response_item") {
            continue;
        }
        let Some(payload) = value.get("payload") else {
            continue;
        };
        match payload.get("type").and_then(|t| t.as_str()) {
            Some("message") => {
                let (label, part_type, is_user) = match payload.get("role").and_then(|r| r.as_str())
                {
                    Some("user") => ("User", "input_text", true),
                    Some("assistant") => ("Assistant", "output_text", false),
                    _ => continue,
                };
                let Some(parts) = payload.get("content").and_then(|c| c.as_array()) else {
                    continue;
                };
                let texts: Vec<&str> = parts
                    .iter()
                    .filter(|p| p.get("type").and_then(|t| t.as_str()) == Some(part_type))
                    .filter_map(|p| p.get("text").and_then(|t| t.as_str()))
                    .filter(|t| !(is_user && is_injected_context(t)))
                    .collect();
                if texts.is_empty() {
                    continue;
                }
                has_text = true;
                lines.push(format!("{label}: {}", texts.join("\n")));
            }
            Some("function_call") | Some("custom_tool_call") => {
                if let Some(name) = payload.get("name").and_then(|n| n.as_str()) {
                    lines.push(format!("Tool: {name}"));
                }
            }
            Some("local_shell_call") => lines.push("Tool: shell".to_string()),
            _ => {}
        }
    }
    if has_text {
        lines.join("\n")
    } else {
        String::new()
    }
}

/// Codex injects environment and AGENTS.md context as user messages, and wraps
/// pasted images in marker parts carrying a local path; none of it describes
/// what the session did.
fn is_injected_context(text: &str) -> bool {
    let t = text.trim();
    if t.starts_with("# AGENTS.md instructions") || t.starts_with("<image") || t == "</image>" {
        return true;
    }
    let Some(rest) = t.strip_prefix('<') else {
        return false;
    };
    let Some(end) = rest.find('>') else {
        return false;
    };
    let name = &rest[..end];
    !name.is_empty()
        && name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
        && t.ends_with(&format!("</{name}>"))
}

/// Keep the last `budget` bytes of the file, aligned to a line boundary so a
/// backend never sees a half-line of JSONL. Returns the whole file when smaller.
fn read_tail(path: &Path, budget: usize) -> Result<String> {
    let mut file = std::fs::File::open(path)
        .map_err(|e| anyhow!("reading transcript {}: {e}", path.display()))?;
    let len = file
        .metadata()
        .map_err(|e| anyhow!("reading transcript {}: {e}", path.display()))?
        .len();
    read_tail_from(&mut file, len, budget)
        .map_err(|e| anyhow!("reading transcript {}: {e}", path.display()))
}

/// `len` is pinned by the caller: the transcript can grow between the length
/// read and this read, and the result must still honor the budget.
fn read_tail_from<R: std::io::Read + std::io::Seek>(
    reader: &mut R,
    len: u64,
    budget: usize,
) -> Result<String> {
    use std::io::{Read, SeekFrom};

    let window = (budget as u64).min(len);
    reader.seek(SeekFrom::Start(len - window))?;
    let mut bytes = Vec::with_capacity(window as usize);
    reader.take(window).read_to_end(&mut bytes)?;

    let from = if len > budget as u64 {
        // The cut can land mid-line or mid-character; dropping to the next
        // newline keeps only whole lines.
        bytes
            .iter()
            .position(|b| *b == b'\n')
            .map_or(0, |nl| nl + 1)
    } else {
        0
    };
    Ok(String::from_utf8_lossy(&bytes[from..]).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn off_backend_never_reads_or_invokes() {
        // Off is a guard error even with a valid transcript: the runner gates on
        // it earlier, but the entrypoint must never invoke a backend when Off.
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("t.jsonl");
        std::fs::write(&p, "some transcript\n").unwrap();
        let cfg = SummaryConfig::default();
        let err = summarize_transcript(
            SummaryBackend::Off,
            &cfg,
            None,
            &p,
            TranscriptFormat::ClaudeCode,
        )
        .await
        .unwrap_err();
        assert!(err.to_string().contains("disabled"));
    }

    #[tokio::test]
    async fn api_key_mode_without_config_fails_fast() {
        // No base URL / model / key configured → a clear error, no panic, no
        // network call attempted past the missing-config guard.
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("t.jsonl");
        std::fs::write(&p, "transcript body\n").unwrap();
        let cfg = SummaryConfig {
            backend: SummaryBackend::ApiKey,
            ..SummaryConfig::default()
        };
        let err = summarize_transcript(
            SummaryBackend::ApiKey,
            &cfg,
            None,
            &p,
            TranscriptFormat::ClaudeCode,
        )
        .await
        .unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("API-key mode") || msg.contains("key"));
    }

    #[test]
    fn read_tail_returns_whole_small_file() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("t.jsonl");
        std::fs::write(&p, "line1\nline2\n").unwrap();
        assert_eq!(read_tail(&p, 1000).unwrap(), "line1\nline2\n");
    }

    #[test]
    fn read_tail_keeps_whole_last_lines_under_budget() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("t.jsonl");
        let body = (0..1000)
            .map(|i| format!("line-{i}"))
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(&p, &body).unwrap();
        let tail = read_tail(&p, 200).unwrap();
        assert!(tail.len() <= 200);
        // No leading partial line.
        assert!(tail.starts_with("line-"));
        // The very last line survives.
        assert!(tail.contains("line-999"));
    }
}

#[cfg(test)]
#[path = "read_tail_tests.rs"]
mod read_tail_tests;

#[cfg(test)]
#[path = "codex_input_tests.rs"]
mod codex_input_tests;

#[cfg(test)]
#[path = "isolation_tests.rs"]
mod isolation_tests;

#[cfg(test)]
#[path = "codex_isolation_tests.rs"]
mod codex_isolation_tests;

#[cfg(all(test, unix))]
#[path = "mention_tests.rs"]
mod mention_tests;
