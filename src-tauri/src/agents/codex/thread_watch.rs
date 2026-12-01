//! Detects when a Codex session works in a thread other than its own, or outside its worktree.
//!
//! Codex never changes its process directory and keeps the rollout of every thread it writes open,
//! so the newest-written root rollout among the files the session's process tree holds is the
//! thread doing the work, and its last `turn_context.cwd` is where the work happens.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::rollout_resolver::{parse_session_meta, read_first_line};
use crate::agents::SessionProbe;
use crate::platform_proc::HeldFiles;

const CHUNK_BYTES: u64 = 256 * 1024;
const MAX_SCAN_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreadState {
    Ok,
    OtherThread,
    OutsideWorktree,
}

impl ThreadState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::OtherThread => "other_thread",
            Self::OutsideWorktree => "outside_worktree",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadCheck {
    pub state: ThreadState,
    pub cwd: Option<PathBuf>,
}

impl ThreadCheck {
    fn ok() -> Self {
        Self {
            state: ThreadState::Ok,
            cwd: None,
        }
    }
}

/// The DB path may pass through a symlink while Codex reports its real cwd.
fn resolved(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

pub fn classify(
    bound: Option<&str>,
    working: Option<(&str, &Path)>,
    session_dir: &Path,
) -> ThreadCheck {
    let (Some(bound), Some((id, cwd))) = (bound, working) else {
        return ThreadCheck::ok();
    };
    if id != bound {
        return ThreadCheck {
            state: ThreadState::OtherThread,
            cwd: None,
        };
    }
    if cwd.as_os_str().is_empty() || resolved(cwd).starts_with(resolved(session_dir)) {
        return ThreadCheck::ok();
    }
    ThreadCheck {
        state: ThreadState::OutsideWorktree,
        cwd: Some(cwd.to_path_buf()),
    }
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn turn_context_cwd(line: &[u8]) -> Option<PathBuf> {
    if !contains(line, b"\"turn_context\"") {
        return None;
    }
    let value: serde_json::Value = serde_json::from_slice(line).ok()?;
    if value.get("type")?.as_str()? != "turn_context" {
        return None;
    }
    let cwd = value.get("payload")?.get("cwd")?.as_str()?;
    (!cwd.is_empty()).then(|| PathBuf::from(cwd))
}

fn scan_back_for_turn_cwd(file: &mut std::fs::File) -> Option<PathBuf> {
    let len = file.metadata().ok()?.len();
    let floor = len.saturating_sub(MAX_SCAN_BYTES);
    let mut pos = len;
    // The unfinished first line of everything read so far, completed by the next chunk back.
    let mut carry: Vec<u8> = Vec::new();
    while pos > floor {
        let start = pos.saturating_sub(CHUNK_BYTES).max(floor);
        let mut buf = vec![0u8; usize::try_from(pos - start).ok()?];
        file.seek(SeekFrom::Start(start)).ok()?;
        file.read_exact(&mut buf).ok()?;
        buf.extend_from_slice(&carry);
        pos = start;
        let mut segments = buf.split(|b| *b == b'\n');
        let head = segments.next().unwrap_or_default();
        let rest: Vec<&[u8]> = segments.collect();
        if let Some(cwd) = rest.iter().rev().find_map(|line| turn_context_cwd(line)) {
            return Some(cwd);
        }
        if pos == 0 {
            return turn_context_cwd(head);
        }
        carry = head.to_vec();
    }
    None
}

/// Last `turn_context.cwd` of a rollout, falling back to the `session_meta` cwd.
pub fn last_turn_cwd(path: &Path) -> Option<PathBuf> {
    if let Ok(mut file) = std::fs::File::open(path)
        && let Some(cwd) = scan_back_for_turn_cwd(&mut file)
    {
        return Some(cwd);
    }
    let meta = parse_session_meta(&read_first_line(path)?)?;
    (!meta.cwd.is_empty()).then(|| PathBuf::from(meta.cwd))
}

fn is_rollout(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with("rollout-") && n.ends_with(".jsonl"))
}

pub fn working_thread(held: &[PathBuf]) -> Option<(String, PathBuf)> {
    let (_, path, id) = held
        .iter()
        .filter(|p| is_rollout(p))
        .filter_map(|p| {
            let meta = parse_session_meta(&read_first_line(p)?)?;
            let mtime = std::fs::metadata(p).and_then(|m| m.modified()).ok()?;
            meta.is_root.then(|| (mtime, p.clone(), meta.id))
        })
        .max_by_key(|(mtime, _, _): &(SystemTime, PathBuf, String)| *mtime)?;
    let cwd = last_turn_cwd(&path).unwrap_or_default();
    Some((id, cwd))
}

pub fn evaluate(held: &HeldFiles, bound: Option<&str>, session_dir: &Path) -> Option<ThreadCheck> {
    match held {
        HeldFiles::Unsupported => Some(ThreadCheck::ok()),
        HeldFiles::Unavailable => None,
        HeldFiles::Held(paths) => {
            let working = working_thread(paths);
            Some(classify(
                bound,
                working
                    .as_ref()
                    .map(|(id, cwd)| (id.as_str(), cwd.as_path())),
                session_dir,
            ))
        }
    }
}

pub fn check(
    session_id: &str,
    probe: &dyn SessionProbe,
    db: &crate::db::SharedDb,
) -> Option<ThreadCheck> {
    let held = probe.held_files(session_id);
    let (bound, session_dir) = {
        let db = db.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let bound = db.find_session(session_id).ok()??.agent_internal_session_id;
        let dir = crate::commands::shared::resolve_session_cwd(&db, session_id).ok()?;
        (bound, dir)
    };
    evaluate(&held, bound.as_deref(), &session_dir)
}
