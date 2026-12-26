use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::oneshot;

use super::*;
use crate::mcp::transport::{read_frame, write_frame};
use crate::platform::{PlatformListener, PlatformStream};

#[derive(Clone, Copy, PartialEq)]
enum App {
    /// Sends the notice to a caller that asked for it.
    Current,
    /// Predates the notice and ignores the flag.
    Older,
}

struct Run {
    out: Value,
    lines: Vec<String>,
    printed_before_the_answer: bool,
}

fn answer() -> Value {
    json!({"ok": true, "command": "settings.set", "result": {}})
}

fn invocation(timeout_secs: u64) -> CtlInvocation {
    CtlInvocation {
        command: "settings.set".into(),
        args: json!({"key": "claude_binary", "value": "/opt/x"}),
        json: true,
        timeout_secs,
        help_topic: None,
    }
}

async fn send(stream: &mut PlatformStream, value: Value) {
    let _ = write_frame(stream, &serde_json::to_vec(&value).unwrap()).await;
}

async fn receive(stream: &mut PlatformStream) -> Value {
    let frame = read_frame(stream).await.unwrap().expect("a request");
    serde_json::from_slice(&frame).unwrap()
}

/// The daemon holds the answer until the CLI printed its line, so a line that only comes
/// with the answer is seen as late.
async fn call(app: App, timeout_secs: u64) -> Run {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("ctl.sock");
    let listener = PlatformListener::bind(&socket).unwrap();
    let (printed, on_printed) = oneshot::channel::<()>();
    let daemon = tokio::spawn(async move {
        let (mut stream, _, _) = listener.accept().await.unwrap();
        let init = receive(&mut stream).await;
        send(
            &mut stream,
            json!({"jsonrpc": "2.0", "id": init["id"], "result": {}}),
        )
        .await;
        let request = receive(&mut stream).await;
        let mut in_time = false;
        if app == App::Current && request["params"]["notices"] == true {
            send(
                &mut stream,
                json!({"jsonrpc": "2.0", "method": "nergal/ctl-notice",
                    "params": {"kind": "confirmation", "timeout_secs": 90}}),
            )
            .await;
            in_time = tokio::time::timeout(Duration::from_secs(3), on_printed)
                .await
                .is_ok_and(|signal| signal.is_ok());
        }
        send(
            &mut stream,
            json!({"jsonrpc": "2.0", "id": request["id"], "result": answer()}),
        )
        .await;
        in_time
    });

    let mut lines = Vec::new();
    let mut printed = Some(printed);
    let out = run_invocation_with_notices(&invocation(timeout_secs), &socket, None, &mut |line| {
        lines.push(line.to_string());
        if let Some(signal) = printed.take() {
            let _ = signal.send(());
        }
    })
    .await;

    Run {
        out,
        lines,
        printed_before_the_answer: daemon.await.unwrap(),
    }
}

#[tokio::test]
async fn waiting_line_with_the_default_timeout() {
    let run = call(App::Current, DEFAULT_TIMEOUT_SECS).await;

    assert_eq!(
        run.lines,
        [
            "nergal: a confirmation dialog is open in Nergal; answer it within 90 s. If this command stops first, the dialog closes and a cooldown starts."
        ]
    );
    assert!(run.printed_before_the_answer);
}

#[tokio::test]
async fn waiting_line_with_a_short_timeout() {
    let run = call(App::Current, 10).await;

    assert_eq!(
        run.lines,
        [
            "nergal: a confirmation dialog is open in Nergal; this command stops waiting in 10 s (--timeout). Then the dialog closes and a cooldown starts."
        ]
    );
    assert!(run.printed_before_the_answer);
}

#[tokio::test]
async fn the_answer_is_unchanged_by_the_line() {
    let run = call(App::Current, DEFAULT_TIMEOUT_SECS).await;

    assert_eq!(run.lines.len(), 1, "the app reported a dialog");
    assert_eq!(run.out, answer());
    assert_eq!(exit_code(&run.out), 0);
}

/// Guard: fails if the CLI requires a notice before the answer, or prints the line on its
/// own when it sends the call.
#[tokio::test]
async fn new_cli_with_an_older_app() {
    let run = call(App::Older, DEFAULT_TIMEOUT_SECS).await;

    assert_eq!(run.out, answer());
    assert_eq!(run.lines, Vec::<String>::new());
}
