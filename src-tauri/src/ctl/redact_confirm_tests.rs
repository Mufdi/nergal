use super::*;
use serde_json::json;

#[test]
fn control_and_bidi_characters_never_survive_in_a_label() {
    let label = "api\u{202E}fix\n\u{0007}\u{200B}\u{2066}x";

    assert_eq!(bounded_label(label), "apifixx");
}

#[test]
fn escalation_fields_come_before_free_text_in_the_confirm_body() {
    let args = json!({
        "prompt": "a".repeat(5000),
        "launch_options": {"startup_command": "make deploy", "permission_preset": "bypass"},
        "branch_name": "b",
    });

    let text = confirm_args(&args);

    let launch = text.find("launch_options").unwrap();
    let preset = text.find("permission_preset").unwrap();
    let command = text.find("startup_command").unwrap();
    assert!(preset < command, "{text}");
    assert!(launch < text.find("prompt").unwrap(), "{text}");
    assert!(launch < text.find("branch_name").unwrap(), "{text}");
}

#[test]
fn free_text_is_truncated_but_an_escalation_command_is_shown_longer() {
    let long = "z".repeat(5000);
    let args = json!({"prompt": long, "launch_options": {"startup_command": "x".repeat(400)}});

    let text = confirm_args(&args);

    assert!(
        text.contains(&"x".repeat(400)),
        "the command stays readable"
    );
    assert!(!text.contains(&"z".repeat(300)), "the prompt is cut");
    assert!(text.chars().count() <= 1500);
}

#[test]
fn bidi_and_control_characters_in_values_are_shown_escaped() {
    let text = confirm_args(&json!({"prompt": "ok\u{202E}evil\u{0007}"}));

    assert!(!text.contains('\u{202E}'));
    assert!(!text.contains('\u{0007}'));
    assert!(text.contains("\\u{202e}"), "{text}");
}

#[test]
fn a_non_object_argument_still_renders() {
    assert_eq!(confirm_args(&json!("hi")), "\"hi\"");
}
