use super::*;
use serde_json::{Value, json};

#[test]
fn no_file_yields_json_with_the_level() {
    let out = notification_level_patch(None, "all").unwrap();
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["notification_level"], json!("all"));
}

#[test]
fn invalid_json_is_an_error_not_a_reset() {
    assert!(notification_level_patch(Some("{ not json"), "all").is_err());
}

#[test]
fn unknown_keys_survive_and_only_the_level_changes() {
    let raw =
        r#"{"future_key":1,"theme":"dark","nested":{"a":[1,2]},"notification_level":"waiting"}"#;
    let out = notification_level_patch(Some(raw), "none").unwrap();
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["future_key"], json!(1));
    assert_eq!(v["theme"], json!("dark"));
    assert_eq!(v["nested"], json!({"a":[1,2]}));
    assert_eq!(v["notification_level"], json!("none"));
    assert_eq!(v.as_object().unwrap().len(), 4);
}

#[test]
fn unknown_level_is_an_error() {
    assert!(notification_level_patch(Some("{}"), "loud").is_err());
    assert!(notification_level_patch(None, "loud").is_err());
}

#[test]
fn desktop_send_blocked_only_when_backend_reports_focus() {
    assert!(!desktop_send_allowed(Some(true)));
    assert!(desktop_send_allowed(Some(false)));
    assert!(desktop_send_allowed(None));
}
