use super::deliver_prompt_tests::{CapturedWriter, instance_with_captured_writer, reap, register};
use super::*;
use crate::agents::codex::launch_rename::InputKind;
use std::time::{Duration, Instant};

const CTRL_ENTER_EXTENDED: &[u8] = b"\x1b[27;5;13~";

fn key(code: &str, ctrl: bool, shift: bool, alt: bool, meta: bool) -> TerminalKeyEvent {
    TerminalKeyEvent {
        code: code.to_string(),
        key: String::new(),
        text: None,
        ctrl,
        shift,
        alt,
        meta,
    }
}

// wezterm's Terminal wraps the session writer in a threaded writer, so encoder bytes arrive
// asynchronously; the grace period after the first byte catches a late second write.
fn drain(captured: &CapturedWriter) -> Vec<u8> {
    let deadline = Instant::now() + Duration::from_millis(500);
    while captured.bytes().is_empty() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
    }
    std::thread::sleep(Duration::from_millis(50));
    captured.bytes()
}

fn ctrl_enter() -> TerminalKeyEvent {
    key("Enter", true, false, false, false)
}

// The terminal encoder writes through the session's own writer, not the instance writer, so
// both must feed the same capture for the test to see what the agent would receive.
fn session(mgr: &PtyManager, sid: &str, pty: &str, init: &[u8]) -> CapturedWriter {
    let (mut instance, captured) = instance_with_captured_writer();
    let mut terminal_session = TerminalSession::new(80, 24, Box::new(captured.clone()));
    terminal_session.advance_bytes(init);
    instance.terminal = TerminalHandle::new(terminal_session);
    register(mgr, sid, pty, instance);
    captured
}

#[test]
fn ctrl_enter_maps_to_the_extended_sequence_for_enter_and_numpad_enter() {
    assert_eq!(
        claude_code_key_override(&ctrl_enter()),
        Some(CTRL_ENTER_EXTENDED)
    );
    assert_eq!(
        claude_code_key_override(&key("NumpadEnter", true, false, false, false)),
        Some(CTRL_ENTER_EXTENDED)
    );
}

#[test]
fn every_other_key_has_no_claude_code_override() {
    let cases = [
        key("Enter", false, false, false, false),
        key("Enter", false, true, false, false),
        key("Enter", true, true, false, false),
        key("Enter", true, false, true, false),
        key("Enter", true, false, false, true),
        key("KeyA", true, false, false, false),
    ];
    for event in &cases {
        assert_eq!(claude_code_key_override(event), None, "{event:?}");
    }
}

#[test]
fn claude_code_ctrl_enter_sends_the_extended_sequence_without_modify_other_keys() {
    let mgr = PtyManager::new();
    let captured = session(&mgr, "sn-1", "pty-sn-1", b"");

    terminal_input_for_agent(&mgr, "sn-1", &ctrl_enter(), true).unwrap();

    assert_eq!(drain(&captured), CTRL_ENTER_EXTENDED);
    reap(&mgr, "pty-sn-1");
}

#[test]
fn claude_code_ctrl_enter_is_written_once_when_modify_other_keys_is_on() {
    let mgr = PtyManager::new();
    let captured = session(&mgr, "sn-2", "pty-sn-2", b"\x1b[>4;2m");

    terminal_input_for_agent(&mgr, "sn-2", &ctrl_enter(), true).unwrap();

    assert_eq!(drain(&captured), CTRL_ENTER_EXTENDED);
    reap(&mgr, "pty-sn-2");
}

#[test]
fn a_non_claude_code_session_still_gets_a_carriage_return_for_ctrl_enter() {
    let mgr = PtyManager::new();
    let captured = session(&mgr, "sn-3", "pty-sn-3", b"");

    terminal_input_for_agent(&mgr, "sn-3", &ctrl_enter(), false).unwrap();

    assert_eq!(drain(&captured), b"\r");
    reap(&mgr, "pty-sn-3");
}

#[test]
fn claude_code_ctrl_enter_leaves_a_dirty_draft_clean() {
    let mgr = PtyManager::new();
    session(&mgr, "sn-4", "pty-sn-4", b"");
    mgr.note_input("sn-4", InputKind::Edit);
    assert!(!mgr.draft_clean("sn-4"), "precondition: the draft is dirty");

    terminal_input_for_agent(&mgr, "sn-4", &ctrl_enter(), true).unwrap();

    assert!(mgr.draft_clean("sn-4"));
    reap(&mgr, "pty-sn-4");
}

#[test]
fn claude_code_plain_enter_still_sends_a_carriage_return() {
    let mgr = PtyManager::new();
    let captured = session(&mgr, "sn-5", "pty-sn-5", b"");

    terminal_input_for_agent(
        &mgr,
        "sn-5",
        &key("Enter", false, false, false, false),
        true,
    )
    .unwrap();

    assert_eq!(drain(&captured), b"\r");
    reap(&mgr, "pty-sn-5");
}
