use super::*;
use crate::config::AgentControlConfig;
use crate::ctl::caller::NoProc;
use crate::ctl::fake_host::{ConfirmStep, TestEnv};
use crate::ctl::host::NoopHost;

const ON: AgentControlConfig = AgentControlConfig {
    enabled: true,
    free_mode: false,
};

fn ctl_request(command: &str, args: Value) -> JsonRpcRequest {
    JsonRpcRequest {
        id: Some(json!(1)),
        method: "nergal/ctl".into(),
        params: json!({"command": command, "args": args}),
    }
}

fn noop_ctx(env: &TestEnv) -> DaemonContext {
    DaemonContext {
        ctl: crate::ctl::CtlRuntime::for_tests(
            Arc::new(NoopHost),
            env.ctx.ctl.config.clone(),
            Arc::new(NoProc),
        ),
        ..env.ctx.clone()
    }
}

fn external() -> CallerInfo {
    CallerInfo::new(None, "external", None)
}

#[tokio::test]
async fn ctl_works_with_the_mcp_server_off() {
    let env = TestEnv::new(ON);
    let ctx = noop_ctx(&env);

    let resp = dispatch_with_caller(
        &ctx,
        None,
        &external(),
        false,
        &ctl_request("session.list", json!({})),
    )
    .await;

    assert!(resp.error.is_none(), "{:?}", resp.error);
    assert_eq!(resp.result.unwrap()["ok"], true);
}

#[tokio::test]
async fn reason_codes_pass_through() {
    let env = TestEnv::new(AgentControlConfig::default());
    let ctx = noop_ctx(&env);

    let resp = dispatch_with_caller(
        &ctx,
        None,
        &external(),
        true,
        &ctl_request("settings.get", json!({})),
    )
    .await;

    assert!(resp.error.is_none());
    let result = resp.result.unwrap();
    assert_eq!(result["ok"], false);
    assert_eq!(result["error"]["reason"], "agent_control_disabled");
}

#[tokio::test]
async fn the_tool_list_is_unchanged() {
    let env = TestEnv::new(ON);
    let req = JsonRpcRequest {
        id: Some(json!(1)),
        method: "tools/list".into(),
        params: json!({}),
    };

    let resp = dispatch_with_caller(&env.ctx, None, &external(), true, &req).await;

    assert_eq!(
        resp.result.unwrap()["tools"].as_array().map(Vec::len),
        Some(35)
    );
}

#[tokio::test]
async fn a_caller_inside_a_session_is_logged_with_its_id_and_name() {
    let env = TestEnv::new(ON);
    let ctx = noop_ctx(&env);
    let caller = CallerInfo::new(Some("S1".into()), "api-fix", Some(99));

    dispatch_with_caller(
        &ctx,
        None,
        &caller,
        true,
        &ctl_request("settings.get", json!({})),
    )
    .await;

    let rows = env.rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].caller_session_id.as_deref(), Some("S1"));
    assert_eq!(rows[0].caller_label, "api-fix");
    assert_eq!(rows[0].caller_kind, "session");
}

#[cfg(unix)]
#[tokio::test]
async fn a_closed_connection_cancels_the_dialog() {
    use crate::mcp::transport;
    use crate::platform::{PlatformListener, PlatformStream};

    let env = TestEnv::new(ON);
    env.host.script_confirm(ConfirmStep::Block);
    let socket = env.dir.path().join("ctl.sock");
    let listener = PlatformListener::bind(&socket).unwrap();
    let server = tokio::spawn(serve(listener, env.ctx.clone()));
    let before = crate::ctl::fake_host::read_config(&env.config_path).claude_binary;

    let mut client = PlatformStream::connect(&socket).await.unwrap();
    let req = ctl_request(
        "settings.set",
        json!({"key": "claude_binary", "value": "/opt/x"}),
    );
    let frame = serde_json::to_vec(&json!({
        "jsonrpc": "2.0", "id": req.id, "method": req.method, "params": req.params
    }))
    .unwrap();
    transport::write_frame(&mut client, &frame).await.unwrap();
    tokio::time::timeout(Duration::from_secs(3), env.host.wait_for_confirm())
        .await
        .unwrap();
    assert_eq!(
        env.host.confirm_prompts().len(),
        1,
        "the daemon asked for confirmation"
    );

    drop(client);
    for _ in 0..200 {
        if env.host.confirm_cancels_seen() == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    assert_eq!(env.host.confirm_cancels_seen(), 1);
    assert_eq!(
        crate::ctl::fake_host::read_config(&env.config_path).claude_binary,
        before
    );
    server.abort();
}

#[cfg(unix)]
#[tokio::test]
async fn closed_connection_cancels_a_waiting_ctl_call() {
    use crate::ctl::confirm_gate::ConfirmKind;
    use crate::ctl::host::ConfirmOutcome;
    use crate::mcp::transport;
    use crate::platform::{PlatformListener, PlatformStream};

    let env = TestEnv::new(ON);
    env.host.script_confirm(ConfirmStep::Block);
    let socket = env.dir.path().join("ctl.sock");
    let listener = PlatformListener::bind(&socket).unwrap();
    let server = tokio::spawn(serve(listener, env.ctx.clone()));
    let before = crate::ctl::fake_host::read_config(&env.config_path).claude_binary;

    let mut client = PlatformStream::connect(&socket).await.unwrap();
    let req = ctl_request(
        "settings.set",
        json!({"key": "claude_binary", "value": "/opt/x"}),
    );
    let frame = serde_json::to_vec(&json!({
        "jsonrpc": "2.0", "id": req.id, "method": req.method, "params": req.params
    }))
    .unwrap();
    transport::write_frame(&mut client, &frame).await.unwrap();
    tokio::time::timeout(Duration::from_secs(3), env.host.wait_for_confirm())
        .await
        .unwrap();

    drop(client);
    for _ in 0..200 {
        if env.host.confirm_cancels_seen() == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    env.host.release_confirm(ConfirmOutcome::Allow);

    assert_eq!(env.host.confirm_cancels_seen(), 1);
    assert_eq!(
        crate::ctl::fake_host::read_config(&env.config_path).claude_binary,
        before
    );
    let now = std::time::Instant::now();
    let held: Vec<_> = (0..4)
        .map(|n| {
            env.ctx
                .ctl
                .confirm_gate
                .admit(ConfirmKind::Destructive, &format!("k{n}"), now)
        })
        .collect();
    assert!(
        held.iter().all(Result::is_ok),
        "the cancelled call must release its connection permit"
    );
    server.abort();
}
