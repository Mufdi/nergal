use std::time::Duration;

use serde_json::{Value, json};

use super::{JsonRpcRequest, ctl_route, run_ctl_call};
use crate::ctl::fake_host::{ConfirmStep, TestEnv, read_config};
use crate::ctl::sessions_layout_support::{ON, external};

fn tool_call(arguments: Value) -> JsonRpcRequest {
    JsonRpcRequest {
        id: Some(json!(1)),
        method: "tools/call".into(),
        params: json!({"name": "ctl", "arguments": arguments}),
    }
}

#[tokio::test]
async fn closed_connection_cancels_a_waiting_ctl_tool_call() {
    let env = TestEnv::new(ON);
    env.host.script_confirm(ConfirmStep::Block);
    let before = read_config(&env.config_path).claude_binary;
    let route = ctl_route(&tool_call(json!({
        "command": "settings.set",
        "args": {"key": "claude_binary", "value": "/opt/x"},
    })))
    .expect("a ctl tool call has a route");
    assert!(matches!(route.transport, crate::ctl::Transport::Mcp(_)));
    let (mut daemon_end, client) = tokio::io::duplex(1024);
    let ctx = env.ctx.clone();
    let call = tokio::spawn(async move {
        run_ctl_call(&mut daemon_end, &ctx, &external(), &route, None).await
    });

    tokio::time::timeout(Duration::from_secs(3), env.host.wait_for_confirm())
        .await
        .expect("the daemon asked the user");
    assert_eq!(env.host.confirm_prompts().len(), 1);
    drop(client);
    let outcome = tokio::time::timeout(Duration::from_secs(3), call)
        .await
        .expect("the call unwinds once the client is gone")
        .unwrap();

    assert!(outcome.is_none(), "a closed connection has no answer");
    assert_eq!(env.host.confirm_cancels_seen(), 1, "the dialog was closed");
    assert_eq!(read_config(&env.config_path).claude_binary, before);
    assert_eq!(env.rows().last().unwrap().outcome, "cancelled");
}

#[tokio::test]
async fn a_client_that_stays_connected_gets_the_answer() {
    let env = TestEnv::new(ON);
    let route = ctl_route(&tool_call(json!({"command": "session.list", "args": {}})))
        .expect("a ctl tool call has a route");
    let (mut daemon_end, _client) = tokio::io::duplex(1024);

    let outcome = run_ctl_call(&mut daemon_end, &env.ctx, &external(), &route, None).await;

    assert_eq!(outcome.expect("answered")["ok"], true);
}
