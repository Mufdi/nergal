use super::*;

fn level_from(value: serde_json::Value) -> NotificationLevel {
    serde_json::from_value::<Config>(serde_json::json!({ "notification_level": value }))
        .unwrap()
        .notification_level
}

#[test]
fn null_level_reads_waiting() {
    assert_eq!(
        level_from(serde_json::Value::Null),
        NotificationLevel::Waiting
    );
}

#[test]
fn numeric_level_reads_waiting() {
    assert_eq!(level_from(serde_json::json!(5)), NotificationLevel::Waiting);
}

#[test]
fn boolean_level_reads_waiting() {
    assert_eq!(
        level_from(serde_json::json!(true)),
        NotificationLevel::Waiting
    );
}
