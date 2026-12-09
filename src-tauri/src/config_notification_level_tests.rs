use super::*;

fn level_from(json: serde_json::Value) -> NotificationLevel {
    serde_json::from_value::<Config>(json)
        .unwrap()
        .notification_level
}

#[test]
fn notification_level_defaults_to_waiting_when_absent() {
    assert_eq!(
        level_from(serde_json::json!({})),
        NotificationLevel::Waiting
    );
}

#[test]
fn notification_level_reads_waiting_for_unknown_value() {
    let v = serde_json::json!({ "notification_level": "loud" });
    assert_eq!(level_from(v), NotificationLevel::Waiting);
}

#[test]
fn config_default_has_waiting() {
    assert_eq!(
        Config::default().notification_level,
        NotificationLevel::Waiting
    );
}

#[test]
fn notification_level_round_trips_lowercase_names() {
    for (name, level) in [
        ("all", NotificationLevel::All),
        ("waiting", NotificationLevel::Waiting),
        ("none", NotificationLevel::None),
    ] {
        assert_eq!(
            level_from(serde_json::json!({ "notification_level": name })),
            level
        );
        assert_eq!(
            serde_json::to_value(level).unwrap(),
            serde_json::json!(name)
        );
    }
}
