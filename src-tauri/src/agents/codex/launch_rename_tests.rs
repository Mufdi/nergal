use super::launch_rename::{InputKind, LaunchRename, classify_bytes, classify_key, rename_text};
use crate::agents::clean_session_name;

#[test]
fn the_rename_waits_for_a_completed_turn_of_the_live_pty() {
    let mut state = LaunchRename::arm("pty-1");
    assert!(!state.eligible(Some("pty-1")), "no Stop yet");

    state.note_stop(Some("pty-1"));

    assert!(state.eligible(Some("pty-1")));
    assert!(!state.eligible(Some("pty-2")), "another PTY is live now");
    assert!(!state.eligible(None), "no live PTY");
}

#[test]
fn a_late_stop_of_an_earlier_launch_never_completes_the_turn() {
    let mut state = LaunchRename::arm("pty-2");

    state.note_stop(Some("pty-1"));
    state.note_stop(None);

    assert!(!state.eligible(Some("pty-2")));
}

#[test]
fn a_bare_enter_submits_and_any_other_enter_edits() {
    assert_eq!(
        classify_key("Enter", false, false, false, false),
        InputKind::Submit
    );
    assert_eq!(
        classify_key("NumpadEnter", false, false, false, false),
        InputKind::Submit
    );
    assert_eq!(
        classify_key("Enter", true, false, false, false),
        InputKind::Edit
    );
}

#[test]
fn a_lone_modifier_key_is_ignored_and_a_letter_edits() {
    for code in [
        "ShiftLeft",
        "ShiftRight",
        "ControlLeft",
        "ControlRight",
        "AltLeft",
        "AltRight",
        "MetaLeft",
        "MetaRight",
        "CapsLock",
    ] {
        assert_eq!(
            classify_key(code, true, true, true, true),
            InputKind::Ignore,
            "{code}"
        );
    }
    assert_eq!(
        classify_key("KeyA", false, false, false, false),
        InputKind::Edit
    );
}

#[test]
fn written_bytes_classify_by_their_last_byte_and_a_bracketed_paste_edits() {
    assert_eq!(classify_bytes(b""), InputKind::Ignore);
    assert_eq!(classify_bytes(b"x\r"), InputKind::Submit);
    assert_eq!(classify_bytes(b"x"), InputKind::Edit);
    assert_eq!(classify_bytes(b"\x1b[200~x\x1b[201~"), InputKind::Edit);
}

#[test]
fn a_session_name_is_cleaned_of_control_characters_and_keeps_inner_spaces_and_non_ascii() {
    assert_eq!(
        clean_session_name(Some("  fix login ñ ")),
        Some("fix login ñ".to_string())
    );
    assert_eq!(
        clean_session_name(Some("\ta\r\nb\x1bc ")),
        Some("abc".to_string())
    );
    assert_eq!(clean_session_name(Some("")), None);
    assert_eq!(clean_session_name(Some(" \r\n\t ")), None);
}

#[test]
fn the_rename_text_is_the_slash_command_without_a_submit() {
    assert_eq!(
        rename_text(Some("  fix login\r\n")),
        Some("/rename fix login".to_string())
    );
}

#[test]
fn a_missing_or_blank_name_has_no_rename_text() {
    assert_eq!(rename_text(None), None);
    assert_eq!(rename_text(Some("")), None);
    assert_eq!(rename_text(Some(" \r ")), None);
}

#[test]
fn an_escape_sequence_in_the_name_never_reaches_the_rename_text() {
    let text = rename_text(Some("a\x1b[201~b\u{9b}c")).unwrap_or_default();

    assert!(text.starts_with("/rename a"), "got {text:?}");
    assert!(!text.contains('\x1b'));
    assert!(!text.contains('\u{9b}'));
}
