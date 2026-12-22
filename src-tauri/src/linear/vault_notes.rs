//! Vault issue notes (`<vault>/Projects/<project>/Linear/FRI-<n>.md`) written
//! by the Linear sweep: a flat YAML frontmatter followed by the issue body.
//! The reader is deliberately minimal (scalars and `  - item` lists) because
//! the sweep is the only writer of the format.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Result, anyhow, bail};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::atomic_write::write_atomic;

pub(crate) const CHANGED_ON_DISK: &str = "The note changed on disk. Reopen it to edit.";
const READ_ONLY: &str = "This note is read-only.";
const LIVE_ISSUE: &str = "This note belongs to a live Linear issue and is read-only.";

#[derive(Debug, Clone, PartialEq)]
pub struct VaultNote {
    pub id: String,
    pub title: String,
    pub project: Option<String>,
    pub linear_status: Option<String>,
    pub linear_status_type: Option<String>,
    pub linear_priority: Option<String>,
    pub milestone: Option<String>,
    pub estimate: Option<f64>,
    pub labels: Vec<String>,
    pub assignee: Option<String>,
    pub promoted_to: Option<String>,
    pub body: String,
    pub frontmatter_len: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultIssueView {
    pub id: String,
    pub title: String,
    pub project_dir: String,
    pub project: Option<String>,
    pub linear_status: Option<String>,
    pub linear_status_type: Option<String>,
    pub linear_priority: Option<String>,
    pub milestone: Option<String>,
    pub estimate: Option<f64>,
    pub labels: Vec<String>,
    pub assignee: Option<String>,
    pub promoted_to: Option<String>,
    pub hash: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultNoteView {
    #[serde(flatten)]
    pub issue: VaultIssueView,
    pub body: String,
    pub editable: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultListing {
    pub vault_configured: bool,
    pub workspace_id: String,
    pub issues: Vec<VaultIssueView>,
}

impl VaultListing {
    pub fn no_vault(workspace_id: &str) -> Self {
        Self {
            vault_configured: false,
            workspace_id: workspace_id.to_string(),
            issues: Vec::new(),
        }
    }
}

pub(crate) fn is_issue_id(s: &str) -> bool {
    s.strip_prefix("FRI-")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

fn unquote(raw: &str) -> String {
    let v = raw.trim();
    match v.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        Some(inner) => inner.replace("\\\"", "\"").replace("\\\\", "\\"),
        None => v.to_string(),
    }
}

fn non_empty(v: Option<String>) -> Option<String> {
    v.filter(|s| !s.is_empty())
}

pub fn parse_note(text: &str) -> Option<VaultNote> {
    let mut lines = text.split_inclusive('\n');
    let first = lines.next()?;
    if first.trim_end() != "---" {
        return None;
    }
    let mut offset = first.len();
    let mut fields: Vec<(String, String)> = Vec::new();
    let mut lists: Vec<(String, Vec<String>)> = Vec::new();
    let mut last_key: Option<String> = None;
    let mut frontmatter_len = None;

    for line in lines {
        offset += line.len();
        let content = line.trim_end_matches(['\n', '\r']);
        if content.trim_end() == "---" {
            frontmatter_len = Some(offset);
            break;
        }
        if content.starts_with([' ', '\t']) {
            let item = content.trim_start();
            if let (Some(rest), Some(key)) = (item.strip_prefix("- "), last_key.as_ref()) {
                match lists.iter_mut().find(|(k, _)| k == key) {
                    Some((_, items)) => items.push(unquote(rest)),
                    None => lists.push((key.clone(), vec![unquote(rest)])),
                }
            }
            continue;
        }
        if let Some((key, value)) = content.split_once(':') {
            let key = key.trim().to_string();
            fields.push((key.clone(), unquote(value)));
            last_key = Some(key);
        }
    }
    let frontmatter_len = frontmatter_len?;

    let scalar = |key: &str| {
        non_empty(
            fields
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.clone()),
        )
    };
    let list = |key: &str| -> Vec<String> {
        lists
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, items)| items.clone())
            .unwrap_or_default()
    };

