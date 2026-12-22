use super::deliver_prompt_tests::{CapturedWriter, instance_with_captured_writer, reap, register};
use super::*;
use crate::agents::codex::launch_rename::InputKind;
use crate::agents::state::AgentRuntimeState;
use std::time::Duration;

fn session(mgr: &PtyManager, sid: &str, pty: &str, init: &[u8]) {
    let (instance, _captured) = instance_with_captured_writer();
    instance
        .terminal
        .session
        .lock()
        .unwrap()
        .advance_bytes(init);
    register(mgr, sid, pty, instance);
}

fn dirty(mgr: &PtyManager, sid: &str) {
    mgr.note_input(sid, InputKind::Edit);
    assert!(!mgr.draft_clean(sid), "precondition: the draft is dirty");
}

fn key(code: &str, shift: bool) -> TerminalKeyEvent {
    TerminalKeyEvent {
        code: code.to_string(),
        key: String::new(),
        text: None,
        ctrl: false,
        shift,
        alt: false,
        meta: false,
    }
}

#[test]
fn only_a_fresh_codex_launch_without_a_resume_request_arms_the_rename() {
    assert!(should_arm_rename(true, None, None));
    assert!(!should_arm_rename(true, Some("resume_pick"), None));
    assert!(!should_arm_rename(true, None, Some("conv-1")));
    assert!(!should_arm_rename(false, None, None));
}

#[tokio::test]
async fn deliver_prompt_leaves_the_draft_clean_after_its_paste_and_submit() {
    let mgr = PtyManager::new();
    session(&mgr, "di-1", "pty-1", b"");
    dirty(&mgr, "di-1");

    deliver_prompt(&mgr, "di-1", "hello", Duration::from_millis(10))
        .await
        .unwrap();

    assert!(mgr.draft_clean("di-1"));
    reap(&mgr, "pty-1");
}

#[test]
fn nergal_s_own_pastes_follow_the_same_rule() {
    let mgr = PtyManager::new();
    session(&mgr, "di-2", "pty-2", b"");

    paste_to_session(&mgr, "di-2", "hello", false).unwrap();
    assert!(!mgr.draft_clean("di-2"));

    submit_to_session(&mgr, "di-2").unwrap();
    assert!(mgr.draft_clean("di-2"));
    reap(&mgr, "pty-2");
}

#[test]
fn raw_session_writes_classify_by_whether_they_end_in_a_carriage_return() {
    let mgr = PtyManager::new();
    session(&mgr, "di-3", "pty-3", b"");

    write_session_data(&mgr, "di-3", "x").unwrap();
    assert!(!mgr.draft_clean("di-3"));

    write_session_data(&mgr, "di-3", "x\r").unwrap();
    assert!(mgr.draft_clean("di-3"));
    reap(&mgr, "pty-3");
}

#[test]
fn a_user_paste_dirties_the_draft() {
    let mgr = PtyManager::new();
    session(&mgr, "di-4", "pty-4", b"");

    terminal_paste_inner(&mgr, "di-4", "text").unwrap();

    assert!(!mgr.draft_clean("di-4"));
    reap(&mgr, "pty-4");
}

