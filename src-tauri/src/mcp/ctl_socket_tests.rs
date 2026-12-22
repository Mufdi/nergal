use super::*;
use crate::config::AgentControlConfig;
use crate::ctl::caller::NoProc;
use crate::ctl::fake_host::TestEnv;
use crate::ctl::host::NoopHost;

async fn ctl_over_socket(state: AgentControlConfig, command: &str) -> Value {
    use crate::mcp::transport;
    use crate::platform::{PlatformListener, PlatformStream};

    let env = TestEnv::new(state);
    let ctx = DaemonContext {
        ctl: crate::ctl::CtlRuntime::for_tests(
            Arc::new(NoopHost),
            env.ctx.ctl.config.clone(),
            Arc::new(NoProc),
        ),
        ..env.ctx.clone()
    };
    let socket = env.dir.path().join("ctl.sock");
    let listener = PlatformListener::bind(&socket).unwrap();
    let server = tokio::spawn(serve(listener, ctx));

    let mut client = PlatformStream::connect(&socket).await.unwrap();
    let frame = serde_json::to_vec(&json!({
        "jsonrpc": "2.0", "id": 7, "method": "nergal/ctl",
        "params": {"command": command, "args": {}}
    }))
    .unwrap();
    transport::write_frame(&mut client, &frame).await.unwrap();
    let reply = tokio::time::timeout(Duration::from_secs(3), transport::read_frame(&mut client))
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    server.abort();
    serde_json::from_slice(&reply).unwrap()
}

#[tokio::test]
async fn the_real_connection_runs_ctl_without_the_mcp_server() {
    let reply = ctl_over_socket(
        AgentControlConfig {
            enabled: true,
            free_mode: false,
        },
        "session.list",
    )
    .await;

    assert!(reply.get("error").is_none(), "{reply}");
    assert_eq!(reply["result"]["ok"], true);
}

#[tokio::test]
async fn the_real_connection_passes_a_refusal_through_as_a_reason_code() {
    let reply = ctl_over_socket(AgentControlConfig::default(), "settings.get").await;

    assert!(reply.get("error").is_none(), "{reply}");
    assert_eq!(reply["result"]["ok"], false);
    assert_eq!(reply["result"]["error"]["reason"], "agent_control_disabled");
}
