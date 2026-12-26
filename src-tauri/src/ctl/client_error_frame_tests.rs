use serde_json::{Value, json};

use super::*;
use crate::mcp::transport::{read_frame, write_frame};
use crate::platform::{PlatformListener, PlatformStream};

async fn reply(stream: &mut PlatformStream, value: Value) {
    write_frame(stream, &serde_json::to_vec(&value).unwrap())
        .await
        .unwrap();
}

#[tokio::test]
async fn an_error_frame_without_an_id_is_the_answer() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("ctl.sock");
    let listener = PlatformListener::bind(&socket).unwrap();
    let daemon = tokio::spawn(async move {
        let (mut stream, _, _) = listener.accept().await.unwrap();
        read_frame(&mut stream).await.unwrap();
        reply(
            &mut stream,
            json!({"jsonrpc": "2.0", "id": 1, "result": {}}),
        )
        .await;
        read_frame(&mut stream).await.unwrap();
        reply(
            &mut stream,
            json!({"jsonrpc": "2.0",
                "error": {"code": -32700, "message": "invalid JSON-RPC: recursion limit exceeded"}}),
        )
        .await;
        // The connection stays open until the CLI leaves, as the daemon's does.
        let _ = read_frame(&mut stream).await;
    });
    let inv = CtlInvocation {
        command: "settings.set".into(),
        args: json!({}),
        json: true,
        timeout_secs: 3,
        help_topic: None,
    };

    let out = run_invocation(&inv, &socket, None).await;

    assert_eq!(out["error"]["reason"], "failed", "{out}");
    assert_eq!(
        out["error"]["message"],
        "invalid JSON-RPC: recursion limit exceeded"
    );
    daemon.await.unwrap();
}
