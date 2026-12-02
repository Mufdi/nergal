//! Conservative merge of nergal's hook entries into `~/.codex/hooks.json`.
//!
//! Mirrors the CC `nergal setup` flow but targets Codex's hook config file.
//! Behavior:
//! 1. Read existing `~/.codex/hooks.json` (or start blank).
//! 2. For each event Codex supports, ensure nergal's `command` entry
//!    exists in the array, identified by a marker substring (`nergal hook`).
//! 3. Drop any obsolete nergal entries (matchers we no longer use) so old
//!    installs don't accumulate stale rows.
//! 4. Preserve every non-nergal entry verbatim so user customisations
//!    remain untouched.
//!
//! Atomic write: write to a temp file in the same directory, then rename.

use std::path::PathBuf;

use anyhow::{Context, Result};
use serde_json::{Value, json};

const NERGAL_MARKER: &str = "nergal hook";

/// Run the setup. Idempotent.
pub async fn run_codex_setup() -> Result<()> {
    let home = dirs::home_dir().context("home dir")?;
    let path = home.join(".codex/hooks.json");
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await.ok();
    }

    let existing = match tokio::fs::read_to_string(&path).await {
        Ok(s) => serde_json::from_str::<Value>(&s).unwrap_or(json!({})),
        Err(_) => json!({}),
    };

    let merged = merge_lenient_legacy(existing);
    let body = serde_json::to_string_pretty(&merged)?;
    write_atomic(&path, &body).await?;
    Ok(())
}

fn merge_lenient_legacy(existing: Value) -> Value {
    // Normalise to an object before mutating so we don't double-borrow.
    let mut root = match existing {
        Value::Object(map) => Value::Object(map),
        _ => json!({}),
    };
    let hooks_obj = root.as_object_mut().expect("normalised to object above");

    // A present-but-non-object "hooks" (legacy or hand-edited file) is
    // treated like a missing one — the same normalization the per-event
    // arrays get below. Panicking here crashed Codex setup on malformed
    // files, so this path must stay panic-free end to end.
    if !matches!(hooks_obj.get("hooks"), Some(Value::Object(_))) {
        hooks_obj.insert("hooks".to_string(), json!({}));
    }
    let Some(Value::Object(hooks_inner)) = hooks_obj.get_mut("hooks") else {
        // Provably unreachable (just normalized above); degrade to a no-op
        // merge rather than reintroduce a panic on the path this fix exists
        // to de-panic.
        return root;
    };

    for (event_name, nergal_command) in nergal_event_commands() {
        let event_array = hooks_inner
            .entry(event_name.to_string())
            .or_insert_with(|| Value::Array(vec![]));
        let arr = match event_array.as_array_mut() {
            Some(a) => a,
            None => {
                *event_array = Value::Array(vec![]);
                event_array.as_array_mut().unwrap()
            }
        };

        // 1) Drop obsolete nergal entries (any nergal-marked matcher that
        //    isn't the current shape). For now the rule is simple: keep the
        //    canonical entry shape, drop any other nergal entry.
        arr.retain(|entry| {
            !is_nergal_entry(entry) || matches_canonical_shape(entry, nergal_command)
        });

        // 2) Insert canonical entry if missing.
        let already_present = arr
            .iter()
            .any(|entry| matches_canonical_shape(entry, nergal_command));
        if !already_present {
            arr.push(canonical_entry(nergal_command));
        }
    }

    root
}

fn merge_nergal_entries(existing: Value) -> Result<Value> {
    Ok(merge_lenient_legacy(existing))
}

pub(crate) fn resolve_codex_hooks_path(
    _codex_home: Option<std::ffi::OsString>,
    _home: Option<PathBuf>,
) -> Option<PathBuf> {
    None
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct CodexHooksStatus {
    pub registered: bool,
    pub hooks_path: String,
    pub binary_on_path: bool,
    pub codex_installed: bool,
    pub error: Option<String>,
}

pub(crate) fn run_codex_setup_at(_path: &std::path::Path) -> Result<()> {
    Ok(())
}

pub(crate) fn install_then(path: &std::path::Path, on_success: impl FnOnce()) -> Result<()> {
    run_codex_setup_at(path)?;
    on_success();
    Ok(())
}

pub(crate) fn codex_hooks_status_at(
    path: &std::path::Path,
    codex_installed: bool,
    binary_on_path: bool,
) -> CodexHooksStatus {
    CodexHooksStatus {
        registered: false,
        hooks_path: path.display().to_string(),
        binary_on_path,
        codex_installed,
        error: None,
    }
}

fn nergal_event_commands() -> Vec<(&'static str, &'static str)> {
    // Codex's hook event names line up with CC's. Map each to the
    // corresponding `nergal hook ...` invocation.
    vec![
        ("SessionStart", "nergal hook send session-start"),
        ("SessionEnd", "nergal hook send session-end"),
        ("PreToolUse", "nergal hook send pre-tool"),
        ("PostToolUse", "nergal hook send post-tool"),
        ("Stop", "nergal hook send stop"),
        ("UserPromptSubmit", "nergal hook inject-edits"),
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

async fn write_atomic(path: &PathBuf, body: &str) -> Result<()> {
    let dir = path.parent().context("hooks.json has no parent")?;
    let tmp = dir.join(format!("hooks.json.tmp-{}", std::process::id()));
    tokio::fs::write(&tmp, body).await?;
    tokio::fs::rename(&tmp, path).await?;
    Ok(())
}

#[cfg(test)]
#[path = "setup_codex_tests.rs"]
mod setup_codex_tests;
