use super::*;
use crate::mcp::CallerInfo;
use serde_json::json;

fn summary(command: &str, args: Value) -> Value {
    serde_json::from_str(&args_summary(command, &args)).expect("the summary is compact JSON")
}

#[test]
fn secret_looking_values_are_redacted() {
    let out = args_summary(
        "session.create-worktree",
        &json!({"api_key": "sk-123", "prompt": "hola"}),
    );

    assert_eq!(out, r#"{"api_key":"***","prompt":"hola"}"#);
}

#[test]
fn long_strings_are_cut_to_80_characters_plus_an_ellipsis() {
    let long = "a".repeat(300);

    let out = summary("session.create-worktree", json!({ "prompt": long }));

    assert_eq!(out["prompt"], json!(format!("{}…", "a".repeat(80))));
}

#[test]
fn the_value_of_a_secret_looking_setting_is_redacted() {
    let secret = summary(
        "settings.set",
        json!({"key": "summary.api_key", "value": "sk-123"}),
    );
    let plain = summary(
        "settings.set",
        json!({"key": "claude_binary", "value": "/opt/x"}),
    );

    assert_eq!(secret, json!({"key": "summary.api_key", "value": "***"}));
    assert_eq!(plain, json!({"key": "claude_binary", "value": "/opt/x"}));
}

#[test]
fn setting_names_stay_readable_in_settings_get_and_set() {
    let get = summary("settings.get", json!({"key": "keyboard_ownership"}));
    let set = summary(
        "settings.set",
        json!({"key": "keymap_overrides", "value": {}}),
    );

    assert_eq!(get, json!({"key": "keyboard_ownership"}));
    assert_eq!(set, json!({"key": "keymap_overrides", "value": {}}));
}

#[test]
fn a_key_argument_of_another_command_is_masked() {
    let out = summary("theme.set", json!({"key": "abc"}));

    assert_eq!(out, json!({"key": "***"}));
}

#[test]
fn names_are_split_on_separators_before_matching() {
    let out = summary(
        "session.create-worktree",
        json!({"my-token": "v", "a.secret.b": "v", "keyboard_ownership": "v", "Password": "v"}),
    );

    assert_eq!(out["my-token"], json!("***"));
    assert_eq!(out["a.secret.b"], json!("***"));
    assert_eq!(out["Password"], json!("***"));
    assert_eq!(out["keyboard_ownership"], json!("v"));
}

#[test]
fn the_whole_summary_stays_within_400_characters() {
    let mut args = serde_json::Map::new();
    for n in 0..40 {
        args.insert(format!("argument_{n}"), json!("x".repeat(70)));
    }

    let out = args_summary("session.create-worktree", &Value::Object(args));

    assert!(
        out.chars().count() <= 400,
        "{} characters",
        out.chars().count()
    );
}

#[test]
fn an_unknown_command_name_is_bounded_to_64_characters_without_raw_control_characters() {
    let with_newline = format!("{}\n", "x".repeat(10_000));
    let without_newline = "x".repeat(10_000);

    for name in [with_newline, without_newline] {
        let out = bounded_command(&name);
        assert_eq!(out.chars().count(), 64);
        assert!(!out.contains('\n'));
    }
}

#[test]
fn control_characters_in_a_command_name_are_escaped() {
    let out = bounded_command("ab\ncd\u{1b}[31m");

    assert!(!out.chars().any(char::is_control));
    assert!(out.starts_with("ab"));
}

#[test]
fn a_caller_label_of_300_characters_is_cut_to_80() {
    let label = "l".repeat(300);

    assert_eq!(bounded_label(&label).chars().count(), 80);
    let caller = CallerInfo::new(Some("S1".into()), label, Some(10));
    assert_eq!(caller.label.chars().count(), 80);
}
