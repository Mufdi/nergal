use super::deliver_prompt_tests::{CapturedWriter, instance_with_captured_writer, reap, register};
use super::*;
use crate::agents::codex::launch_rename::InputKind;
use crate::terminal::kitty_keyboard_tests::ev;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

static NEXT: AtomicUsize = AtomicUsize::new(0);

// The hack path writes through the instance writer and the terminal encoder through the
// session writer, so both feed one capture and the test sees what the agent would receive.
fn press(
    init: &[u8],
    claude_code: bool,
    kitty_keyboard: bool,
    event: &TerminalKeyEvent,
) -> (Vec<u8>, bool) {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let (sid, pty) = (format!("kk-{n}"), format!("pty-kk-{n}"));
    let mgr = PtyManager::new();
    let (mut instance, captured) = instance_with_captured_writer();
    let mut terminal_session = TerminalSession::with_config_and_pixels(
        80,
        24,
        None,
        None,
        Box::new(captured.clone()),
        NergalTerminalConfig::new().with_kitty_keyboard(kitty_keyboard),
    );
    terminal_session.advance_bytes(init);
    instance.terminal = TerminalHandle::new(terminal_session);
    register(&mgr, &sid, &pty, instance);
    mgr.note_input(&sid, InputKind::Edit);

    terminal_input_for_agent(&mgr, &sid, event, claude_code).unwrap();

    let got = settle(&captured);
    let draft_clean = mgr.draft_clean(&sid);
    reap(&mgr, &pty);
    (got, draft_clean)
}

fn settle(captured: &CapturedWriter) -> Vec<u8> {
    let deadline = Instant::now() + Duration::from_millis(500);
    while captured.bytes().is_empty() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
    }
    std::thread::sleep(Duration::from_millis(50));
    captured.bytes()
}

type Row = (&'static str, &'static str, &'static str, &'static str);

const P1: Row = ("P1 Shift+Enter", "Enter", "Enter", "s");
const P2: Row = ("P2 Ctrl+Enter", "Enter", "Enter", "c");
const P3: Row = ("P3 Ctrl+NumpadEnter", "NumpadEnter", "Enter", "c");
const P4: Row = ("P4 Ctrl+Backspace", "Backspace", "Backspace", "c");

fn failures(
    init: &[u8],
    claude_code: bool,
    kitty_keyboard: bool,
    cases: &[(Row, &[u8])],
) -> Vec<String> {
    cases
        .iter()
        .filter_map(|((name, code, key, mods), want)| {
            let (got, _) = press(init, claude_code, kitty_keyboard, &ev(code, key, mods));
            (got != *want).then(|| {
                format!(
                    "{name}: got {:?}, want {:?}",
                    String::from_utf8_lossy(&got),
                    String::from_utf8_lossy(want)
                )
            })
        })
        .collect()
}

#[test]
fn a_shell_at_flags_zero_keeps_the_line_feed_hack_and_legacy_chords() {
    let cases: [(Row, &[u8]); 4] = [(P1, b"\n"), (P2, b"\r"), (P3, b"\r"), (P4, b"\x17")];
    assert_eq!(failures(b"", false, true, &cases), Vec::<String>::new());
}

#[test]
fn claude_code_at_flags_zero_keeps_both_hacks() {
    let cases: [(Row, &[u8]); 4] = [
        (P1, b"\n"),
        (P2, b"\x1b[27;5;13~"),
        (P3, b"\x1b[27;5;13~"),
        (P4, b"\x17"),
    ];
    assert_eq!(failures(b"", true, true, &cases), Vec::<String>::new());
}

#[test]
fn claude_code_at_flags_2_keeps_both_hacks_because_kitty_keys_are_not_active() {
    let cases: [(Row, &[u8]); 4] = [
        (P1, b"\n"),
        (P2, b"\x1b[27;5;13~"),
        (P3, b"\x1b[27;5;13~"),
        (P4, b"\x17"),
    ];
    assert_eq!(
        failures(b"\x1b[>2u", true, true, &cases),
        Vec::<String>::new()
    );
}

#[test]
fn claude_code_at_flags_5_gets_kitty_forms_and_neither_hack_fires() {
    let cases: [(Row, &[u8]); 4] = [
        (P1, b"\x1b[13;2u"),
        (P2, b"\x1b[13;5u"),
        (P3, b"\x1b[13;5u"),
        (P4, b"\x1b[127;5u"),
    ];
    assert_eq!(
        failures(b"\x1b[>5u", true, true, &cases),
        Vec::<String>::new()
    );
}

#[test]
fn a_shell_at_flags_5_gets_kitty_forms() {
    let cases: [(Row, &[u8]); 4] = [
        (P1, b"\x1b[13;2u"),
        (P2, b"\x1b[13;5u"),
        (P3, b"\x1b[13;5u"),
        (P4, b"\x1b[127;5u"),
    ];
    assert_eq!(
        failures(b"\x1b[>5u", false, true, &cases),
        Vec::<String>::new()
    );
}

#[test]
fn with_the_kill_switch_a_push_changes_nothing_for_a_shell() {
    let cases: [(Row, &[u8]); 2] = [(P2, b"\r"), (P1, b"\n")];
    assert_eq!(
        failures(b"\x1b[>5u", false, false, &cases),
        Vec::<String>::new()
    );
}

#[test]
fn with_the_kill_switch_a_push_changes_nothing_for_claude_code() {
    let cases: [(Row, &[u8]); 1] = [(P2, b"\x1b[27;5;13~")];
    assert_eq!(
        failures(b"\x1b[>5u", true, false, &cases),
        Vec::<String>::new()
    );
}

#[test]
fn claude_code_ctrl_enter_still_counts_as_a_submit_at_flags_zero_and_five() {
    let ctrl_enter = ev("Enter", "Enter", "c");
    let at_zero = press(b"", true, true, &ctrl_enter).1;
    let at_five = press(b"\x1b[>5u", true, true, &ctrl_enter).1;
    assert_eq!((at_zero, at_five), (true, true));
}

fn shared_sink() -> (SharedWriter, CapturedWriter) {
    let captured = CapturedWriter::default();
    let writer: SharedWriter = Arc::new(Mutex::new(Box::new(captured.clone())));
    (writer, captured)
}

fn wait_for_bytes(captured: &CapturedWriter, window: Duration) -> Vec<u8> {
    let deadline = Instant::now() + window;
    while captured.bytes().is_empty() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    captured.bytes()
}

#[test]
fn an_app_session_built_with_the_default_config_answers_the_kitty_query() {
    let (writer, captured) = shared_sink();
    let mut session =
        build_terminal_session_with_config(80, 24, None, None, writer, NergalTerminalConfig::new());
    session.advance_bytes(b"\x1b[?u");
    assert_eq!(
        wait_for_bytes(&captured, Duration::from_secs(3)),
        b"\x1b[?0u"
    );
}

#[test]
fn an_app_session_built_with_the_kill_switch_stays_silent_on_the_kitty_query() {
    let (writer, captured) = shared_sink();
    let mut session = build_terminal_session_with_config(
        80,
        24,
        None,
        None,
        writer,
        NergalTerminalConfig::new().with_kitty_keyboard(false),
    );
    session.advance_bytes(b"\x1b[>5u\x1b[?u");
    assert_eq!(
        wait_for_bytes(&captured, Duration::from_millis(500)),
        Vec::<u8>::new()
    );
}
