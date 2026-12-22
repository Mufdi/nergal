use serde_json::{Value, json};

use super::args_summary;

fn summary(command: &str, args: Value) -> Value {
    serde_json::from_str(&args_summary(command, &args)).expect("the summary is compact JSON")
}

#[test]
fn conflict_resolve_masks_the_merged_content() {
    let out = summary(
        "conflict.resolve",
        json!({"path": ".env", "merged": "SECRET_TOKEN=abcdef"}),
    );

    assert_eq!(out, json!({"path": ".env", "merged": "***(19 bytes)"}));
}

#[test]
fn another_command_keeps_a_merged_argument_readable() {
    let out = summary("session.create-worktree", json!({"merged": "ok"}));

    assert_eq!(out, json!({"merged": "ok"}));
}
