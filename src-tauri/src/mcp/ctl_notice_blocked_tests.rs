use std::time::Duration;

use serde_json::json;
use tokio::io::AsyncWriteExt;

use super::{JsonRpcRequest, ctl_route, run_ctl_call};
use crate::ctl::fake_host::{ConfirmStep, TestEnv, read_config};
use crate::ctl::sessions_layout_support::{ON, external};

#[tokio::test(start_paused = true)]
async fn a_client_that_never_takes_the_notice_cannot_hold_the_dialog() {
    let env = TestEnv::new(ON);
    env.host.script_confirm(ConfirmStep::Block);
    let before = read_config(&env.config_path).claude_binary;
    let route = ctl_route(&JsonRpcRequest {
        id: Some(json!(2)),
        method: "nergal/ctl".into(),
        params: json!({"command": "settings.set",
            "args": {"key": "claude_binary", "value": "/opt/x"}, "notices": true}),
    })
    .expect("a nergal/ctl request has a route");
    let (mut daemon_end, _unread) = tokio::io::duplex(64);
    daemon_end.write_all(&[0; 64]).await.unwrap();
    let ctx = env.ctx.clone();
    let call = tokio::spawn(async move {
        run_ctl_call(&mut daemon_end, &ctx, &external(), &route, None).await
    });

    let outcome = tokio::time::timeout(Duration::from_secs(3), call)
        .await
        .expect("the blocked notice write never timed out")
        .unwrap();

    assert!(outcome.is_none(), "the client counts as gone");
    assert_eq!(env.host.confirm_prompts().len(), 1);
    assert_eq!(env.host.confirm_cancels_seen(), 1, "the dialog was closed");
    assert_eq!(env.rows().last().unwrap().outcome, "cancelled");
    assert_eq!(read_config(&env.config_path).claude_binary, before);
}
