use super::*;

#[test]
fn keep_sessions_in_terminal_defaults_true_when_absent_and_round_trips_false() {
    let mut v = serde_json::to_value(Config::default()).unwrap();
    v.as_object_mut()
        .unwrap()
        .remove("claude_keep_sessions_in_terminal");
    let back: Config = serde_json::from_value(v).unwrap();
    assert!(back.claude_keep_sessions_in_terminal);

    let off = Config {
        claude_keep_sessions_in_terminal: false,
        ..Config::default()
    };
    let back: Config = serde_json::from_str(&serde_json::to_string(&off).unwrap()).unwrap();
    assert!(!back.claude_keep_sessions_in_terminal);
}
