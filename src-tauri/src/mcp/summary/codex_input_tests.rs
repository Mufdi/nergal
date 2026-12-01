use super::*;
use serde_json::json;
use std::io::Write;

fn item(payload: serde_json::Value) -> String {
    json!({"timestamp": "2026-12-01T10:00:00Z", "type": "response_item", "payload": payload})
        .to_string()
}

fn message(role: &str, part_type: &str, text: &str) -> String {
    item(json!({
        "type": "message",
        "role": role,
        "content": [{"type": part_type, "text": text}],
    }))
}

fn user(text: &str) -> String {
    message("user", "input_text", text)
}

fn assistant(text: &str) -> String {
    message("assistant", "output_text", text)
}

fn function_call(name: &str, call_id: &str) -> String {
    item(json!({"type": "function_call", "name": name, "arguments": "{}", "call_id": call_id}))
}

fn function_call_output(call_id: &str, output: &str) -> String {
    item(json!({"type": "function_call_output", "call_id": call_id, "output": output}))
}

fn reasoning() -> String {
    item(json!({"type": "reasoning", "summary": [], "encrypted_content": "gAAA-REASONING-BLOB"}))
}

fn token_count() -> String {
    json!({
        "timestamp": "2026-12-01T10:00:00Z",
        "type": "event_msg",
        "payload": {"type": "token_count", "info": {"total": 99}},
    })
    .to_string()
}

fn session_meta() -> String {
    json!({
        "timestamp": "2026-12-01T10:00:00Z",
        "type": "session_meta",
        "payload": {"id": "abc", "cwd": "SESSION-META-CWD"},
    })
    .to_string()
}

fn turn_context() -> String {
    json!({
        "timestamp": "2026-12-01T10:00:00Z",
        "type": "turn_context",
        "payload": {"cwd": "TURN-CONTEXT-CWD"},
    })
    .to_string()
}

fn rollout(lines: &[String]) -> String {
    lines.join("\n")
}

fn write_rollout(body: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rollout.jsonl");
    std::fs::write(&path, body).unwrap();
    (dir, path)
}

fn codex_input(body: &str) -> String {
    let (_dir, path) = write_rollout(body);
    summary_input(&path, TranscriptFormat::CodexRollout).unwrap()
}

fn never_run_cmd() -> HeadlessPrintCommand {
    HeadlessPrintCommand {
        binary: "/nonexistent-nergal-test-bin".to_string(),
        args: vec!["-p".to_string()],
        output: HeadlessOutput::Stdout,
    }
}

async fn summarize_codex_err(body: &str) -> String {
    let (_dir, path) = write_rollout(body);
    summarize_transcript(
        SummaryBackend::AgentCli,
        &SummaryConfig::default(),
        Some(never_run_cmd()),
        &path,
        TranscriptFormat::CodexRollout,
    )
    .await
    .unwrap_err()
    .to_string()
}

#[test]
fn user_and_assistant_text_is_kept_in_order() {
    let body = rollout(&[
        session_meta(),
        turn_context(),
        user("fix the parser"),
        reasoning(),
        function_call("shell", "c1"),
        function_call_output("c1", "TOOL-OUTPUT-SECRET"),
        token_count(),
        assistant("parser fixed"),
    ]);

    let out = codex_input(&body);

    let u = out.find("User: fix the parser").expect("user line");
    let t = out.find("Tool: shell").expect("tool line");
    let a = out.find("Assistant: parser fixed").expect("assistant line");
    assert!(u < t && t < a, "order broken: {out:?}");
    for leaked in [
        "gAAA-REASONING-BLOB",
        "TOOL-OUTPUT-SECRET",
        "token_count",
        "SESSION-META-CWD",
        "TURN-CONTEXT-CWD",
    ] {
        assert!(!out.contains(leaked), "{leaked} leaked into {out:?}");
    }
}

#[test]
fn custom_and_local_shell_tool_calls_keep_their_names() {
    let body = rollout(&[
        user("patch it"),
        item(
            json!({"type": "custom_tool_call", "name": "apply_patch", "input": "x", "call_id": "c2"}),
        ),
        item(json!({"type": "local_shell_call", "call_id": "c3", "action": {"type": "exec"}})),
        assistant("patched"),
    ]);

    let out = codex_input(&body);

    let patch = out.find("Tool: apply_patch").expect("custom tool");
    let shell = out.find("Tool: shell").expect("local shell");
    assert!(patch < shell);
}

#[test]
fn injected_context_is_dropped() {
    let body = rollout(&[
        user("<environment_context>cwd</environment_context>"),
        user("# AGENTS.md instructions for /repo"),
        user("add a test"),
    ]);

    let out = codex_input(&body);

    assert!(out.contains("add a test"));
    assert!(!out.contains("environment_context"));
    assert!(!out.contains("AGENTS.md"));
}

#[test]
fn developer_and_system_messages_are_dropped() {
    let body = rollout(&[
        message("developer", "input_text", "be terse"),
        message("system", "input_text", "system rules"),
        assistant("done"),
    ]);

    let out = codex_input(&body);

    assert!(out.contains("done"));
    assert!(!out.contains("be terse"));
    assert!(!out.contains("system rules"));
}

