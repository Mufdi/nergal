#![allow(dead_code)]
use std::collections::HashMap;
use std::fs::File;
#[cfg(test)]
use std::io::{BufRead, BufReader};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

use serde::Serialize;

use crate::agents::RawCost;
use crate::agents::cost_aggregator::SessionCostTotals;

/// Accumulated token usage from a Claude Code session.
#[derive(Debug, Clone, Default, Serialize)]
pub struct CostSummary {
    pub input_tokens: u64,
    pub output_tokens: u64,
    #[serde(rename = "cache_read")]
    pub cache_read_tokens: u64,
    #[serde(rename = "cache_write")]
    pub cache_write_tokens: u64,
    pub total_usd: f64,
}

impl CostSummary {
    /// Estimate USD cost using Sonnet 4 pricing.
    /// Input: $3/MTok, Output: $15/MTok, Cache read: $0.30/MTok, Cache write: $3.75/MTok.
    pub fn estimated_cost_usd(&self) -> f64 {
        let input = self.input_tokens as f64 * 3.0 / 1_000_000.0;
        let output = self.output_tokens as f64 * 15.0 / 1_000_000.0;
        let cache_read = self.cache_read_tokens as f64 * 0.30 / 1_000_000.0;
        let cache_write = self.cache_write_tokens as f64 * 3.75 / 1_000_000.0;
        input + output + cache_read + cache_write
    }

    /// Compute total_usd from token counts.
    pub fn with_cost(mut self) -> Self {
        self.total_usd = self.estimated_cost_usd();
        self
    }

    /// Format as a short display string.
    pub fn display(&self) -> String {
        if self.total_usd < 0.01 {
            format!("~${:.4}", self.total_usd)
        } else {
            format!("${:.2}", self.total_usd)
        }
    }
}

#[derive(Debug, Clone)]
pub struct TranscriptScan {
    pub cost: CostSummary,
    pub last_effort: Option<String>,
}

/// Parse token usage from all entries in a Claude Code transcript (.jsonl).
pub fn parse_cost_from_transcript(path: &Path) -> CostSummary {
    scan_transcript(path).cost
}

/// Top-level `effort` of an assistant record. Other record types can carry the
/// key with a different meaning, so they are excluded.
pub fn assistant_effort_in_line(line: &str) -> Option<String> {
    let entry: serde_json::Value = serde_json::from_str(line).ok()?;
    assistant_effort(&entry)
}

fn assistant_effort(entry: &serde_json::Value) -> Option<String> {
    if entry.get("type").and_then(|v| v.as_str()) != Some("assistant") {
        return None;
    }
    entry
        .get("effort")
        .and_then(|v| v.as_str())
        .map(str::to_string)
}

pub(crate) const SCAN_BLOCK_BYTES: usize = 1 << 20;
pub(crate) const MAX_CACHED_TRANSCRIPTS: usize = 64;

#[derive(Debug, Default)]
struct ScanState {
    offset: u64,
    identity: Option<u64>,
    summary: CostSummary,
    last_effort: Option<String>,
}

struct CacheSlot {
    state: Arc<Mutex<ScanState>>,
    // Lives beside the Arc so choosing an eviction victim never locks an entry
    // that a long scan may be holding.
    touched: u64,
}

fn lock_recovering<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

// An instance, not a bare static, so a test can fill and evict its own cache
// without disturbing scans of other tests sharing the process-wide one.
// Lock order: the map lock is never taken while an entry lock is held, and the
// map lock covers lookup/insert/removal only, never file I/O.
pub(crate) struct ScanCache {
    slots: Mutex<HashMap<PathBuf, CacheSlot>>,
    cap: usize,
    clock: AtomicU64,
}

impl ScanCache {
    pub(crate) fn new(cap: usize) -> Self {
        Self {
            slots: Mutex::new(HashMap::new()),
            cap,
            clock: AtomicU64::new(0),
        }
    }

    fn slot_for(&self, path: &Path) -> Arc<Mutex<ScanState>> {
        let touched = self.clock.fetch_add(1, Ordering::Relaxed);
        let mut map = lock_recovering(&self.slots);
        if let Some(slot) = map.get_mut(path) {
            slot.touched = touched;
            return Arc::clone(&slot.state);
        }
        let state = Arc::new(Mutex::new(ScanState::default()));
        map.insert(
            path.to_path_buf(),
            CacheSlot {
                state: Arc::clone(&state),
                touched,
            },
        );
        if map.len() > self.cap {
            let oldest = map
                .iter()
                .filter(|(key, _)| key.as_path() != path)
                .min_by_key(|(_, slot)| slot.touched)
                .map(|(key, _)| key.clone());
            if let Some(key) = oldest {
                map.remove(&key);
            }
        }
        state
    }

