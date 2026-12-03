//! Conservative merge of nergal's hook entries into Codex's `hooks.json`.
//!
//! Nergal-marked entries are identified by the `nergal hook` substring; every
//! other entry is preserved verbatim. Malformed files fail the install rather
//! than being replaced, so a user's hand-written hooks are never destroyed.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};

const NERGAL_MARKER: &str = "nergal hook";

fn merge_nergal_entries(existing: Value) -> Result<Value> {
    let Value::Object(mut root) = existing else {
        bail!("hooks.json root is not a JSON object");
    };
    let hooks = root
        .entry("hooks".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    let Value::Object(hooks) = hooks else {
        bail!("`hooks` in hooks.json is not an object");
    };

    for (event_name, nergal_command) in nergal_event_commands() {
        let slot = hooks
            .entry(event_name.to_string())
            .or_insert_with(|| Value::Array(vec![]));
        let Value::Array(arr) = slot else {
            bail!("`{event_name}` in hooks.json is not an array");
        };

        arr.retain(|entry| {
            !is_nergal_entry(entry) || matches_canonical_shape(entry, nergal_command)
        });
        if !arr
            .iter()
            .any(|entry| matches_canonical_shape(entry, nergal_command))
        {
            arr.push(canonical_entry(nergal_command));
        }
    }

    Ok(Value::Object(root))
}

pub(crate) fn resolve_codex_home(
    codex_home: Option<OsString>,
    home: Option<PathBuf>,
) -> Option<PathBuf> {
    match codex_home.filter(|v| !v.is_empty()) {
        Some(dir) => Some(PathBuf::from(dir)),
        None => home.map(|h| h.join(".codex")),
    }
}

pub(crate) fn resolve_codex_hooks_path(
    codex_home: Option<OsString>,
    home: Option<PathBuf>,
) -> Option<PathBuf> {
    resolve_codex_home(codex_home, home).map(|dir| dir.join("hooks.json"))
}

pub(crate) fn codex_hooks_path() -> Option<PathBuf> {
    resolve_codex_hooks_path(std::env::var_os("CODEX_HOME"), dirs::home_dir())
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct CodexHooksStatus {
    pub registered: bool,
    pub hooks_path: String,
    pub binary_on_path: bool,
    pub codex_installed: bool,
    pub error: Option<String>,
}

fn read_existing(path: &Path) -> Result<Option<Value>> {
    let raw = match std::fs::read_to_string(path) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    };
    let value = serde_json::from_str::<Value>(&raw)
        .with_context(|| format!("hooks.json is not valid JSON ({})", path.display()))?;
    Ok(Some(value))
}

pub(crate) fn run_codex_setup_at(path: &Path) -> Result<()> {
    let existing = read_existing(path)?;
    let had_file = existing.is_some();
    let before = existing.unwrap_or_else(|| json!({}));
    let merged = merge_nergal_entries(before.clone())?;
    if had_file && merged == before {
        return Ok(());
    }
    if had_file {
        let backup = path.with_file_name("hooks.json.bak");
        std::fs::copy(path, &backup).context("creating hooks.json backup")?;
    }
    let body = serde_json::to_string_pretty(&merged)?;
    crate::atomic_write::write_atomic(path, body).context("writing hooks.json")?;
    Ok(())
}

pub(crate) fn install_then(path: &Path, on_success: impl FnOnce()) -> Result<()> {
    run_codex_setup_at(path)?;
    on_success();
    Ok(())
}

pub(crate) fn codex_hooks_status_at(
    path: &Path,
    codex_installed: bool,
    binary_on_path: bool,
) -> CodexHooksStatus {
    let outcome = read_existing(path).and_then(|existing| match existing {
        None => Ok(false),
        Some(value) => Ok(merge_nergal_entries(value.clone())? == value),
    });
    let (registered, error) = match outcome {
        Ok(registered) => (registered, None),
        Err(e) => (false, Some(format!("{e:#}"))),
    };
    CodexHooksStatus {
        registered,
        hooks_path: path.display().to_string(),
        binary_on_path,
        codex_installed,
        error,
    }
}

fn nergal_event_commands() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "SessionStart",
            "nergal hook send session-start --agent codex",
        ),
        ("SessionEnd", "nergal hook send session-end --agent codex"),
        ("PreToolUse", "nergal hook send pre-tool --agent codex"),
        ("PostToolUse", "nergal hook send post-tool --agent codex"),
        ("Stop", "nergal hook send stop --agent codex"),
        (
            "UserPromptSubmit",
            "nergal hook send user-prompt --agent codex",
        ),
    ]
}

fn canonical_entry(command: &str) -> Value {
    json!({
        "matcher": "*",
        "hooks": [{
            "type": "command",
            "command": command,
            "async": true
        }]
    })
}

fn is_nergal_entry(entry: &Value) -> bool {
    let hooks = match entry.get("hooks").and_then(|v| v.as_array()) {
        Some(a) => a,
        None => return false,
    };
    hooks.iter().any(|h| {
        h.get("command")
            .and_then(|v| v.as_str())
            .is_some_and(|c| c.contains(NERGAL_MARKER))
    })
}

fn matches_canonical_shape(entry: &Value, expected_command: &str) -> bool {
    let hooks = match entry.get("hooks").and_then(|v| v.as_array()) {
        Some(a) => a,
        None => return false,
    };
    hooks.iter().any(|h| {
        h.get("command")
            .and_then(|v| v.as_str())
            .is_some_and(|c| c == expected_command)
    })
}

#[cfg(test)]
#[path = "setup_codex_tests.rs"]
mod setup_codex_tests;
