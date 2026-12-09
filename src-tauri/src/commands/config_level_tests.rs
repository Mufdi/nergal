use super::*;
use serde_json::json;

#[test]
fn writes_only_notification_level() {
    let before = json!({ "notification_level": "waiting", "theme": "dark", "nested": { "a": 1 } });
    let after = apply_notification_level(before.clone(), "none").unwrap();
    assert_eq!(after["notification_level"], json!("none"));
    assert_eq!(after["theme"], before["theme"]);
    assert_eq!(after["nested"], before["nested"]);
    assert_eq!(
        after.as_object().unwrap().len(),
        before.as_object().unwrap().len()
    );
}

#[test]
fn adds_key_when_absent() {
    let after = apply_notification_level(json!({ "theme": "dark" }), "all").unwrap();
    assert_eq!(after["notification_level"], json!("all"));
    assert_eq!(after["theme"], json!("dark"));
}

#[test]
fn rejects_unknown_level() {
    assert!(apply_notification_level(json!({}), "loud").is_err());
}
