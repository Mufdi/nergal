//! Tail of Codex's rollout JSONL → status-bar telemetry.
//!
//! Codex writes `~/.codex/sessions/<yyyy>/<mm>/<dd>/rollout-<uuid>.jsonl` while
//! a session runs. Unlike the speculative shape the legacy transcript parser
//! assumed, the real records are `{timestamp, type, payload}` envelopes where
//! `type` is one of `session_meta | turn_context | event_msg | response_item`.
//! The status bar reads `turn_context.payload.model`/`.effort` (model name +
//! effort cell) and `event_msg` with `payload.type == "token_count"`:
//! `info.last_token_usage.total_tokens` over `model_context_window`, with
//! Codex's own baseline, gives the context-window percentage, and the
//! `rate_limits` windows fill the 5h and 7d cells by `window_minutes`. Tool
//! calls/activities already arrive via Codex's shared hook socket, so this tail
//! emits only [`HookEvent::AgentStatus`].

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use notify::Watcher;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use super::rollout_resolver::{RolloutTarget, load_candidates, select_rollout};
use crate::agents::{EventSink, SessionProbe};
use crate::hooks::events::HookEvent;
use crate::platform_proc::HeldFiles;

/// Handle to a running rollout tail. Drop to cancel.
pub struct RolloutTailHandle {
    cancel: Option<oneshot::Sender<()>>,
    join: Option<JoinHandle<()>>,
}

impl RolloutTailHandle {
    pub async fn cancel(mut self) {
        if let Some(tx) = self.cancel.take() {
            let _ = tx.send(());
        }
        if let Some(h) = self.join.take() {
            let _ = tokio::time::timeout(std::time::Duration::from_secs(2), h).await;
        }
    }
}

impl Drop for RolloutTailHandle {
    fn drop(&mut self) {
        if let Some(tx) = self.cancel.take() {
            let _ = tx.send(());
        }
        if let Some(h) = self.join.take() {
            h.abort();
        }
    }
}

// Mirrors Codex's `BASELINE_TOKENS` so the percentage matches the Codex TUI.
const CONTEXT_BASELINE_TOKENS: u64 = 12_000;
const FIVE_HOUR_MINUTES: u64 = 300;
const WEEK_MINUTES: u64 = 10_080;

#[derive(Clone, Copy)]
struct RateCell {
    pct: f64,
    resets_at: Option<u64>,
}

fn is_approx_window(minutes: u64, target: u64) -> bool {
    minutes.abs_diff(target) * 20 <= target
}

/// Accumulates fields across rollout records (model lands in `turn_context`,
/// tokens in `token_count`) and renders a full [`HookEvent::AgentStatus`].
struct StatusAcc {
    session_id: String,
    started_at: u64,
    model: Option<String>,
    effort: Option<String>,
    context_window: Option<u64>,
    last_tokens: Option<u64>,
    rate_5h: Option<RateCell>,
    rate_7d: Option<RateCell>,
}

impl StatusAcc {
    fn new(session_id: String, started_at: u64) -> Self {
        Self {
            session_id,
            started_at,
            model: None,
            effort: None,
            context_window: None,
            last_tokens: None,
            rate_5h: None,
            rate_7d: None,
        }
    }

    /// Fold one rollout line into the accumulator. Returns an updated status
    /// event when the line carried something the status bar renders. `now` is
    /// epoch seconds, used to drop rate windows that already reset.
    fn ingest(&mut self, line: &str, now: u64) -> Option<HookEvent> {
        let v: serde_json::Value = serde_json::from_str(line).ok()?;
        let payload = v.get("payload")?;
        match v.get("type").and_then(|t| t.as_str())? {
            "turn_context" => {
                if let Some(m) = payload.get("model").and_then(|m| m.as_str()) {
                    self.model = Some(m.to_string());
                }
                // `effort` is often null on Codex; only overwrite with a real value.
                if let Some(e) = payload.get("effort").and_then(|e| e.as_str()) {
                    self.effort = Some(e.to_string());
                }
                Some(self.status())
            }
            "event_msg" if payload.get("type").and_then(|t| t.as_str()) == Some("token_count") => {
                if let Some(info) = payload.get("info").filter(|i| i.is_object()) {
                    if let Some(w) = info.get("model_context_window").and_then(|w| w.as_u64()) {
                        self.context_window = Some(w);
                    }
                    if let Some(t) = info
                        .get("last_token_usage")
                        .and_then(|u| u.get("total_tokens"))
                        .and_then(|t| t.as_u64())
                    {
                        self.last_tokens = Some(t);
                    }
                }
                self.ingest_rate_limits(payload.get("rate_limits"), now);
                Some(self.status())
            }
            _ => None,
        }
    }

