use super::*;
use crate::agents::SessionProbe;
use crate::agents::codex::rollout_resolver::RolloutTarget;
use crate::platform_proc::HeldFiles;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::sync::mpsc::unbounded_channel;

const U1: &str = "0199a1b2-0000-7000-8000-000000000001";

struct Probe(AtomicBool);

impl SessionProbe for Probe {
    fn is_live(&self, _session: &str) -> bool {
        self.0.load(Ordering::SeqCst)
    }
    fn held_files(&self, _session: &str) -> HeldFiles {
        HeldFiles::Unsupported
    }
}

#[tokio::test]
async fn a_resolved_tail_ends_once_the_session_is_no_longer_live() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("2023").join("11").join("14");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("rollout-2023-11-14T22-13-21-{U1}.jsonl"));
    let meta = serde_json::json!({
        "timestamp": "2023-11-14T22:13:21.000Z",
        "type": "session_meta",
        "payload": { "id": U1, "cwd": "/w", "timestamp": "2023-11-14T22:13:21.000Z" },
    });
    std::fs::write(&path, format!("{meta}\n")).unwrap();
    let probe = Arc::new(Probe(AtomicBool::new(true)));
    let (tx, mut rx) = unbounded_channel();
    let _tail = start_rollout_tail(
        root.path().to_path_buf(),
        RolloutTarget::ById {
            thread_id: U1.to_string(),
        },
        "sess-1".to_string(),
        1_700_000_000,
        tx,
        Arc::new(std::collections::HashSet::new),
        Some(probe.clone() as Arc<dyn SessionProbe>),
        PollSchedule {
            fast: Duration::from_millis(10),
            fast_for: Duration::from_millis(100),
            slow: Duration::from_millis(50),
        },
    );
    let first = tokio::time::timeout(Duration::from_secs(3), rx.recv())
        .await
        .expect("the tail resolves");
    assert!(first.is_some());

    probe.0.store(false, Ordering::SeqCst);

    let closed = tokio::time::timeout(Duration::from_secs(3), async {
        while rx.recv().await.is_some() {}
    })
    .await;
    assert!(
        closed.is_ok(),
        "the attached tail must end (dropping its sink) when the session is not live"
    );
}
