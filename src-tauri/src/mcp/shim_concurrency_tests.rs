use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncWriteExt, BufReader, DuplexStream};
use tokio::sync::Notify;

use super::{Connect, run_with};
use crate::mcp::transport::{read_frame, write_frame};

#[derive(Default)]
struct DaemonLog {
    received: Mutex<Vec<Value>>,
    connections: Mutex<usize>,
    closed_by_shim: Mutex<Vec<Value>>,
}

struct Daemon {
    log: Arc<DaemonLog>,
    hold: Arc<Notify>,
    holding: Vec<&'static str>,
    refuse_first: Mutex<usize>,
}

fn daemon(holding: Vec<&'static str>, refuse_first: usize) -> Arc<Daemon> {
    Arc::new(Daemon {
        log: Arc::new(DaemonLog::default()),
        hold: Arc::new(Notify::new()),
        holding,
        refuse_first: Mutex::new(refuse_first),
    })
}

fn connector(daemon: &Arc<Daemon>) -> Connect<DuplexStream> {
    let daemon = daemon.clone();
    Arc::new(move || {
        let daemon = daemon.clone();
        Box::pin(async move {
            {
                let mut refuse = daemon.refuse_first.lock().unwrap();
                if *refuse > 0 {
                    *refuse -= 1;
                    return None;
                }
            }
            *daemon.log.connections.lock().unwrap() += 1;
            let (shim_side, mut daemon_side) = tokio::io::duplex(64 * 1024);
            let task_daemon = daemon.clone();
            tokio::spawn(async move {
                let Ok(Some(frame)) = read_frame(&mut daemon_side).await else {
                    return;
                };
                let msg: Value = serde_json::from_slice(&frame).unwrap();
                task_daemon.log.received.lock().unwrap().push(msg.clone());
                let tool = msg["params"]["name"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string();
                if task_daemon.holding.contains(&tool.as_str()) {
                    let mut probe = [0u8; 1];
                    tokio::select! {
                        _ = task_daemon.hold.notified() => {}
                        read = tokio::io::AsyncReadExt::read(&mut daemon_side, &mut probe) => {
                            if matches!(read, Ok(0) | Err(_)) {
                                task_daemon.log.closed_by_shim.lock().unwrap().push(msg);
                                return;
                            }
                        }
                    }
                }
                let reply = json!({"jsonrpc": "2.0", "id": msg["id"], "result": {"from": "daemon", "tool": tool}});
                let _ = write_frame(&mut daemon_side, &serde_json::to_vec(&reply).unwrap()).await;
            });
            Some(shim_side)
        })
    })
}

struct Rig {
    to_shim: DuplexStream,
    from_shim: BufReader<DuplexStream>,
    task: tokio::task::JoinHandle<anyhow::Result<()>>,
}

fn start(daemon: &Arc<Daemon>, hint: Option<&str>) -> Rig {
    let (agent_out, shim_in) = tokio::io::duplex(64 * 1024);
    let (shim_out, agent_in) = tokio::io::duplex(64 * 1024);
    let task = tokio::spawn(run_with(
        BufReader::new(shim_in),
        shim_out,
        hint.map(String::from),
        connector(daemon),
    ));
    Rig {
        to_shim: agent_out,
        from_shim: BufReader::new(agent_in),
        task,
    }
}

impl Rig {
    async fn send(&mut self, msg: Value) {
        let mut line = serde_json::to_vec(&msg).unwrap();
        line.push(b'\n');
        self.to_shim.write_all(&line).await.unwrap();
    }

    async fn next_response(&mut self) -> Option<Value> {
        let mut line = String::new();
        let read = tokio::time::timeout(
            Duration::from_secs(2),
            tokio::io::AsyncBufReadExt::read_line(&mut self.from_shim, &mut line),
        )
        .await
        .ok()?
        .ok()?;
        if read == 0 {
            return None;
        }
        serde_json::from_str(line.trim()).ok()
    }
}

fn call(id: u64, tool: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": tool, "arguments": {}}})
}

async fn settle() {
    tokio::time::sleep(Duration::from_millis(150)).await;
}

#[tokio::test]
async fn a_dialog_does_not_block_other_tools() {
    let d = daemon(vec!["ctl"], 0);
    let mut rig = start(&d, Some("S1"));

    rig.send(call(1, "ctl")).await;
    rig.send(call(2, "whoami")).await;
    rig.send(call(3, "read_messages")).await;
    let first = rig.next_response().await;
    let second = rig.next_response().await;

    let mut answered: Vec<u64> = [first.as_ref(), second.as_ref()]
        .into_iter()
        .flatten()
        .filter_map(|r| r["id"].as_u64())
        .collect();
    answered.sort_unstable();
    assert_eq!(
        answered,
        vec![2, 3],
        "whoami and read_messages must answer before the dialog is answered: {first:?} {second:?}"
    );
    d.hold.notify_waiters();
    settle().await;
    d.hold.notify_one();
}

#[tokio::test]
async fn requests_do_not_queue() {
    let d = daemon(vec!["ctl"], 0);
    let mut rig = start(&d, None);

    rig.send(call(1, "ctl")).await;
    rig.send(call(2, "ctl")).await;
    settle().await;

    assert_eq!(*d.log.connections.lock().unwrap(), 2);
    assert_eq!(d.log.received.lock().unwrap().len(), 2);
    d.hold.notify_waiters();
    let mut ids = vec![];
    for _ in 0..2 {
        if let Some(response) = rig.next_response().await {
            ids.push(response["id"].as_u64().unwrap());
        }
    }
    ids.sort_unstable();
    assert_eq!(ids, vec![1, 2]);
}

#[tokio::test]
async fn the_session_hint_travels_in_every_request_not_only_initialize() {
    let d = daemon(vec![], 0);
    let mut rig = start(&d, Some("S1"));

    rig.send(call(1, "whoami")).await;
    rig.next_response().await;
    rig.send(call(2, "list_sessions")).await;
    rig.next_response().await;

    let received = d.log.received.lock().unwrap().clone();
    assert_eq!(received.len(), 2);
    for msg in received {
        assert_eq!(msg["params"]["_nergal_session_hint"], "S1", "{msg}");
    }
}

#[tokio::test]
async fn cancelling_a_request_drops_its_connection_and_writes_no_response() {
    let d = daemon(vec!["ctl"], 0);
    let mut rig = start(&d, None);
    rig.send(call(7, "ctl")).await;
    settle().await;

    rig.send(
        json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": 7}}),
    )
    .await;
    settle().await;

    assert_eq!(
        d.log.closed_by_shim.lock().unwrap().len(),
        1,
        "the daemon must see the close"
    );
    rig.send(call(8, "whoami")).await;
    let next = rig.next_response().await.unwrap();
    assert_eq!(
        next["id"], 8,
        "no response may be written for the cancelled id"
    );
}

#[tokio::test]
async fn closing_the_agent_side_closes_every_pending_connection() {
    let d = daemon(vec!["ctl"], 0);
    let mut rig = start(&d, None);
    rig.send(call(1, "ctl")).await;
    settle().await;

    drop(rig.to_shim);
    let ended = tokio::time::timeout(Duration::from_secs(2), rig.task).await;

    assert!(ended.is_ok(), "the shim must end when stdin closes");
    assert_eq!(d.log.closed_by_shim.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn an_unreachable_daemon_degrades_that_request_only() {
    let d = daemon(vec![], 1);
    let mut rig = start(&d, None);

    rig.send(json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}))
        .await;
    let degraded = rig.next_response().await.unwrap();
    rig.send(call(2, "whoami")).await;
    let live = rig.next_response().await.unwrap();

    assert_eq!(degraded["id"], 1);
    assert!(degraded["result"]["tools"].is_array(), "{degraded}");
    assert_eq!(
        live["result"]["from"], "daemon",
        "the next request tries the daemon again: {live}"
    );
}

#[tokio::test]
async fn the_degraded_shim_returns_the_same_annotations() {
    let d = daemon(vec![], usize::MAX);
    let mut rig = start(&d, None);

    rig.send(json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}))
        .await;
    let degraded = rig.next_response().await.unwrap();

    assert_eq!(
        degraded["result"]["tools"],
        json!(crate::mcp::tool_definitions())
    );
    assert_eq!(degraded["result"]["tools"].as_array().unwrap().len(), 35);
}