    fn ingest_rate_limits(&mut self, rate_limits: Option<&serde_json::Value>, now: u64) {
        let Some(rl) = rate_limits.filter(|r| r.is_object()) else {
            self.rate_5h = None;
            self.rate_7d = None;
            return;
        };
        let is_codex = match rl.get("limit_id").and_then(|l| l.as_str()) {
            Some(id) => id.eq_ignore_ascii_case("codex"),
            None => true,
        };
        if !is_codex {
            return;
        }
        self.rate_5h = None;
        self.rate_7d = None;
        for key in ["primary", "secondary"] {
            let Some(w) = rl.get(key).filter(|w| w.is_object()) else {
                continue;
            };
            let (Some(pct), Some(minutes)) = (
                w.get("used_percent").and_then(|p| p.as_f64()),
                w.get("window_minutes").and_then(|m| m.as_u64()),
            ) else {
                continue;
            };
            let resets_at = w.get("resets_at").and_then(|r| r.as_u64());
            if resets_at.is_some_and(|r| r <= now) {
                continue;
            }
            let cell = RateCell {
                pct: pct.clamp(0.0, 100.0),
                resets_at,
            };
            if is_approx_window(minutes, FIVE_HOUR_MINUTES) {
                self.rate_5h = Some(cell);
            } else if is_approx_window(minutes, WEEK_MINUTES) {
                self.rate_7d = Some(cell);
            }
        }
    }