    fn drop_slot(&self, path: &Path) {
        lock_recovering(&self.slots).remove(path);
    }

    pub(crate) fn scan(&self, path: &Path) -> TranscriptScan {
        let slot = self.slot_for(path);
        let scan = {
            let mut state = lock_recovering(&slot);
            let opened = File::open(path).and_then(|file| file.metadata().map(|meta| (file, meta)));
            match opened {
                Ok((mut file, meta)) => {
                    let identity = file_identity(&meta);
                    if meta.len() < state.offset || state.identity != identity {
                        *state = ScanState {
                            identity,
                            ..ScanState::default()
                        };
                    }
                    scan_from(&mut file, &mut state);
                    Some(TranscriptScan {
                        cost: state.summary.clone().with_cost(),
                        last_effort: state.last_effort.clone(),
                    })
                }
                Err(_) => None,
            }
        };
        scan.unwrap_or_else(|| {
            self.drop_slot(path);
            TranscriptScan {
                cost: CostSummary::default(),
                last_effort: None,
            }
        })
    }

    #[cfg(test)]
    pub(crate) fn cached_offset(&self, path: &Path) -> Option<u64> {
        let slot = Arc::clone(&lock_recovering(&self.slots).get(path)?.state);
        let offset = lock_recovering(&slot).offset;
        Some(offset)
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        lock_recovering(&self.slots).len()
    }
}

static SCAN_CACHE: LazyLock<ScanCache> = LazyLock::new(|| ScanCache::new(MAX_CACHED_TRANSCRIPTS));

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// Cheap byte prefilter: only assistant records carry `usage`, and effort
/// rides on `effort`, so skipping other lines never changes the totals.
fn needs_parse(line: &[u8]) -> bool {
    contains(line, b"usage") || contains(line, b"effort")
}

fn apply_entry(state: &mut ScanState, entry: &serde_json::Value) {
    if let Some(effort) = assistant_effort(entry) {
        state.last_effort = Some(effort);
    }

    let Some(usage) = entry.get("message").and_then(|m| m.get("usage")) else {
        return;
    };
    let summary = &mut state.summary;
    if let Some(v) = usage.get("input_tokens").and_then(|v| v.as_u64()) {
        summary.input_tokens += v;
    }
    if let Some(v) = usage.get("output_tokens").and_then(|v| v.as_u64()) {
        summary.output_tokens += v;
    }
    if let Some(v) = usage
        .get("cache_read_input_tokens")
        .and_then(|v| v.as_u64())
    {
        summary.cache_read_tokens += v;
    }
    if let Some(v) = usage
        .get("cache_creation_input_tokens")
        .and_then(|v| v.as_u64())
    {
        summary.cache_write_tokens += v;
    }
}

fn apply_line(state: &mut ScanState, line: &[u8]) {
    if !needs_parse(line) {
        return;
    }
    let Ok(text) = std::str::from_utf8(line) else {
        return;
    };
    let Ok(entry) = serde_json::from_str::<serde_json::Value>(text) else {
        return;
    };
    apply_entry(state, &entry);
}

/// Consumes from `state.offset` to the end of the reader. A read error keeps
/// the state at the end of the last consumed line, so the next call resumes
/// without double counting.
fn scan_from<R: Read + Seek>(reader: &mut R, state: &mut ScanState) {
    if reader.seek(SeekFrom::Start(state.offset)).is_err() {
        return;
    }
    let mut block = vec![0u8; SCAN_BLOCK_BYTES];
    // Unconsumed bytes starting at file offset `state.offset`; a line longer
    // than a block grows it until its newline arrives.
    let mut carry: Vec<u8> = Vec::new();
    loop {
        let read = match reader.read(&mut block) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return,
        };
        let Some(last_newline) = block[..read].iter().rposition(|b| *b == b'\n') else {
            carry.extend_from_slice(&block[..read]);
            continue;
        };
        let consumed = carry.len() + last_newline + 1;
        carry.extend_from_slice(&block[..read]);
        for line in carry[..consumed - 1].split(|b| *b == b'\n') {
            apply_line(state, line);
        }
        carry.drain(..consumed);
        state.offset += consumed as u64;
    }

    // A full read counts a final record that has no newline yet. Consume it
    // only when it is a complete JSON object, so a half-written line is reread
    // once its remainder arrives.
    if !carry.is_empty()
        && needs_parse(&carry)
        && let Ok(text) = std::str::from_utf8(&carry)
        && let Ok(entry) = serde_json::from_str::<serde_json::Value>(text)
        && entry.is_object()
    {
        apply_entry(state, &entry);
        state.offset += carry.len() as u64;
    }
}