fn session_capturing_terminal_writes(
    mgr: &PtyManager,
    sid: &str,
    pty: &str,
    init: &[u8],
) -> CapturedWriter {
    let (mut instance, captured) = instance_with_captured_writer();
    let mut terminal_session = TerminalSession::new(80, 24, Box::new(captured.clone()));
    terminal_session.advance_bytes(init);
    instance.terminal = TerminalHandle::new(terminal_session);
    register(mgr, sid, pty, instance);
    captured
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

// The terminal writes through a separate queue thread, so the bytes land after the call returns.
fn wait_for_bytes(captured: &CapturedWriter, ready: impl Fn(&[u8]) -> bool) -> Vec<u8> {
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    loop {
        let bytes = captured.bytes();
        if ready(&bytes) || std::time::Instant::now() >= deadline {
            return bytes;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn scroll_and_mouse_writes_dirty_the_draft() {
    let mgr = PtyManager::new();
    let alt = session_capturing_terminal_writes(&mgr, "di-5-alt", "pty-5a", b"\x1b[?1049h");
    session(&mgr, "di-5-main", "pty-5m", b"");

    terminal_scroll_inner(&mgr, "di-5-alt", 1, 0, 0).unwrap();
    terminal_scroll_inner(&mgr, "di-5-main", 1, 0, 0).unwrap();

    let written = wait_for_bytes(&alt, |b| contains(b, b"\x1b[A"));
    std::thread::sleep(Duration::from_millis(50));
    let written = [written, alt.bytes()]
        .into_iter()
        .max_by_key(Vec::len)
        .unwrap();
    assert!(!written.is_empty(), "the wheel tick reaches the agent");
    assert!(
        written.len().is_multiple_of(3) && written.chunks(3).all(|c| c == b"\x1b[A"),
        "wheel up without reporting is repeats of the cursor-up key, got {written:?}"
    );
    assert!(!mgr.draft_clean("di-5-alt"));
    assert!(mgr.draft_clean("di-5-main"));
    reap(&mgr, "pty-5a");
    reap(&mgr, "pty-5m");
}

#[test]
fn wheel_and_click_with_mouse_reporting_on_keep_the_draft_empty() {
    let mgr = PtyManager::new();
    let captured = session_capturing_terminal_writes(
        &mgr,
        "di-6-on",
        "pty-6a",
        b"\x1b[?1049h\x1b[?1000h\x1b[?1006h",
    );
    session(&mgr, "di-6-off", "pty-6b", b"");
    session(&mgr, "di-6-move", "pty-6c", b"\x1b[?1000h");
    let mods = MouseModsWire::default();

    terminal_scroll_inner(&mgr, "di-6-on", 1, 10, 5).unwrap();
    let got = wait_for_bytes(&captured, |b| contains(b, b"\x1b[<64;11;6M"));
    assert!(
        contains(&got, b"\x1b[<64;11;6M"),
        "the wheel is reported as a mouse event, got {got:?}"
    );
    assert!(
        mgr.draft_clean("di-6-on"),
        "a reported wheel tick is not an edit"
    );

    terminal_mouse_button_inner(&mgr, "di-6-on", "left", "press", 10, 5, &mods).unwrap();
    let got = wait_for_bytes(&captured, |b| contains(b, b"\x1b[<0;11;6M"));
    assert!(
        contains(&got, b"\x1b[<0;11;6M"),
        "the click is reported as a mouse event, got {got:?}"
    );
    assert!(
        mgr.draft_clean("di-6-on"),
        "a reported click is not an edit"
    );

    terminal_mouse_button_inner(&mgr, "di-6-off", "left", "press", 1, 1, &mods).unwrap();
    terminal_mouse_button_inner(&mgr, "di-6-move", "none", "move", 1, 1, &mods).unwrap();
    assert!(mgr.draft_clean("di-6-off"));
    assert!(mgr.draft_clean("di-6-move"));
    reap(&mgr, "pty-6a");
    reap(&mgr, "pty-6b");
    reap(&mgr, "pty-6c");
}

#[test]
fn a_dirty_draft_stays_dirty_after_a_click() {
    let mgr = PtyManager::new();
    session(&mgr, "di-8", "pty-8", b"\x1b[?1000h");
    dirty(&mgr, "di-8");

    terminal_mouse_button_inner(
        &mgr,
        "di-8",
        "left",
        "press",
        1,
        1,
        &MouseModsWire::default(),
    )
    .unwrap();

    assert!(!mgr.draft_clean("di-8"));
    reap(&mgr, "pty-8");
}

#[test]
fn a_bare_enter_cleans_the_draft_and_editing_keys_dirty_it() {
    let mgr = PtyManager::new();
    session(&mgr, "di-7", "pty-7", b"");
    dirty(&mgr, "di-7");

    terminal_input_inner(&mgr, "di-7", &key("Enter", false)).unwrap();
    assert!(mgr.draft_clean("di-7"));

    terminal_input_inner(&mgr, "di-7", &key("KeyA", false)).unwrap();
    assert!(!mgr.draft_clean("di-7"));

    terminal_input_inner(&mgr, "di-7", &key("Enter", false)).unwrap();
    terminal_input_inner(&mgr, "di-7", &key("Enter", true)).unwrap();
    assert!(
        !mgr.draft_clean("di-7"),
        "Shift+Enter writes into the draft"
    );
    reap(&mgr, "pty-7");
}

#[test]
fn a_lone_modifier_key_leaves_the_draft_state_unchanged() {
    let mgr = PtyManager::new();
    session(&mgr, "di-8", "pty-8", b"");
    dirty(&mgr, "di-8");

    terminal_input_inner(&mgr, "di-8", &key("ShiftLeft", true)).unwrap();

    assert!(!mgr.draft_clean("di-8"));
    reap(&mgr, "pty-8");
}

#[test]
fn input_on_an_aux_shell_or_an_unknown_session_is_not_tracked() {
    let mgr = PtyManager::new();

    mgr.note_input("di-9::shell", InputKind::Edit);
    mgr.note_input("di-9-unknown", InputKind::Edit);

    assert!(mgr.draft_clean("di-9::shell"));
    assert!(mgr.draft_clean("di-9-unknown"));
}

#[test]
fn closing_the_pty_disarms_the_entry_and_forgets_the_draft_flag() {
    let (mgr, agents) = (PtyManager::new(), AgentRuntimeState::bootstrap().unwrap());
    session(&mgr, "di-10", "pty-10", b"");
    agents.mark_live("di-10", "pty-10");
    agents.arm_launch_rename("di-10", "pty-10");
    assert!(agents.launch_renames.contains_key("di-10"));
    dirty(&mgr, "di-10");

    kill_session_pty_inner(&mgr, &agents, "di-10").unwrap();

    assert!(!agents.launch_renames.contains_key("di-10"));
    assert!(mgr.draft_clean("di-10"));
}

#[test]
fn draft_state_follows_the_last_input() {
    let mgr = PtyManager::new();
    session(&mgr, "di-11", "pty-11", b"");

    terminal_input_inner(&mgr, "di-11", &key("KeyA", false)).unwrap();
    terminal_input_inner(&mgr, "di-11", &key("KeyB", false)).unwrap();
    terminal_input_inner(&mgr, "di-11", &key("Enter", false)).unwrap();
    assert!(mgr.draft_clean("di-11"));

    terminal_input_inner(&mgr, "di-11", &key("Enter", true)).unwrap();
    assert!(!mgr.draft_clean("di-11"));
    reap(&mgr, "pty-11");
}

#[test]
fn lone_modifier_keys_do_not_dirty_the_draft() {
    let mgr = PtyManager::new();
    session(&mgr, "di-12", "pty-12", b"");
    assert!(mgr.draft_clean("di-12"));

    terminal_input_inner(&mgr, "di-12", &key("ShiftLeft", true)).unwrap();

    assert!(mgr.draft_clean("di-12"));
    reap(&mgr, "pty-12");
}

#[test]
fn mouse_without_reporting_does_not_dirty_the_draft() {
    let mgr = PtyManager::new();
    session(&mgr, "di-13", "pty-13", b"");
    let mods = MouseModsWire::default();

    terminal_mouse_button_inner(&mgr, "di-13", "left", "press", 1, 1, &mods).unwrap();
    terminal_mouse_button_inner(&mgr, "di-13", "none", "move", 2, 2, &mods).unwrap();

    assert!(mgr.draft_clean("di-13"));
    reap(&mgr, "pty-13");
}

#[test]
fn a_teardown_removes_the_pending_rename() {
    let (mgr, agents) = (PtyManager::new(), AgentRuntimeState::bootstrap().unwrap());
    session(&mgr, "di-14", "pty-14", b"");
    agents.mark_live("di-14", "p1");
    agents.arm_launch_rename("di-14", "p1");
    agents.note_launch_stop("di-14");
    assert!(agents.launch_rename_eligible("di-14"));

    kill_session_pty_inner(&mgr, &agents, "di-14").unwrap();
    assert!(!agents.launch_renames.contains_key("di-14"));

    agents.mark_live("di-14", "p2");
    agents.arm_launch_rename("di-14", "p2");

    assert!(agents.launch_renames.contains_key("di-14"));
    assert!(
        !agents.launch_rename_eligible("di-14"),
        "needs its own first Stop"
    );
}
