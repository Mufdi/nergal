use super::*;
use crate::agents::codex::rollout_resolver::RolloutTarget;
use crate::agents::{EventSink, SessionProbe};
use crate::hooks::events::HookEvent;
use crate::platform_proc::HeldFiles;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

const T: u64 = 1_700_000_000; // 2023-11-14T22:13:20Z
const U1: &str = "0199a1b2-0000-7000-8000-000000000001";
const CWD: &str = "/work/proj";

const SCHEDULE: PollSchedule = PollSchedule {
    fast: Duration::from_millis(10),
    fast_for: Duration::from_millis(100),
    slow: Duration::from_millis(50),
};

struct FakeProbe {
    live: AtomicBool,
    held: Mutex<HeldFiles>,
}

impl FakeProbe {
    fn new(held: HeldFiles) -> Arc<Self> {
        Arc::new(Self {
            live: AtomicBool::new(true),
            held: Mutex::new(held),
        })
    }
}

impl SessionProbe for FakeProbe {
    fn is_live(&self, _session: &str) -> bool {
        self.live.load(Ordering::SeqCst)
    }
    fn held_files(&self, _session: &str) -> HeldFiles {
        self.held.lock().unwrap().clone()
    }
}

fn target() -> RolloutTarget {
    RolloutTarget::Fresh {
        cwd: PathBuf::from(CWD),
        spawned_at: T,
    }
}

fn no_taken() -> Arc<dyn Fn() -> HashSet<String> + Send + Sync> {
    Arc::new(HashSet::new)
}

fn start(root: &Path, sink: EventSink, probe: Option<Arc<dyn SessionProbe>>) -> RolloutTailHandle {
    start_rollout_tail(
        root.to_path_buf(),
        target(),
        "sess-1".to_string(),
        T,
        sink,
        no_taken(),
        probe,
        SCHEDULE,
    )
}

fn write_rollout(root: &Path, id: &str) -> PathBuf {
    let dir = root.join("2023").join("11").join("14");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("rollout-2023-11-14T22-13-21-{id}.jsonl"));
    let meta = serde_json::json!({
        "timestamp": "2023-11-14T22:13:21.000Z",
        "type": "session_meta",
        "payload": { "id": id, "cwd": CWD, "timestamp": "2023-11-14T22:13:21.000Z" },
    });
    let turn = serde_json::json!({
        "timestamp": "2023-11-14T22:13:22.000Z",
        "type": "turn_context",
        "payload": { "model": "gpt-5.5" },
    });
    std::fs::write(&path, format!("{meta}\n{turn}\n")).unwrap();
    path
}

async fn collect_for(rx: &mut UnboundedReceiver<HookEvent>, window: Duration) -> Vec<HookEvent> {
    let mut out = Vec::new();
    let deadline = tokio::time::Instant::now() + window;
    while let Ok(Some(ev)) = tokio::time::timeout_at(deadline, rx.recv()).await {
        out.push(ev);
    }
    out
}

fn thread_ids(events: &[HookEvent]) -> Vec<(String, String)> {
    events
        .iter()
        .filter_map(|e| match e {
            HookEvent::AgentThreadId {
                session_id,
                thread_id,
            } => Some((session_id.clone(), thread_id.clone())),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_rollout_that_appears_after_the_fast_window_is_still_attached() {
    let root = tempfile::tempdir().unwrap();
    let (tx, mut rx) = unbounded_channel();
    let _tail = start(root.path(), tx, None);

    tokio::time::sleep(Duration::from_millis(400)).await;
    write_rollout(root.path(), U1);

    let events = collect_for(&mut rx, Duration::from_secs(3)).await;
    assert_eq!(
        thread_ids(&events),
        vec![("sess-1".to_string(), U1.to_string())]
    );
}

#[tokio::test]
async fn the_thread_id_is_reported_once_and_before_any_status() {
    let root = tempfile::tempdir().unwrap();
    let path = write_rollout(root.path(), U1);
    let (tx, mut rx) = unbounded_channel();
    let _tail = start(root.path(), tx, None);

    let first = collect_for(&mut rx, Duration::from_millis(700)).await;
    assert!(
        matches!(first.first(), Some(HookEvent::AgentThreadId { thread_id, .. }) if thread_id == U1),
        "first event must be the thread id, got {first:?}"
    );
    assert!(
        first
            .iter()
            .any(|e| matches!(e, HookEvent::AgentStatus { .. })),
        "the status of the existing turn still flows"
    );

    let mut more = std::fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .unwrap();
    use std::io::Write;
    writeln!(
        more,
        r#"{{"timestamp":"x","type":"turn_context","payload":{{"model":"gpt-6"}}}}"#
    )
    .unwrap();
    let later = collect_for(&mut rx, Duration::from_millis(700)).await;
    assert!(
        later
            .iter()
            .any(|e| matches!(e, HookEvent::AgentStatus { .. }))
    );
    assert!(
        thread_ids(&later).is_empty(),
        "the thread id is not reported a second time"
    );
}

#[tokio::test]
async fn a_probe_that_turns_not_live_stops_an_unresolved_tail_without_a_report() {
    let root = tempfile::tempdir().unwrap();
    let probe = FakeProbe::new(HeldFiles::Unsupported);
    let (tx, mut rx) = unbounded_channel();
    let _tail = start(root.path(), tx, Some(probe.clone()));

    tokio::time::sleep(Duration::from_millis(200)).await;
    probe.live.store(false, Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(400)).await;
    write_rollout(root.path(), U1);

    let events = collect_for(&mut rx, Duration::from_millis(600)).await;
    assert!(events.is_empty(), "stopped tail reported {events:?}");
}

#[tokio::test]
async fn cancelling_before_the_rollout_is_found_ends_without_a_report() {
    let root = tempfile::tempdir().unwrap();
    let (tx, mut rx) = unbounded_channel();
    let tail = start(root.path(), tx, None);

    tokio::time::sleep(Duration::from_millis(150)).await;
    tail.cancel().await;
    write_rollout(root.path(), U1);

    let events = collect_for(&mut rx, Duration::from_millis(500)).await;
    assert!(events.is_empty(), "cancelled tail reported {events:?}");
}

#[tokio::test]
async fn open_files_are_read_on_every_attempt_and_an_unreadable_attempt_is_skipped() {
    let root = tempfile::tempdir().unwrap();
    let path = write_rollout(root.path(), U1);
    let probe = FakeProbe::new(HeldFiles::Unavailable);
    let (tx, mut rx) = unbounded_channel();
    let _tail = start(root.path(), tx, Some(probe.clone()));

    let blocked = collect_for(&mut rx, Duration::from_millis(500)).await;
    assert!(blocked.is_empty(), "Unavailable must not bind: {blocked:?}");

    *probe.held.lock().unwrap() = HeldFiles::Held(vec![std::fs::canonicalize(&path).unwrap()]);
    let events = collect_for(&mut rx, Duration::from_secs(3)).await;
    assert_eq!(
        thread_ids(&events),
        vec![("sess-1".to_string(), U1.to_string())]
    );
}

#[tokio::test]
async fn a_rollout_the_process_tree_does_not_hold_is_not_bound() {
    let root = tempfile::tempdir().unwrap();
    write_rollout(root.path(), U1);
    let probe = FakeProbe::new(HeldFiles::Held(Vec::new()));
    let (tx, mut rx) = unbounded_channel();
    let _tail = start(root.path(), tx, Some(probe));

    let events = collect_for(&mut rx, Duration::from_millis(600)).await;
    assert!(events.is_empty(), "unheld rollout bound: {events:?}");
}
