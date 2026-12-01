use super::*;
use std::time::Duration;
use tokio::sync::mpsc::unbounded_channel;

const U1: &str = "0199a1b2-0000-7000-8000-000000000001";

fn write_rollout(root: &Path) -> PathBuf {
    let dir = root.join("sessions").join("2023").join("11").join("14");
    std::fs::create_dir_all(&dir).unwrap();
    let meta = serde_json::json!({
        "timestamp": "2023-11-14T22:13:21.000Z",
        "type": "session_meta",
        "payload": { "id": U1, "cwd": "/w", "timestamp": "2023-11-14T22:13:21.000Z" },
    });
    let path = dir.join(format!("rollout-2023-11-14T22-13-21-{U1}.jsonl"));
    std::fs::write(&path, format!("{meta}\n")).unwrap();
    path
}

#[tokio::test]
async fn the_bound_rollout_is_exposed_after_the_tail_binds_and_cleared_on_stop() {
    let root = tempfile::tempdir().unwrap();
    let a = CodexAdapter::with_config_root(root.path().to_path_buf());
    a.session_cwds.insert("s".into(), PathBuf::from("/w"));
    let (tx, mut rx) = unbounded_channel();
    a.record_launch("s", None, 1_700_000_000);
    a.start_event_pump("s", tx).await.unwrap();
    let rollout = write_rollout(root.path());

    tokio::time::timeout(Duration::from_secs(5), rx.recv())
        .await
        .expect("the tail binds within the poll schedule");

    assert_eq!(a.bound_rollout_path("s"), Some(rollout));
    a.stop_event_pump("s").await.unwrap();
    assert_eq!(a.bound_rollout_path("s"), None);
}
