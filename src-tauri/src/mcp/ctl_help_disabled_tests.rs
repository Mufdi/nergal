use serde_json::json;

use super::{JsonRpcRequest, MCP_DISABLED, dispatch_with_caller};
use crate::ctl::sessions_layout_support::*;

#[tokio::test]
async fn ctl_help_is_refused_with_mcp_disabled_when_the_mcp_server_is_off() {
    let sl = SlEnv::new(Default::default());
    sl.git_workspace("W1");
    sl.session("S1", "W1", "caller");

    let resp = dispatch_with_caller(
        sl.ctx(),
        Some("S1"),
        &session_caller("S1"),
        false,
        &JsonRpcRequest {
            id: Some(json!(1)),
            method: "tools/call".into(),
            params: json!({"name": "ctl_help", "arguments": {}}),
        },
    )
    .await;

    let error = resp.error.expect("refused");
    assert_eq!(error.code, MCP_DISABLED);
    assert_eq!(error.data.expect("data")["reason"], "mcp_disabled");
    assert!(resp.result.is_none());
}
