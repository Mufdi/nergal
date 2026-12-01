//! Locate the rollout JSONL Codex writes for a session.
//!
//! Codex lays rollouts out as `~/.codex/sessions/<yyyy>/<mm>/<dd>/rollout-<timestamp>-<thread id>.jsonl`
//! and writes the file, with its `session_meta` first line, when the first turn
//! starts. Selection is pure over `(path, mtime, first line)` tuples so the
//! rules are testable without a filesystem; [`load_candidates`] feeds it from
//! disk.

use std::collections::HashSet;
use std::io::BufRead;
use std::path::{Path, PathBuf};

use crate::platform_proc::HeldFiles;

/// How far before the spawn a fresh thread's creation time may sit.
const SPAWN_SKEW_SECS: u64 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RolloutTarget {
    Fresh { cwd: PathBuf, spawned_at: u64 },
    ById { thread_id: String },
    Modified { cwd: PathBuf, spawned_at: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionMetaInfo {
    pub id: String,
    pub cwd: String,
    pub created_at_secs: Option<u64>,
    pub is_root: bool,
}

pub fn read_first_line(path: &Path) -> Option<String> {
    let file = std::fs::File::open(path).ok()?;
    let mut line = String::new();
    let n = std::io::BufReader::new(file).read_line(&mut line).ok()?;
    if n == 0 {
        return None;
    }
    Some(line.trim_end_matches(['\n', '\r']).to_string())
}

pub fn parse_session_meta(line: &str) -> Option<SessionMetaInfo> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    if v.get("type")?.as_str()? != "session_meta" {
        return None;
    }
    let payload = v.get("payload")?;
    Some(SessionMetaInfo {
        id: payload.get("id")?.as_str()?.to_string(),
        cwd: payload
            .get("cwd")
            .and_then(|c| c.as_str())
            .unwrap_or_default()
            .to_string(),
        created_at_secs: payload
            .get("timestamp")
            .and_then(|t| t.as_str())
            .and_then(parse_utc_timestamp_secs),
        is_root: is_root_thread(payload),
    })
}

/// Subagent, review, compact and guardian threads may carry no `parent_thread_id` but mark
/// themselves with an object `source` or a non-`user` `thread_source`.
fn is_root_thread(payload: &serde_json::Value) -> bool {
    payload
        .get("parent_thread_id")
        .is_none_or(serde_json::Value::is_null)
        && payload
            .get("source")
            .is_none_or(serde_json::Value::is_string)
        && payload
            .get("thread_source")
            .is_none_or(|s| s.as_str() == Some("user"))
}

/// `YYYY-MM-DDTHH:MM:SS[.fff]Z` to epoch seconds. The suffix must be `Z`:
/// a timestamp without an offset is not UTC.
pub fn parse_utc_timestamp_secs(s: &str) -> Option<u64> {
    let body = s.strip_suffix('Z')?;
    let (date, time) = body.split_once('T')?;
    let mut d = date.split('-');
    let year: i64 = d.next()?.parse().ok()?;
    let month: u32 = d.next()?.parse().ok()?;
    let day: u32 = d.next()?.parse().ok()?;
    if d.next().is_some() || !(1..=12).contains(&month) {
        return None;
    }
    let time = time.split_once('.').map_or(time, |(whole, _)| whole);
    let mut t = time.split(':');
    let hour: u64 = t.next()?.parse().ok()?;
    let minute: u64 = t.next()?.parse().ok()?;
    let second: u64 = t.next()?.parse().ok()?;
    if t.next().is_some() || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    if day == 0 || day > days_in_month(year, month) {
        return None;
    }
    let days = u64::try_from(days_from_civil(year, month, day)).ok()?;
    Some(days * 86_400 + hour * 3600 + minute * 60 + second)
}

fn days_in_month(year: i64, month: u32) -> u32 {
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = i64::from((month + 9) % 12);
    let doy = (153 * mp + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn is_held(path: &Path, held: &[PathBuf]) -> bool {
    held.iter().any(|h| h == path)
        || std::fs::canonicalize(path).is_ok_and(|canonical| held.contains(&canonical))
}

/// Selection repeats about five times a second while a launch waits for its rollout, so only
/// the first sighting of a path is worth an info line.
fn log_not_held(path: &Path) {
    static SEEN: std::sync::Mutex<Option<HashSet<PathBuf>>> = std::sync::Mutex::new(None);
    let first = SEEN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get_or_insert_with(HashSet::new)
        .insert(path.to_path_buf());
    if first {
        tracing::info!(path = %path.display(), "codex rollout matches the launch but its process tree does not hold it, so no thread id is bound");
    } else {
        tracing::debug!(path = %path.display(), "codex rollout still not held by the process tree");
    }
}

pub fn select_rollout(
    candidates: &[(PathBuf, u64, String)],
    target: &RolloutTarget,
    taken: &HashSet<String>,
    held: &HeldFiles,
) -> Option<(PathBuf, SessionMetaInfo)> {
    let mut best: Option<(u64, PathBuf, SessionMetaInfo)> = None;
    for (path, mtime, line) in candidates {
        let Some(meta) = parse_session_meta(line) else {
            continue;
        };
        if taken.contains(&meta.id) {
            continue;
        }
        let rank = match target {
            RolloutTarget::ById { thread_id } => {
                if meta.id == *thread_id {
                    return Some((path.clone(), meta));
                }
                continue;
            }
            RolloutTarget::Fresh { cwd, spawned_at } => {
                if !meta.is_root || Path::new(&meta.cwd) != cwd {
                    continue;
                }
                let Some(created) = meta.created_at_secs else {
                    continue;
                };
                if created < spawned_at.saturating_sub(SPAWN_SKEW_SECS) {
                    continue;
                }
                created.abs_diff(*spawned_at)
            }
            RolloutTarget::Modified { cwd, spawned_at } => {
                if !meta.is_root || Path::new(&meta.cwd) != cwd || *mtime < *spawned_at {
                    continue;
                }
                u64::MAX - *mtime
            }
        };
        let allowed = match held {
            HeldFiles::Unsupported => true,
            HeldFiles::Unavailable => false,
            HeldFiles::Held(list) => is_held(path, list),
        };
        if !allowed {
            if matches!(held, HeldFiles::Held(_)) {
                log_not_held(path);
            }
            continue;
        }
        if best.as_ref().is_none_or(|(r, _, _)| rank < *r) {
            best = Some((rank, path.clone(), meta));
        }
    }
    best.map(|(_, path, meta)| (path, meta))
}

/// Drops files by mtime or name before opening any: the sessions tree grows
/// without bound and this runs on every poll.
pub fn load_candidates(root: &Path, target: &RolloutTarget) -> Vec<(PathBuf, u64, String)> {
    let mut files = Vec::new();
    let by_id_suffix = match target {
        RolloutTarget::ById { thread_id } => Some(format!("-{thread_id}.jsonl")),
        _ => None,
    };
    collect_rollouts(root, by_id_suffix.as_deref(), &mut files);
    files
        .into_iter()
        .filter(|(_, mtime)| match target {
            RolloutTarget::Fresh { spawned_at, .. } => {
                *mtime >= spawned_at.saturating_sub(SPAWN_SKEW_SECS)
            }
            RolloutTarget::Modified { spawned_at, .. } => *mtime >= *spawned_at,
            RolloutTarget::ById { .. } => true,
        })
        .filter_map(|(path, mtime)| read_first_line(&path).map(|line| (path, mtime, line)))
        .collect()
}

/// `name_suffix` skips the `stat` of every file whose name cannot match, which
/// matters because a `ById` poll repeats for as long as the session lives.
fn collect_rollouts(dir: &Path, name_suffix: Option<&str>, out: &mut Vec<(PathBuf, u64)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            collect_rollouts(&path, name_suffix, out);
        } else if file_type.is_file() {
            let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
            let wanted = name.starts_with("rollout-")
                && name.ends_with(".jsonl")
                && name_suffix.is_none_or(|suffix| name.ends_with(suffix));
            if wanted && let Ok(meta) = entry.metadata() {
                let mtime = meta
                    .modified()
                    .ok()
                    .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_secs());
                out.push((path, mtime));
            }
        }
    }
}

#[cfg(test)]
#[path = "rollout_select_tests.rs"]
mod select_tests;

#[cfg(test)]
#[path = "rollout_root_thread_tests.rs"]
mod root_thread_tests;