    if scalar("type").as_deref() != Some("linear-issue") {
        return None;
    }
    let id = scalar("id").filter(|id| is_issue_id(id))?;
    let title = list("aliases")
        .into_iter()
        .find(|a| !a.is_empty())
        .unwrap_or_else(|| id.clone());

    Some(VaultNote {
        title,
        project: scalar("project"),
        linear_status: scalar("linear_status"),
        linear_status_type: scalar("linear_status_type"),
        linear_priority: scalar("linear_priority"),
        milestone: scalar("milestone"),
        estimate: scalar("estimate").and_then(|e| e.parse().ok()),
        labels: list("labels"),
        assignee: scalar("assignee"),
        promoted_to: scalar("promoted_to"),
        body: text[frontmatter_len..].to_string(),
        frontmatter_len,
        id,
    })
}

pub fn is_editable(note: &VaultNote) -> bool {
    matches!(
        note.linear_status_type.as_deref(),
        Some("backlog") | Some("triage")
    ) && note.promoted_to.is_none()
}

pub fn content_hash(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn issue_view(note: VaultNote, project_dir: &str, text: &str) -> VaultIssueView {
    VaultIssueView {
        id: note.id,
        title: note.title,
        project_dir: project_dir.to_string(),
        project: note.project,
        linear_status: note.linear_status,
        linear_status_type: note.linear_status_type,
        linear_priority: note.linear_priority,
        milestone: note.milestone,
        estimate: note.estimate,
        labels: note.labels,
        assignee: note.assignee,
        promoted_to: note.promoted_to,
        hash: content_hash(text),
    }
}

pub fn list_notes(vault_root: &Path) -> Vec<VaultIssueView> {
    list_notes_with(
        vault_root,
        |_, _| true,
        |path| fs::read_to_string(path).ok(),
    )
}

/// `accept` sees the project folder and the issue id before the file is read, so a note that is
/// refused is never opened. Each file is opened through a no-follow walk from `vault_root`, which
/// must be canonical, so a folder swapped for a link after the caller vetted it is skipped.
pub fn list_notes_no_follow(
    vault_root: &Path,
    accept: impl Fn(&str, &str) -> bool,
) -> Vec<VaultIssueView> {
    list_notes_with(vault_root, accept, |path| {
        crate::fs_guard::read_to_string_without_symlinks(path).ok()
    })
}

fn list_notes_with(
    vault_root: &Path,
    accept: impl Fn(&str, &str) -> bool,
    read: impl Fn(&Path) -> Option<String>,
) -> Vec<VaultIssueView> {
    let Ok(projects) = fs::read_dir(vault_root.join("Projects")) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for project in projects.flatten() {
        let Some(project_dir) = project.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let Ok(files) = fs::read_dir(project.path().join("Linear")) else {
            continue;
        };
        for file in files.flatten() {
            let path = file.path();
            let Some(stem) = path
                .file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| n.strip_suffix(".md"))
                .filter(|s| is_issue_id(s))
            else {
                continue;
            };
            if !accept(&project_dir, stem) {
                continue;
            }
            let Some(text) = read(&path) else {
                continue;
            };
            let Some(note) = parse_note(&text) else {
                continue;
            };
            if note.id != stem {
                continue;
            }
            out.push(issue_view(note, &project_dir, &text));
        }
    }
    out
}

fn valid_project_dir(dir: &str) -> bool {
    !dir.is_empty() && dir != "." && !dir.contains(['/', '\\']) && !dir.contains("..")
}