    fn status(&self) -> HookEvent {
        let context_used_pct = match (self.last_tokens, self.context_window) {
            (Some(l), Some(w)) if w > CONTEXT_BASELINE_TOKENS => {
                let used = l.saturating_sub(CONTEXT_BASELINE_TOKENS) as f64;
                let span = (w - CONTEXT_BASELINE_TOKENS) as f64;
                Some((used / span * 100.0).clamp(0.0, 100.0))
            }
            _ => None,
        };
        HookEvent::AgentStatus {
            session_id: self.session_id.clone(),
            agent_id: Some("codex".into()),
            model_id: self.model.clone(),
            model_name: self.model.clone(),
            session_started_at: Some(self.started_at),
            context_used_pct,
            context_window_size: self.context_window,
            rate_5h_pct: self.rate_5h.map(|c| c.pct),
            rate_5h_resets_at: self.rate_5h.and_then(|c| c.resets_at),
            rate_7d_pct: self.rate_7d.map(|c| c.pct),
            rate_7d_resets_at: self.rate_7d.and_then(|c| c.resets_at),
            effort_level: self.effort.clone(),
            prompt_cache: None,
            github_pr: None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PollSchedule {
    pub fast: Duration,
    pub fast_for: Duration,
    pub slow: Duration,
}

impl PollSchedule {
    pub const PRODUCTION: Self = Self {
        fast: Duration::from_millis(200),
        fast_for: Duration::from_secs(20),
        slow: Duration::from_secs(2),
    };
}

pub type TakenIds = Arc<dyn Fn() -> HashSet<String> + Send + Sync>;

/// Codex writes the rollout with the first turn, so resolution keeps polling
/// until the file appears, `probe` says the PTY is gone, or the tail is
/// cancelled.
#[allow(clippy::too_many_arguments)]
pub fn start_rollout_tail(
    sessions_root: PathBuf,
    target: RolloutTarget,
    session_id: String,
    started_at: u64,
    sink: EventSink,
    taken_ids: TakenIds,
    probe: Option<Arc<dyn SessionProbe>>,
    schedule: PollSchedule,
) -> RolloutTailHandle {
    let (cancel_tx, mut cancel_rx) = oneshot::channel::<()>();

    let join = tokio::spawn(async move {
        let resolve = async {
            let began = Instant::now();
            loop {
                if probe.as_ref().is_some_and(|p| !p.is_live(&session_id)) {
                    return None;
                }
                let attempt = {
                    let root = sessions_root.clone();
                    let target = target.clone();
                    let taken = taken_ids();
                    let held = probe.clone();
                    let sid = session_id.clone();
                    tokio::task::spawn_blocking(move || {
                        let held = held.map_or(HeldFiles::Unsupported, |p| p.held_files(&sid));
                        let candidates = load_candidates(&root, &target);
                        select_rollout(&candidates, &target, &taken, &held)
                    })
                    .await
                };
                if let Ok(Some(found)) = attempt {
                    return Some(found);
                }
                let wait = if began.elapsed() < schedule.fast_for {
                    schedule.fast
                } else {
                    schedule.slow
                };
                tokio::time::sleep(wait).await;
            }
        };
        let (path, meta) = tokio::select! {
            _ = &mut cancel_rx => return,
            r = resolve => match r {
                Some(found) => {
                    tracing::info!(path = %found.0.display(), "codex rollout tail attached");
                    found
                }
                None => return,
            },
        };
        let _ = sink.send(HookEvent::AgentThreadId {
            session_id: session_id.clone(),
            thread_id: meta.id,
        });
        let mut file = match tokio::fs::OpenOptions::new().read(true).open(&path).await {
            Ok(f) => f,
            Err(e) => {
                tracing::error!(path = %path.display(), error = %e, "codex rollout open failed");
                return;
            }
        };

        let mut acc = StatusAcc::new(session_id, started_at);
        let mut offset: u64 = 0;
        offset = read_appended(&mut file, offset, &mut acc, &sink).await;

        let (notify_tx, mut notify_rx) = tokio::sync::mpsc::unbounded_channel::<()>();
        let mut watcher =
            match notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
                if let Ok(ev) = res
                    && matches!(ev.kind, notify::EventKind::Modify(_))
                {
                    let _ = notify_tx.send(());
                }
            }) {
                Ok(w) => w,
                Err(e) => {
                    tracing::error!(error = %e, "codex rollout watcher creation failed");
                    return;
                }
            };
        if let Err(e) = watcher.watch(&path, notify::RecursiveMode::NonRecursive) {
            tracing::error!(error = %e, path = %path.display(), "codex rollout watch failed");
            return;
        }

        let mut liveness = tokio::time::interval(schedule.slow);
        loop {
            tokio::select! {
                _ = &mut cancel_rx => break,
                Some(_) = notify_rx.recv() => {
                    offset = read_appended(&mut file, offset, &mut acc, &sink).await;
                }
                _ = liveness.tick() => {
                    if probe.as_ref().is_some_and(|p| !p.is_live(&acc.session_id)) {
                        break;
                    }
                }
            }
        }
    });

    RolloutTailHandle {
        cancel: Some(cancel_tx),
        join: Some(join),
    }
}

/// Seek to `offset`, drain to EOF, fold each line into `acc`, forward any
/// emitted status to `sink`. Returns the new offset.
///
/// The offset advances only past the last `\n` in the read: a modify event
/// can fire mid-write, so a trailing partial line is left unconsumed and
/// re-read whole on the next event, instead of being dropped (and corrupting
/// the following read, since the offset would otherwise already be past its
/// bytes).
async fn read_appended(
    file: &mut tokio::fs::File,
    offset: u64,
    acc: &mut StatusAcc,
    sink: &EventSink,
) -> u64 {
    if file.seek(std::io::SeekFrom::Start(offset)).await.is_err() {
        return offset;
    }
    let mut buf = Vec::new();
    if file.read_to_end(&mut buf).await.is_err() {
        return offset;
    }
    let Some(last_newline) = buf.iter().rposition(|&b| b == b'\n') else {
        return offset;
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let complete = &buf[..=last_newline];
    let new_offset = offset + complete.len() as u64;
    for line in complete.split(|&b| b == b'\n') {
        let Ok(line) = std::str::from_utf8(line) else {
            tracing::warn!("codex rollout line was not valid utf-8; skipping");
            continue;
        };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(ev) = acc.ingest(line, now)
            && sink.send(ev).is_err()
        {
            return new_offset;
        }
    }
    new_offset
}

#[cfg(test)]
#[path = "rollout_tail_status_tests.rs"]
mod status_tests;

#[cfg(test)]
#[path = "rollout_tail_review_tests.rs"]
mod review_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncWriteExt;

    fn acc() -> StatusAcc {
        StatusAcc::new("sess-1".into(), 1000)
    }

    async fn append(path: &std::path::Path, bytes: &[u8]) {
        let mut f = tokio::fs::OpenOptions::new()
            .append(true)
            .open(path)
            .await
            .unwrap();
        f.write_all(bytes).await.unwrap();
        f.flush().await.unwrap();
    }

    #[tokio::test]
    async fn half_line_holds_offset_until_completed() {
        let tmp = tempfile::NamedTempFile::new().unwrap();
        let path = tmp.path().to_path_buf();
        tokio::fs::write(
            &path,
            b"{\"type\":\"turn_context\",\"payload\":{\"model\":\"gpt-5.5\"}}\n",
        )
        .await
        .unwrap();

        let mut file = tokio::fs::OpenOptions::new()
            .read(true)
            .open(&path)
            .await
            .unwrap();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let mut a = acc();

        let offset = read_appended(&mut file, 0, &mut a, &tx).await;
        assert!(rx.try_recv().is_ok(), "the whole first line must emit");
        assert!(rx.try_recv().is_err());

        append(
            &path,
            br#"{"type":"turn_context","payload":{"model":"gpt-6"#,
        )
        .await;
        let offset_after_partial = read_appended(&mut file, offset, &mut a, &tx).await;
        assert_eq!(
            offset_after_partial, offset,
            "a partial line must not advance the offset"
        );
        assert!(
            rx.try_recv().is_err(),
            "a partial line must not emit a record"
        );

        append(&path, b"\"}}\n").await;
        let offset_after_complete =
            read_appended(&mut file, offset_after_partial, &mut a, &tx).await;
        assert!(offset_after_complete > offset_after_partial);
        match rx
            .try_recv()
            .expect("completed line must emit exactly once")
        {
            HookEvent::AgentStatus { model_name, .. } => {
                assert_eq!(model_name.as_deref(), Some("gpt-6"));
            }
            other => panic!("expected AgentStatus, got {other:?}"),
        }
        assert!(rx.try_recv().is_err(), "must emit exactly one record");
    }

    #[tokio::test]
    async fn multi_byte_utf8_char_split_across_read_boundary_is_not_lost() {
        let tmp = tempfile::NamedTempFile::new().unwrap();
        let path = tmp.path().to_path_buf();
        tokio::fs::write(&path, b"").await.unwrap();

        let mut file = tokio::fs::OpenOptions::new()
            .read(true)
            .open(&path)
            .await
            .unwrap();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let mut a = acc();

        // `😀` (U+1F600) is 4 bytes in UTF-8; split the append mid-character.
        let emoji = "😀".as_bytes();
        assert_eq!(emoji.len(), 4);
        let mut line = br#"{"type":"turn_context","payload":{"model":""#.to_vec();
        line.extend_from_slice(emoji);
        line.extend_from_slice(br#""}}"#);
        line.push(b'\n');

        let split_at = line.len() - 3; // lands inside the 4-byte emoji sequence
        append(&path, &line[..split_at]).await;
        let offset = read_appended(&mut file, 0, &mut a, &tx).await;
        assert_eq!(offset, 0, "no newline yet; nothing should be consumed");
        assert!(rx.try_recv().is_err());

        append(&path, &line[split_at..]).await;
        let offset = read_appended(&mut file, offset, &mut a, &tx).await;
        assert_eq!(offset as usize, line.len());
        match rx
            .try_recv()
            .expect("completed line must emit exactly once")
        {
            HookEvent::AgentStatus { model_name, .. } => {
                assert!(model_name.unwrap().contains('😀'));
            }
            other => panic!("expected AgentStatus, got {other:?}"),
        }
        assert!(rx.try_recv().is_err());
    }

    #[tokio::test]
    async fn whole_lines_appended_at_once_emit_one_record_each() {
        let tmp = tempfile::NamedTempFile::new().unwrap();
        let path = tmp.path().to_path_buf();
        tokio::fs::write(
            &path,
            b"{\"type\":\"turn_context\",\"payload\":{\"model\":\"a\"}}\n\
              {\"type\":\"turn_context\",\"payload\":{\"model\":\"b\"}}\n\
              {\"type\":\"turn_context\",\"payload\":{\"model\":\"c\"}}\n",
        )
        .await
        .unwrap();

        let mut file = tokio::fs::OpenOptions::new()
            .read(true)
            .open(&path)
            .await
            .unwrap();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let mut a = acc();

        let offset = read_appended(&mut file, 0, &mut a, &tx).await;
        let eof = tokio::fs::metadata(&path).await.unwrap().len();
        assert_eq!(offset, eof, "offset must land exactly at EOF");

        let mut models = Vec::new();
        while let Ok(HookEvent::AgentStatus { model_name, .. }) = rx.try_recv() {
            models.push(model_name.unwrap());
        }
        assert_eq!(models, vec!["a", "b", "c"]);
    }

    #[test]
    fn turn_context_sets_model_and_effort() {
        let mut a = acc();
        let line = r#"{"type":"turn_context","payload":{"model":"gpt-5.5","effort":"high"}}"#;
        match a.ingest(line, 1_764_000_000).unwrap() {
            HookEvent::AgentStatus {
                model_name,
                effort_level,
                session_started_at,
                ..
            } => {
                assert_eq!(model_name.as_deref(), Some("gpt-5.5"));
                assert_eq!(effort_level.as_deref(), Some("high"));
                assert_eq!(session_started_at, Some(1000));
            }
            other => panic!("expected AgentStatus, got {other:?}"),
        }
    }

    #[test]
    fn token_count_computes_context_pct() {
        let mut a = acc();
        let line = r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":500000},"last_token_usage":{"total_tokens":37000},"model_context_window":112000}}}"#;
        match a.ingest(line, 1_764_000_000).unwrap() {
            HookEvent::AgentStatus {
                context_used_pct,
                context_window_size,
                ..
            } => {
                assert_eq!(context_window_size, Some(112000));
                assert_eq!(context_used_pct, Some(25.0));
            }
            other => panic!("expected AgentStatus, got {other:?}"),
        }
    }

    #[test]
    fn model_persists_across_lines() {
        let mut a = acc();
        a.ingest(
            r#"{"type":"turn_context","payload":{"model":"gpt-5.5"}}"#,
            1_764_000_000,
        );
        let ev = a
            .ingest(r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":500000},"last_token_usage":{"total_tokens":62000},"model_context_window":112000}}}"#, 1_764_000_000)
            .unwrap();
        match ev {
            HookEvent::AgentStatus {
                model_name,
                context_used_pct,
                ..
            } => {
                assert_eq!(model_name.as_deref(), Some("gpt-5.5"));
                assert_eq!(context_used_pct, Some(50.0));
            }
            other => panic!("expected AgentStatus, got {other:?}"),
        }
    }

    #[test]
    fn unrelated_records_yield_nothing() {
        let mut a = acc();
        assert!(
            a.ingest(
                r#"{"type":"session_meta","payload":{"id":"x"}}"#,
                1_764_000_000
            )
            .is_none()
        );
        assert!(
            a.ingest(r#"{"type":"response_item","payload":{}}"#, 1_764_000_000)
                .is_none()
        );
        assert!(a.ingest("garbage", 1_764_000_000).is_none());
    }
}

#[cfg(test)]
#[path = "rollout_tail_resolve_tests.rs"]
mod resolve_tests;

#[cfg(test)]
#[path = "rollout_tail_liveness_tests.rs"]
mod liveness_tests;
