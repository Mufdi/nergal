use super::*;
use crate::hooks::events::HookEvent;
use std::time::Duration;
use tokio::sync::mpsc::unbounded_channel;

const U1: &str = "0199a1b2-0000-7000-8000-000000000001";
const U2: &str = "0199a1b2-0000-7000-8000-000000000002";

#[tokio::test]
async fn a_tail_of_a_superseded_launch_neither_forwards_nor_binds() {
    let root = tempfile::tempdir().unwrap();
    let a = CodexAdapter::with_config_root(root.path().to_path_buf());
    let (tx, mut rx) = unbounded_channel();
    a.record_launch("s", Some(U1), 1_700_000_000);
    a.start_event_pump("s", tx).await.unwrap();

    a.record_launch("s", Some(U2), 1_700_000_001);

    let dir = root
        .path()
        .join("sessions")
        .join("2023")
        .join("11")
        .join("14");
    std::fs::create_dir_all(&dir).unwrap();
    let meta = serde_json::json!({
        "timestamp": "2023-11-14T22:13:21.000Z",
        "type": "session_meta",
        "payload": { "id": U1, "cwd": "/w", "timestamp": "2023-11-14T22:13:21.000Z" },
    });
    std::fs::write(
        dir.join(format!("rollout-2023-11-14T22-13-21-{U1}.jsonl")),
        format!("{meta}\n"),
    )
    .unwrap();

    let got = tokio::time::timeout(Duration::from_millis(1200), rx.recv()).await;
    assert!(
        !matches!(got, Ok(Some(HookEvent::AgentThreadId { .. }))),
        "an event of the previous generation must be dropped, got {got:?}"
    );
    assert!(a.taken_ids_for("other").is_empty());
}