pub fn resolve_note_path(vault_root: &Path, project_dir: &str, id: &str) -> Result<PathBuf> {
    if !valid_project_dir(project_dir) || !is_issue_id(id) {
        bail!("Invalid note reference.");
    }
    let candidate = vault_root
        .join("Projects")
        .join(project_dir)
        .join("Linear")
        .join(format!("{id}.md"));
    let canon = fs::canonicalize(&candidate).map_err(|_| anyhow!("Note not found."))?;
    let projects =
        fs::canonicalize(vault_root.join("Projects")).map_err(|_| anyhow!("Note not found."))?;
    if !canon.starts_with(&projects) || !is_note_shaped(&canon) {
        bail!("Invalid note reference.");
    }
    Ok(canon)
}

/// A folder or file that is a link to somewhere else in the vault resolves to a path without
/// this shape, which the containment check alone would accept.
pub(crate) fn is_note_shaped(canon: &Path) -> bool {
    let in_linear_folder = canon
        .parent()
        .and_then(|p| p.file_name())
        .is_some_and(|n| n == "Linear");
    let named_like_issue = canon
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.strip_suffix(".md"))
        .is_some_and(is_issue_id);
    in_linear_folder && named_like_issue
}

fn read_text(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            anyhow!("Note not found.")
        } else {
            anyhow!("Could not read the note: {e}")
        }
    })
}

pub fn read_note(vault_root: &Path, project_dir: &str, id: &str) -> Result<VaultNoteView> {
    let path = resolve_note_path(vault_root, project_dir, id)?;
    read_note_at(&path, project_dir, id)
}

pub fn read_note_at(path: &Path, project_dir: &str, id: &str) -> Result<VaultNoteView> {
    note_view(read_text(path)?, project_dir, id)
}

/// A link anywhere in `path` is refused as an invalid reference, so a folder swapped after the
/// caller vetted the path never serves a note from outside the vault.
pub fn read_note_at_no_follow(path: &Path, project_dir: &str, id: &str) -> Result<VaultNoteView> {
    let text = crate::fs_guard::read_to_string_without_symlinks(path).map_err(|e| {
        if crate::fs_guard::is_symlink_refusal(&e) {
            anyhow!("Invalid note reference.")
        } else if e.kind() == std::io::ErrorKind::NotFound {
            anyhow!("Note not found.")
        } else {
            anyhow!("Could not read the note: {e}")
        }
    })?;
    note_view(text, project_dir, id)
}

fn note_view(text: String, project_dir: &str, id: &str) -> Result<VaultNoteView> {
    let note = parse_note(&text).ok_or_else(|| anyhow!("Note not found."))?;
    if note.id != id {
        bail!("Note not found.");
    }
    let editable = is_editable(&note);
    let body = note.body.clone();
    Ok(VaultNoteView {
        issue: issue_view(note, project_dir, &text),
        body,
        editable,
    })
}

pub fn write_body(
    vault_root: &Path,
    project_dir: &str,
    id: &str,
    new_body: &str,
    expected_hash: &str,
) -> Result<()> {
    let path = resolve_note_path(vault_root, project_dir, id)?;
    write_body_with(&path, id, new_body, expected_hash, |path, next| {
        write_atomic(path, next)
    })
}

pub fn write_body_with(
    path: &Path,
    id: &str,
    new_body: &str,
    expected_hash: &str,
    write: impl FnOnce(&Path, String) -> Result<()>,
) -> Result<()> {
    let text = read_text(path)?;
    if content_hash(&text) != expected_hash {
        bail!(CHANGED_ON_DISK);
    }
    let note = parse_note(&text)
        .filter(|n| n.id == id && is_editable(n))
        .ok_or_else(|| anyhow!(READ_ONLY))?;
    let mut next = String::with_capacity(note.frontmatter_len + new_body.len());
    next.push_str(&text[..note.frontmatter_len]);
    next.push_str(new_body);
    write(path, next)
}

pub fn refuse_if_live(id: &str, live_identifiers: &HashSet<String>) -> Result<()> {
    if live_identifiers.contains(id) {
        bail!(LIVE_ISSUE);
    }
    Ok(())
}