#[test]
fn invalid_lines_are_skipped() {
    let body = rollout(&[
        user("one"),
        "{ this is not json response_item".to_string(),
        user("two"),
    ]);

    let out = codex_input(&body);

    assert!(out.contains("one"));
    assert!(out.contains("two"));
}

#[test]
fn the_input_keeps_the_last_48000_bytes() {
    let mut lines = Vec::new();
    for i in 0..2000 {
        lines.push(assistant(&format!("{i:04} {}", "x".repeat(95))));
    }
    lines.push(assistant("final step"));
    let body = rollout(&lines);

    let out = codex_input(&body);

    assert!(out.len() <= 48_000, "len {}", out.len());
    assert!(out.starts_with("Assistant: "), "starts at {:?}", &out[..30]);
    assert!(out.contains("final step"));
}

#[test]
fn a_last_message_longer_than_the_budget_is_not_empty() {
    let long = format!("{}END-OF-LONG-MESSAGE", "y".repeat(60_000));
    let body = rollout(&[user("short head"), user(&long)]);

    let out = codex_input(&body);

    assert!(!out.is_empty());
    assert!(out.ends_with("END-OF-LONG-MESSAGE"));
}

#[test]
fn the_cut_lands_inside_a_multibyte_character() {
    let mut lines = Vec::new();
    for _ in 0..1000 {
        lines.push(assistant(&"ñ".repeat(50)));
    }
    lines.push(assistant("fin"));
    let body = rollout(&lines);

    let out = codex_input(&body);

    assert!(out.len() <= 48_000, "len {}", out.len());
    assert!(out.contains("fin"));
}

#[test]
fn a_rollout_larger_than_the_read_bound_reads_only_the_tail() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rollout.jsonl");
    let mut f = std::fs::File::create(&path).unwrap();
    writeln!(f, "{}", user("head message")).unwrap();
    let filler = function_call_output("c1", &"z".repeat(900));
    let target = 5 * 1024 * 1024;
    let mut written = 0usize;
    while written < target {
        writeln!(f, "{filler}").unwrap();
        written += filler.len() + 1;
    }
    writeln!(f, "{}", assistant("tail message")).unwrap();
    f.flush().unwrap();
    drop(f);

    let out = summary_input(&path, TranscriptFormat::CodexRollout).unwrap();

    assert!(out.contains("tail message"));
    assert!(!out.contains("head message"));
}

#[test]
fn pasted_image_markers_are_dropped() {
    let body = rollout(&[item(json!({
        "type": "message",
        "role": "user",
        "content": [
            {"type": "input_text", "text": "look at this"},
            {"type": "input_text", "text": "<image name=[Image #1] path=/tmp/x.png>"},
            {"type": "input_image", "image_url": "data:image/png;base64,AAAA"},
            {"type": "input_text", "text": "</image>"},
        ],
    }))]);

    let out = codex_input(&body);

    assert!(out.contains("look at this"), "out {out:?}");
    assert!(!out.contains("<image"), "out {out:?}");
    assert!(!out.contains("</image>"), "out {out:?}");
    assert!(!out.contains("/tmp/x.png"), "out {out:?}");
}

#[tokio::test]
async fn a_rollout_without_conversation_produces_no_summary() {
    let body = rollout(&[
        session_meta(),
        token_count(),
        reasoning(),
        token_count(),
        reasoning(),
    ]);

    let msg = summarize_codex_err(&body).await;

    assert!(msg.contains("empty"), "unexpected error: {msg}");
}

#[tokio::test]
async fn a_tail_with_only_tool_calls_produces_no_summary() {
    let body = rollout(&[
        function_call("exec_command", "c1"),
        function_call_output("c1", "out1"),
        function_call("exec_command", "c2"),
        function_call_output("c2", "out2"),
        function_call("exec_command", "c3"),
        function_call_output("c3", "out3"),
    ]);

    assert!(codex_input(&body).trim().is_empty());
    let msg = summarize_codex_err(&body).await;

    assert!(msg.contains("empty"), "unexpected error: {msg}");
}

#[test]
fn codex_conversation_is_empty_for_tool_names_alone() {
    let tail = rollout(&[function_call("exec_command", "c1"), reasoning()]);

    assert!(codex_conversation(&tail).is_empty());
}

#[test]
fn codex_conversation_has_no_trailing_newline() {
    let tail = rollout(&[user("hello"), assistant("world")]);

    let out = codex_conversation(&tail);

    assert_eq!(out, "User: hello\nAssistant: world");
}

#[test]
fn claude_code_input_is_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t.jsonl");
    let body = (0..3000)
        .map(|i| format!("{{\"type\":\"user\",\"n\":{i}}}"))
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(&path, body).unwrap();

    let got = summary_input(&path, TranscriptFormat::ClaudeCode).unwrap();

    assert_eq!(got, read_tail(&path, TRANSCRIPT_BUDGET_BYTES).unwrap());
}
