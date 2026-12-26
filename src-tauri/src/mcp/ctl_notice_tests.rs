use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, DuplexStream};
use tokio::task::JoinHandle;

use super::{CtlRoute, JsonRpcRequest, ctl_route, run_ctl_call, transport};
use crate::config::AgentControlConfig;
use crate::ctl::fake_host::{ConfirmStep, TestEnv, read_config};
use crate::ctl::host::ConfirmOutcome;
use crate::ctl::sessions_layout_support::{ON, external};

const FREE: AgentControlConfig = AgentControlConfig {
    enabled: true,
    free_mode: true,
};

fn destructive_call() -> Value {
    json!({"command": "settings.set", "args": {"key": "claude_binary", "value": "/opt/x"}})
}

fn cli_route(params: Value) -> CtlRoute {
    ctl_route(&JsonRpcRequest {
        id: Some(json!(2)),
        method: "nergal/ctl".into(),
        params,
    })
    .expect("a nergal/ctl request has a route")
}

fn flagged() -> CtlRoute {
    let mut params = destructive_call();
    params["notices"] = json!(true);
    cli_route(params)
}

fn start(env: &TestEnv, route: CtlRoute) -> (JoinHandle<Option<Value>>, DuplexStream) {
    let (mut daemon_end, client) = tokio::io::duplex(4096);
    let ctx = env.ctx.clone();
    let call = tokio::spawn(async move {
        run_ctl_call(&mut daemon_end, &ctx, &external(), &route, None).await
    });
    (call, client)
}

async fn dialog_open(env: &TestEnv) {
    tokio::time::timeout(Duration::from_secs(3), env.host.wait_for_confirm())
        .await
        .expect("the daemon asked the user");
    assert_eq!(env.host.confirm_prompts().len(), 1);
}

async fn finished(call: JoinHandle<Option<Value>>) -> Option<Value> {
    tokio::time::timeout(Duration::from_secs(3), call)
        .await
        .expect("the call ends")
        .unwrap()
}

/// Everything the call wrote; the daemon end is dropped once the call ended.
async fn written(mut client: DuplexStream) -> String {
    let mut bytes = Vec::new();
    client.read_to_end(&mut bytes).await.unwrap();
    String::from_utf8_lossy(&bytes).into_owned()
}

async fn notice(client: &mut DuplexStream) -> Value {
    let frame = tokio::time::timeout(Duration::from_secs(3), transport::read_frame(client))
        .await
        .expect("no notice arrived while the dialog was open")
        .unwrap()
        .expect("the connection stays open");
    serde_json::from_slice(&frame).unwrap()
}

#[tokio::test]
async fn a_cli_request_with_the_flag_gets_the_notice_before_the_answer() {
    let env = TestEnv::new(ON);
    env.host.script_confirm(ConfirmStep::Block);
    let (call, mut client) = start(&env, flagged());
    dialog_open(&env).await;

    let frame = notice(&mut client).await;

    assert_eq!(
        frame,
        json!({"jsonrpc": "2.0", "method": "nergal/ctl-notice",
            "params": {"kind": "confirmation", "timeout_secs": 90}})
    );
    assert!(!call.is_finished(), "the dialog is still waiting");
    env.host.release_confirm(ConfirmOutcome::Deny);
    let envelope = finished(call).await.expect("answered");
    assert_eq!(envelope["error"]["reason"], "confirmation_denied");
    assert_eq!(written(client).await, "", "one notice per dialog");
}

/// Guard: fails if the daemon sends the notice to a caller that did not ask for it.
#[tokio::test]
async fn older_cli_with_a_new_app() {
    let env = TestEnv::new(ON);
    env.host.script_confirm(ConfirmStep::Block);
    let (call, client) = start(&env, cli_route(destructive_call()));
    dialog_open(&env).await;

    env.host.release_confirm(ConfirmOutcome::Deny);

    let envelope = finished(call).await.expect("answered");
    assert_eq!(envelope["error"]["reason"], "confirmation_denied");
    assert_eq!(written(client).await, "");
}

/// Guard: fails if the flag is honoured outside the CLI transport.
#[tokio::test]
async fn mcp_tool_call_with_a_dialog() {
    let env = TestEnv::new(ON);
    env.host.script_confirm(ConfirmStep::Block);
    let mut arguments = destructive_call();
    arguments["notices"] = json!(true);
    let route = ctl_route(&JsonRpcRequest {
        id: Some(json!(1)),
        method: "tools/call".into(),
        params: json!({"name": "ctl", "arguments": arguments, "notices": true}),
    })
    .expect("a ctl tool call has a route");
    let (call, client) = start(&env, route);
    dialog_open(&env).await;

    env.host.release_confirm(ConfirmOutcome::Deny);

    let envelope = finished(call).await.expect("answered");
    assert_eq!(envelope["error"]["reason"], "confirmation_denied");
    assert_eq!(written(client).await, "");
}

/// Guard: fails if the notice is sent for a call that raises no dialog.
#[tokio::test]
async fn no_line_without_a_dialog() {
    let env = TestEnv::new(FREE);
    let (call, client) = start(&env, flagged());

    let envelope = finished(call).await.expect("answered");

    assert_eq!(envelope["ok"], true, "{envelope}");
    assert!(env.host.confirm_prompts().is_empty());
    assert_eq!(written(client).await, "");
}

/// Guard: fails if the notice is sent without asking whether the window is ready.
#[tokio::test]
async fn no_line_when_the_window_is_not_ready() {
    let env = TestEnv::new(ON);
    env.host.set_ready(false);
    let (call, client) = start(&env, flagged());

    let envelope = finished(call).await.expect("answered");

    assert_eq!(envelope["error"]["reason"], "frontend_unavailable");
    assert_eq!(written(client).await, "");
}

#[tokio::test]
async fn the_caller_leaves_after_the_waiting_line() {
    let env = TestEnv::new(ON);
    env.host.script_confirm(ConfirmStep::Block);
    let before = read_config(&env.config_path).claude_binary;
    let (call, mut client) = start(&env, flagged());
    dialog_open(&env).await;
    assert_eq!(notice(&mut client).await["method"], "nergal/ctl-notice");

    drop(client);

    assert!(
        finished(call).await.is_none(),
        "a closed connection has no answer"
    );
    assert_eq!(env.host.confirm_cancels_seen(), 1, "the dialog was closed");
    assert_eq!(env.host.emitted("ctl:confirm-cancel").len(), 1);
    assert_eq!(env.rows().last().unwrap().outcome, "cancelled");
    assert_eq!(read_config(&env.config_path).claude_binary, before);
}
