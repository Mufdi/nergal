use super::deliver_prompt_tests::{CapturedWriter, instance_with_captured_writer, reap, register};
use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn key(code: &str, key: &str) -> TerminalKeyEvent {
    TerminalKeyEvent {
        code: code.into(),
        key: key.into(),
        text: (key.chars().count() == 1).then(|| key.to_string()),
        ctrl: false,
        shift: false,
        alt: false,
        meta: false,
    }
}

// Key bytes go through the session writer and paste bytes through the instance writer, so both
// point at one capture.
fn scrolled_session(session_id: &str, offset: usize) -> (PtyManager, String, CapturedWriter) {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let pty = format!("pty-scroll-{n}");
    let mgr = PtyManager::new();
    let (mut instance, captured) = instance_with_captured_writer();
    let mut session = TerminalSession::new(80, 24, Box::new(captured.clone()));
    for i in 0..100 {
        session.advance_bytes(format!("line {i}\r\n").as_bytes());
    }
    session.grid_snapshot();
    session.set_scroll_offset(offset);
    assert_eq!(session.scroll_offset(), offset);
    instance.terminal = TerminalHandle::new(session);
    register(&mgr, session_id, &pty, instance);
    (mgr, pty, captured)
}

fn offset_of(mgr: &PtyManager, pty: &str) -> usize {
    mgr.instances.lock().unwrap()[pty]
        .terminal
        .session
        .lock()
        .unwrap()
        .scroll_offset()
}

fn settle(captured: &CapturedWriter) -> Vec<u8> {
    let deadline = Instant::now() + Duration::from_millis(500);
    while captured.bytes().is_empty() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
    }
    captured.bytes()
}

#[test]
fn typing_while_scrolled_back_returns_to_the_live_bottom_in_an_agent_pane() {
    let (mgr, pty, captured) = scrolled_session("agent-scroll", 30);

    terminal_input_for_agent(&mgr, "agent-scroll", &key("KeyE", "e"), true).unwrap();

    assert_eq!(offset_of(&mgr, &pty), 0);
    assert_eq!(settle(&captured), b"e");
    reap(&mgr, &pty);
}

#[test]
fn typing_while_scrolled_back_returns_to_the_live_bottom_in_a_shell_pane() {
    let (mgr, pty, captured) = scrolled_session("sess::shell-1", 30);

    terminal_input_for_agent(&mgr, "sess::shell-1", &key("KeyE", "e"), false).unwrap();

    assert_eq!(offset_of(&mgr, &pty), 0);
    assert_eq!(settle(&captured), b"e");
    reap(&mgr, &pty);
}

#[test]
fn typing_while_scrolled_back_returns_to_the_live_bottom_for_a_direct_write() {
    let (mgr, pty, captured) = scrolled_session("sess::quake-1", 30);
    let mut shift_enter = key("Enter", "Enter");
    shift_enter.shift = true;

    terminal_input_for_agent(&mgr, "sess::quake-1", &shift_enter, false).unwrap();

    assert_eq!(offset_of(&mgr, &pty), 0);
    assert_eq!(settle(&captured), b"\n");
    reap(&mgr, &pty);
}

#[test]
fn a_paste_while_scrolled_back_returns_to_the_live_bottom() {
    let (mgr, pty, captured) = scrolled_session("sess::shell-2", 30);

    terminal_paste_inner(&mgr, "sess::shell-2", "echo typed").unwrap();

    assert_eq!(offset_of(&mgr, &pty), 0);
    assert_eq!(settle(&captured), b"echo typed");
    reap(&mgr, &pty);
}

#[test]
fn typing_at_the_live_bottom_keeps_the_offset_at_zero() {
    let (mgr, pty, captured) = scrolled_session("agent-bottom", 0);

    terminal_input_for_agent(&mgr, "agent-bottom", &key("KeyE", "e"), false).unwrap();

    assert_eq!(offset_of(&mgr, &pty), 0);
    assert_eq!(settle(&captured), b"e");
    reap(&mgr, &pty);
}