#[cfg(unix)]
fn file_identity(meta: &std::fs::Metadata) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    Some(meta.ino())
}

#[cfg(not(unix))]
fn file_identity(_meta: &std::fs::Metadata) -> Option<u64> {
    None
}

pub fn scan_transcript(path: &Path) -> TranscriptScan {
    SCAN_CACHE.scan(path)
}

#[cfg(test)]
fn cached_offset(path: &Path) -> Option<u64> {
    SCAN_CACHE.cached_offset(path)
}

#[cfg(test)]
fn cache_len() -> usize {
    SCAN_CACHE.len()
}

/// Parse a single transcript JSONL line into a [`RawCost`].
///
/// Returns `None` for lines without a `message.usage` payload (most lines —
/// only assistant messages with API usage carry tokens). The caller (typically
/// the runtime feeding a [`crate::agents::cost_aggregator::SessionCostAggregator`])
/// owns running totals.
pub fn parse_cost_line(line: &str) -> Option<RawCost> {
    let entry: serde_json::Value = serde_json::from_str(line).ok()?;
    let usage = entry.get("message").and_then(|m| m.get("usage"))?;
    Some(RawCost {
        model_id: entry
            .pointer("/message/model")
            .and_then(|v| v.as_str())
            .map(str::to_string),
        input_tokens: usage
            .get("input_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        output_tokens: usage
            .get("output_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        cache_read_tokens: usage
            .get("cache_read_input_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        cache_write_tokens: usage
            .get("cache_creation_input_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
    })
}

/// Sonnet 4 USD pricing bridge — kept private to the CC adapter so the
/// status bar's USD figure does not regress while the agent-agnostic
/// `pricing` module is in flight. Mirrors [`CostSummary::estimated_cost_usd`]
/// over the running totals shape so the call site in the status bar can
/// stay simple.
pub(crate) fn legacy_usd_for_sonnet4(t: &SessionCostTotals) -> f64 {
    const INPUT: f64 = 3.0 / 1_000_000.0;
    const OUTPUT: f64 = 15.0 / 1_000_000.0;
    const CACHE_READ: f64 = 0.30 / 1_000_000.0;
    const CACHE_WRITE: f64 = 3.75 / 1_000_000.0;
    (t.input_tokens as f64) * INPUT
        + (t.output_tokens as f64) * OUTPUT
        + (t.cache_read_tokens as f64) * CACHE_READ
        + (t.cache_write_tokens as f64) * CACHE_WRITE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_cost_line_extracts_usage_and_model() {
        let line = r#"{"message":{"model":"claude-sonnet-4","usage":{"input_tokens":120,"output_tokens":42,"cache_read_input_tokens":15,"cache_creation_input_tokens":8}}}"#;
        let raw = parse_cost_line(line).unwrap();
        assert_eq!(raw.model_id.as_deref(), Some("claude-sonnet-4"));
        assert_eq!(raw.input_tokens, 120);
        assert_eq!(raw.output_tokens, 42);
        assert_eq!(raw.cache_read_tokens, 15);
        assert_eq!(raw.cache_write_tokens, 8);
    }

    #[test]
    fn parse_cost_line_returns_none_when_no_usage() {
        let line = r#"{"message":{"role":"user","content":"hello"}}"#;
        assert!(parse_cost_line(line).is_none());
    }

    #[test]
    fn parse_cost_line_returns_none_for_invalid_json() {
        assert!(parse_cost_line("not json").is_none());
    }

    #[test]
    fn legacy_usd_for_sonnet4_matches_existing_pricing() {
        let totals = SessionCostTotals {
            input_tokens: 1_000_000,
            output_tokens: 1_000_000,
            cache_read_tokens: 1_000_000,
            cache_write_tokens: 1_000_000,
            messages_counted: 0,
            last_model_id: None,
        };
        let usd = legacy_usd_for_sonnet4(&totals);
        // 3 + 15 + 0.30 + 3.75 = 22.05 USD per million across all four buckets
        assert!((usd - 22.05).abs() < 1e-9);
    }

    #[test]
    fn assistant_effort_in_line_reads_top_level_effort() {
        let line = r#"{"type":"assistant","effort":"high","message":{"role":"assistant"}}"#;
        assert_eq!(assistant_effort_in_line(line).as_deref(), Some("high"));
    }

    #[test]
    fn assistant_effort_in_line_ignores_user_records() {
        let line = r#"{"type":"user","effort":"high","message":{"role":"user"}}"#;
        assert_eq!(assistant_effort_in_line(line), None);
    }

    #[test]
    fn assistant_effort_in_line_none_without_effort() {
        let line = r#"{"type":"assistant","message":{"role":"assistant"}}"#;
        assert_eq!(assistant_effort_in_line(line), None);
    }

    #[test]
    fn assistant_effort_in_line_none_for_non_string_effort() {
        let line = r#"{"type":"assistant","effort":{"level":"high"}}"#;
        assert_eq!(assistant_effort_in_line(line), None);
        let line = r#"{"type":"assistant","effort":3}"#;
        assert_eq!(assistant_effort_in_line(line), None);
    }

    #[test]
    fn assistant_effort_in_line_none_for_invalid_json() {
        assert_eq!(assistant_effort_in_line("not json"), None);
    }

    #[test]
    fn assistant_effort_in_line_ignores_effort_nested_in_message() {
        let line = r#"{"type":"assistant","message":{"effort":"high"}}"#;
        assert_eq!(assistant_effort_in_line(line), None);
    }

    fn write_transcript(lines: &[&str]) -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("transcript.jsonl");
        std::fs::write(&path, lines.join("\n")).unwrap();
        (dir, path)
    }

    const USAGE_LINE: &str = r#"{"type":"assistant","effort":"high","message":{"usage":{"input_tokens":100,"output_tokens":50,"cache_read_input_tokens":10,"cache_creation_input_tokens":5}}}"#;

    #[test]
    fn scan_transcript_last_assistant_effort_wins() {
        let (_dir, path) = write_transcript(&[
            r#"{"type":"assistant","effort":"high"}"#,
            r#"{"type":"assistant","effort":"medium"}"#,
            r#"{"type":"user","message":{"role":"user"}}"#,
        ]);
        assert_eq!(
            scan_transcript(&path).last_effort.as_deref(),
            Some("medium")
        );
    }

    #[test]
    fn scan_transcript_none_for_transcript_without_effort() {
        let (_dir, path) = write_transcript(&[
            r#"{"type":"assistant","message":{"role":"assistant"}}"#,
            r#"{"type":"user","message":{"role":"user"}}"#,
        ]);
        assert_eq!(scan_transcript(&path).last_effort, None);
    }

    #[test]
    fn scan_transcript_skips_malformed_trailing_line() {
        let (_dir, path) =
            write_transcript(&[r#"{"type":"assistant","effort":"low"}"#, "{not valid json"]);
        assert_eq!(scan_transcript(&path).last_effort.as_deref(), Some("low"));
    }

    #[test]
    fn scan_transcript_ignores_effort_on_user_records() {
        let (_dir, path) = write_transcript(&[
            r#"{"type":"assistant","effort":"low"}"#,
            r#"{"type":"user","effort":"xhigh"}"#,
        ]);
        assert_eq!(scan_transcript(&path).last_effort.as_deref(), Some("low"));
    }

    #[test]
    fn scan_transcript_cost_equals_parse_cost_from_transcript() {
        let (_dir, path) = write_transcript(&[
            USAGE_LINE,
            "garbage",
            r#"{"type":"assistant","effort":"low","message":{"usage":{"input_tokens":7,"output_tokens":3}}}"#,
        ]);
        let scan = scan_transcript(&path);
        let expected = parse_cost_from_transcript(&path);
        assert_eq!(scan.cost.input_tokens, expected.input_tokens);
        assert_eq!(scan.cost.output_tokens, expected.output_tokens);
        assert_eq!(scan.cost.cache_read_tokens, expected.cache_read_tokens);
        assert_eq!(scan.cost.cache_write_tokens, expected.cache_write_tokens);
        assert!((scan.cost.total_usd - expected.total_usd).abs() < 1e-12);
        assert_eq!(scan.cost.input_tokens, 107);
        assert_eq!(scan.last_effort.as_deref(), Some("low"));
    }

    #[test]
    fn scan_transcript_missing_file_yields_default_cost_and_no_effort() {
        let dir = tempfile::tempdir().unwrap();
        let scan = scan_transcript(&dir.path().join("absent.jsonl"));
        assert_eq!(scan.cost.input_tokens, 0);
        assert_eq!(scan.cost.total_usd, 0.0);
        assert_eq!(scan.last_effort, None);
    }
}

#[cfg(test)]
#[path = "cost_scan_tests.rs"]
mod scan_tests;
