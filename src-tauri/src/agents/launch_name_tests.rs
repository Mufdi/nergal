use super::{clean_session_name, launch_session_name};

#[test]
fn clean_session_name_strips_controls_and_trims() {
    assert_eq!(
        clean_session_name(Some("  fix login ñ ")).as_deref(),
        Some("fix login ñ")
    );
    assert_eq!(
        clean_session_name(Some("  a\r\nb\tc\u{1b}  ")).as_deref(),
        Some("abc")
    );
    assert_eq!(clean_session_name(Some(" \r ")), None);
    assert_eq!(clean_session_name(Some("")), None);
    assert_eq!(clean_session_name(None), None);
}

#[test]
fn launch_name_skips_the_picker_and_the_placeholder() {
    assert_eq!(launch_session_name(Some("fix"), None), Some("fix"));
    assert_eq!(
        launch_session_name(Some("fix"), Some("aaaa-1111")),
        Some("fix")
    );
    assert_eq!(launch_session_name(Some("fix"), Some("resume_pick")), None);
    assert_eq!(launch_session_name(Some("New session"), None), None);
    assert_eq!(launch_session_name(None, None), None);
}
