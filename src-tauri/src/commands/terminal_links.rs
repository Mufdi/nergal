use std::path::{Component, Path, PathBuf};

use serde::Serialize;
use tauri::State;

use crate::db::{Database, SharedDb};
use crate::fs_guard::resolve_within_base;

const MAX_TOKEN_CHARS: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResolvedPath {
    pub path: String,
    pub rel: String,
    pub alias: String,
    pub line: Option<u32>,
}

/// Splits a trailing `:line[:col]` off the token. A suffix only counts when it
/// is non-empty ASCII digits that fit `u32`; anything else stays in the name.
fn split_line_suffix(token: &str) -> (&str, Option<u32>) {
    let mut name = token.strip_suffix(':').unwrap_or(token);
    let mut line = None;
    for _ in 0..2 {
        let Some((head, tail)) = name.rsplit_once(':') else {
            break;
        };
        let parsed = if tail.bytes().all(|b| b.is_ascii_digit()) {
            tail.parse::<u32>().ok()
        } else {
            None
        };
        let Some(n) = parsed else {
            break;
        };
        line = Some(n);
        name = head;
    }
    (name, line)
}

fn is_network_path(raw: &str) -> bool {
    raw.starts_with("//") || raw.starts_with("\\\\")
}

/// Canonicalizing an absolute path touches the filesystem, and on a UNC or
/// automounted path that opens a network connection chosen by the PTY output.
/// Confinement is therefore decided on the raw text before any syscall.
fn lexically_within(base: &Path, canonical_base: &Path, candidate: &Path) -> bool {
    candidate.starts_with(base) || candidate.starts_with(canonical_base)
}

fn confined_hint(base: &Path, canonical_base: &Path, hint: Option<&Path>) -> Option<PathBuf> {
    let hint = hint?;
    if is_network_path(&hint.to_string_lossy()) || !lexically_within(base, canonical_base, hint) {
        return None;
    }
    let canonical = dunce::canonicalize(hint).ok()?;
    canonical.starts_with(canonical_base).then_some(canonical)
}

pub fn resolve_terminal_path_in(
    base: &Path,
    cwd_hint: Option<&Path>,
    token: &str,
) -> Option<ResolvedPath> {
    if token.chars().count() > MAX_TOKEN_CHARS {
        return None;
    }
    let (name, line) = split_line_suffix(token);
    if name.is_empty()
        || is_network_path(name)
        || Path::new(name)
            .components()
            .any(|c| matches!(c, Component::ParentDir))
    {
        return None;
    }
    let canonical_base = dunce::canonicalize(base).ok()?;
    let mut attempts: Vec<PathBuf> = Vec::new();
    if Path::new(name).is_absolute() {
        if !lexically_within(base, &canonical_base, Path::new(name)) {
            return None;
        }
    } else if let Some(hint) = confined_hint(base, &canonical_base, cwd_hint) {
        attempts.push(hint.join(name));
    }
    attempts.push(PathBuf::from(name));

    for attempt in attempts {
        let Ok(resolved) = resolve_within_base(base, &attempt.to_string_lossy()) else {
            continue;
        };
        if !resolved.is_file() {
            continue;
        }
        let Ok(rel) = resolved.strip_prefix(&canonical_base) else {
            continue;
        };
        return Some(ResolvedPath {
            path: resolved.to_string_lossy().into_owned(),
            rel: rel.to_string_lossy().into_owned(),
            alias: base.join(rel).to_string_lossy().into_owned(),
            line,
        });
    }
    None
}

/// `Ok(None)` is an unknown session or workspace (a miss); `Err` is a
/// database failure, which `resolve_session_cwd` cannot tell apart.
pub(crate) fn session_base_dir(db: &Database, session_id: &str) -> Result<Option<PathBuf>, String> {
    let Some(session) = db.find_session(session_id).map_err(|e| e.to_string())? else {
        return Ok(None);
    };
    if let Some(worktree) = session.worktree_path {
        return Ok(Some(worktree));
    }
    db.workspace_repo_path(&session.workspace_id)
        .map_err(|e| e.to_string())
}

/// Async so the file checks run off the Tauri main thread; the db guard is
/// released before any filesystem access.
#[tauri::command]
pub async fn resolve_terminal_path(
    db: State<'_, SharedDb>,
    session_id: String,
    cwd_hint: Option<String>,
    token: String,
) -> Result<Option<ResolvedPath>, String> {
    let base = {
        let guard = db.lock().map_err(|e| e.to_string())?;
        session_base_dir(&guard, &session_id)?
    };
    let Some(base) = base else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || {
        resolve_terminal_path_in(&base, cwd_hint.as_deref().map(Path::new), &token)
    })
    .await
    .map_err(|e| e.to_string())
}

#[cfg(test)]
#[path = "terminal_links_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "terminal_links_security_tests.rs"]
mod security_tests;
