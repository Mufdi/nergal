use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncWriteExt, BufReader, DuplexStream};

use super::shim::{Connect, MAX_IN_FLIGHT, run_with};
use super::transport::{read_frame, write_frame};
use super::{CTL_CALL_BUDGET, JsonRpcRequest, ctl_route};

fn tool_call(params: Value) -> JsonRpcRequest {
    JsonRpcRequest {
        id: Some(json!(1)),
        method: "tools/call".into(),
        params,
    }
}

#[test]
fn the_time_a_request_waited_in_the_shim_comes_off_the_budget() {
    let route = ctl_route(&tool_call(json!({
        "name": "ctl",
        "arguments": {"command": "session.list"},
        "_nergal_queued_ms": 20_000,
    })))
    .expect("route");

    let crate::ctl::Transport::Mcp(budget) = route.transport else {
        panic!("not an mcp transport");
    };
    assert_eq!(budget.total, CTL_CALL_BUDGET - Duration::from_secs(20));
}

#[test]
fn a_request_that_did_not_wait_keeps_the_whole_budget() {
    let route = ctl_route(&tool_call(json!({
        "name": "ctl",
        "arguments": {"command": "session.list"},
    })))
    .expect("route");

    let crate::ctl::Transport::Mcp(budget) = route.transport else {
        panic!("not an mcp transport");
    };
    assert_eq!(budget.total, CTL_CALL_BUDGET);
}

#[test]
fn a_wait_longer_than_the_budget_leaves_nothing() {
    let route = ctl_route(&tool_call(json!({
        "name": "ctl",
        "arguments": {"command": "session.list"},
        "_nergal_queued_ms": 999_999_999u64,
    })))
    .expect("route");

    let crate::ctl::Transport::Mcp(budget) = route.transport else {
        panic!("not an mcp transport");
    };
    assert_eq!(budget.total, Duration::ZERO);
}

type Seen = Arc<Mutex<Vec<Value>>>;

fn connector(seen: &Seen) -> Connect<DuplexStream> {
    let seen = seen.clone();
    Arc::new(move || {
        let seen = seen.clone();
        Box::pin(async move {
            let (shim_side, mut daemon_side) = tokio::io::duplex(64 * 1024);
            tokio::spawn(async move {
                let Ok(Some(frame)) = read_frame(&mut daemon_side).await else {
                    return;
                };
                let msg: Value = serde_json::from_slice(&frame).unwrap();
                seen.lock().unwrap().push(msg.clone());
                if msg["id"]
                    .as_u64()
                    .is_some_and(|id| id < MAX_IN_FLIGHT as u64)
                {
                    tokio::time::sleep(Duration::from_millis(300)).await;
                }
                let reply = json!({"jsonrpc": "2.0", "id": msg["id"], "result": {}});
                let _ = write_frame(&mut daemon_side, &serde_json::to_vec(&reply).unwrap()).await;
            });
            Some(shim_side)
        })
    })
}

#[tokio::test]
async fn the_shim_tells_the_daemon_how_long_a_request_waited() {
    let seen: Seen = Arc::default();
    let (mut agent_out, shim_in) = tokio::io::duplex(64 * 1024);
    let (shim_out, agent_in) = tokio::io::duplex(64 * 1024);
    let task = tokio::spawn(run_with(
        BufReader::new(shim_in),
        shim_out,
        None,
        connector(&seen),
    ));
    let total = MAX_IN_FLIGHT + 1;

    for id in 0..total {
        let line = format!(
            "{}\n",
            json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": "ctl"}})
        );
        agent_out.write_all(line.as_bytes()).await.unwrap();
    }
    let mut reader = BufReader::new(agent_in);
    for _ in 0..total {
        let mut line = String::new();
        tokio::time::timeout(
            Duration::from_secs(3),
            tokio::io::AsyncBufReadExt::read_line(&mut reader, &mut line),
        )
        .await
        .unwrap()
        .unwrap();
    }

    let seen = seen.lock().unwrap().clone();
    let last = seen
        .iter()
        .find(|msg| msg["id"] == json!(MAX_IN_FLIGHT))
        .unwrap();
    let waited = last["params"]["_nergal_queued_ms"].as_u64().unwrap_or(0);
    assert!(waited >= 1, "the fifth request reported {waited} ms");
    let first = seen.iter().find(|msg| msg["id"] == json!(0)).unwrap();
    let first_waited = first["params"]["_nergal_queued_ms"].as_u64().unwrap_or(0);
    assert!(first_waited < waited, "{first_waited} ms vs {waited} ms");
    drop(agent_out);
    let _ = task.await;
}
