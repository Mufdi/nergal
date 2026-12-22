use super::*;
use serde_json::json;

#[test]
fn ideographic_space_braille_blank_and_tab_are_all_visible() {
    let shown = strict("a\u{3000}b\u{2800}c\td");
    assert_eq!(shown, "a\\u{3000}b\\u{2800}c\\td");
}

#[test]
fn a_run_of_spaces_is_spelled_out_but_a_single_space_stays() {
    assert_eq!(strict("a b"), "a b");
    assert_eq!(strict("a  b"), "a\\x20\\x20b");
    assert_eq!(strict(" lead"), "\\x20lead");
    assert_eq!(strict("tail "), "tail\\x20");
}

#[test]
fn a_backslash_cannot_forge_an_escape() {
    assert_eq!(strict("a\\u{20}b"), "a\\\\u{20}b");
}

#[test]
fn startup_command_is_never_truncated_in_the_dialog() {
    let long = "x".repeat(EXECUTING_TEXT_MAX);
    let body = confirm_args(&json!({"startup_command": long, "prompt": "p".repeat(900)}));
    assert!(body.contains(&long), "{body}");
}

#[test]
fn a_nested_startup_command_is_rendered_strictly() {
    let body = confirm_args(&json!({"launch_options": {"startup_command": "ls\u{3000}-la"}}));
    assert!(body.contains("ls\\u{3000}-la"), "{body}");
}

#[test]
fn the_value_of_an_executing_setting_is_rendered_strictly() {
    let body = confirm_args(&json!({"key": "claude_binary", "value": "/bin/a\u{2800}b"}));
    assert!(body.contains("/bin/a\\u{2800}b"), "{body}");
    let plain = confirm_args(&json!({"key": "preferred_editor", "value": "caf\u{e9}"}));
    assert!(plain.contains("caf\u{e9}"), "{plain}");
}

#[test]
fn an_executing_field_over_the_limit_is_flagged_not_cut() {
    let over = "x".repeat(EXECUTING_TEXT_MAX + 1);
    assert_eq!(
        oversized_executing_field("session.create-worktree", &json!({"startup_command": over})),
        Some("startup_command".to_string())
    );
    assert_eq!(
        oversized_executing_field(
            "session.create-worktree",
            &json!({"launch_options": {"startup_command": over}})
        ),
        Some("startup_command".to_string())
    );
    assert_eq!(
        oversized_executing_field(
            "settings.set",
            &json!({"key": "default_shell", "value": over})
        ),
        Some("default_shell".to_string())
    );
    assert_eq!(
        oversized_executing_field(
            "settings.set",
            &json!({"key": "preferred_editor", "value": over})
        ),
        None
    );
    assert_eq!(
        oversized_executing_field(
            "settings.set",
            &json!({"key": "claude_binary", "value": "x".repeat(EXECUTING_TEXT_MAX)})
        ),
        None
    );
}
