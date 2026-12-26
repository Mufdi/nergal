use serde_json::{Value, json};

use super::transcript_support::*;

/// A world with the given lines and one control line, which proves the search reads the file.
async fn world_with(mut lines: Vec<Value>) -> World {
    let world = World::new();
    lines.push(line_assistant("omega-control"));
    world.conversation("C1", lines);
    assert_eq!(world.fragments("omega-control").await, ["omega-control"]);
    world
}

#[tokio::test]
async fn a_tool_result_inside_a_user_record_gives_no_result() {
    let world = World::new();
    world.conversation(
        "C1",
        vec![
            json!({"type": "user", "toolUseResult": {"stdout": "zeta-result"},
                   "message": {"role": "user", "content": [{"type": "tool_result",
                   "tool_use_id": "t1", "content": [{"type": "text", "text": "zeta-result"}]}]}}),
            json!({"type": "user", "message": {"role": "user", "content": [
                {"type": "tool_result", "tool_use_id": "t2", "content": "zeta-nested"},
                {"type": "text", "text": "omega typed"}]}}),
        ],
    );

    assert_eq!(world.fragments("omega").await, ["omega typed"]);
    world.assert_nothing("zeta-result").await;
    world.assert_nothing("zeta-nested").await;
}

#[tokio::test]
async fn a_file_tool_input_gives_no_result() {
    let world = world_with(vec![json!({"type": "assistant", "message": {"content": [
        {"type": "tool_use", "id": "t1", "name": "Write",
         "input": {"file_path": "notes.txt", "content": "zeta-input"}}]}})])
    .await;

    world.assert_nothing("zeta-input").await;
}

#[tokio::test]
async fn thinking_gives_no_result() {
    let world = world_with(vec![json!({"type": "assistant", "message": {"content": [
        {"type": "thinking", "thinking": "zeta-think"}]}})])
    .await;

    world.assert_nothing("zeta-think").await;
}

#[tokio::test]
async fn an_attachment_gives_no_result() {
    let world = world_with(vec![
        json!({"type": "attachment", "attachment": {"type": "file", "content": "zeta-attach"}}),
    ])
    .await;

    world.assert_nothing("zeta-attach").await;
}

#[tokio::test]
async fn system_and_hook_content_gives_no_result() {
    let world = world_with(vec![
        json!({"type": "system", "content": "zeta-system"}),
        json!({"type": "attachment",
               "attachment": {"type": "hook_success", "content": "zeta-hook"}}),
    ])
    .await;

    world.assert_nothing("zeta").await;
}

#[tokio::test]
async fn marked_user_records_give_no_result() {
    let world = world_with(vec![
        json!({"type": "user", "isMeta": true, "message": {"content": "zeta-meta"}}),
        json!({"type": "user", "isSidechain": true, "message": {"content": "zeta-side"}}),
        json!({"type": "user", "isCompactSummary": true, "message": {"content": "zeta-compact"}}),
        json!({"type": "user", "isVisibleInTranscriptOnly": true,
               "message": {"content": "zeta-only"}}),
    ])
    .await;

    world.assert_nothing("zeta").await;
}

#[tokio::test]
async fn marked_assistant_records_give_no_result() {
    let marked = |flag: &str, text: &str| {
        let mut line = line_assistant(text);
        line[flag] = json!(true);
        line
    };
    let world = world_with(vec![
        marked("isMeta", "zeta-meta"),
        marked("isSidechain", "zeta-side"),
        marked("isApiErrorMessage", "zeta-error"),
    ])
    .await;

    world.assert_nothing("zeta").await;
}

#[tokio::test]
async fn injected_text_in_a_user_record_gives_no_result() {
    let world = world_with(vec![
        json!({"type": "user", "origin": {"kind": "task-notification"},
               "message": {"content": "zeta-task"}}),
        json!({"type": "user", "promptSource": "system", "message": {"content": "zeta-peer"}}),
        line_user("<bash-stdout>zeta-stdout</bash-stdout>"),
    ])
    .await;

    world.assert_nothing("zeta").await;
}

#[tokio::test]
async fn sections_with_an_id_are_removed_and_the_typed_words_stay() {
    let world = World::new();
    let text = concat!(
        "omega before ",
        r#"<pasted_content id="a1">"#,
        "zeta-paste",
        r#"</pasted_content id="zz">"#,
        "zeta-still",
        r#"</pasted_content id="a1">"#,
        " omega after ",
        r#"<system-reminder id="b2">zeta-reminder</system-reminder id="b2">"#,
    );
    world.conversation("C1", vec![line_user(text)]);

    let found = world.fragments("omega").await;

    assert_eq!(found.len(), 1);
    assert!(found[0].contains("omega before"), "{}", found[0]);
    assert!(found[0].contains("omega after"), "{}", found[0]);
    assert!(!found[0].contains("zeta"), "{}", found[0]);
    world.assert_nothing("zeta").await;
}

#[tokio::test]
async fn a_tagged_block_leaves_the_typed_block_in() {
    let tagged = json!({"type": "text", "text": "<ide_opened_file>zeta-ide</ide_opened_file>"});
    let typed = json!({"type": "text", "text": "omega typed"});
    let record =
        |blocks: Value| json!({"type": "user", "message": {"role": "user", "content": blocks}});
    let world = World::new();
    world.conversation(
        "C1",
        vec![
            record(json!([tagged, typed])),
            record(json!([typed, tagged])),
        ],
    );

    let found = world.search("omega").await;

    assert_eq!(found["total"], json!(2), "{found}");
    assert_eq!(fragments(&found), ["omega typed", "omega typed"]);
    world.assert_nothing("zeta").await;
}

#[tokio::test]
async fn an_unknown_block_type_gives_no_result() {
    let world = world_with(vec![json!({"type": "assistant", "message": {"content": [
        {"type": "future_block", "text": "zeta-block"}]}})])
    .await;

    world.assert_nothing("zeta-block").await;
}

#[tokio::test]
async fn an_unknown_record_type_gives_no_result() {
    let world = world_with(vec![
        json!({"type": "future-record", "message": {"content": "zeta-record"}}),
        json!({"type": "response_item", "payload": {"type": "message", "role": "user",
               "content": [{"type": "input_text", "text": "zeta-codex"}]}}),
    ])
    .await;

    world.assert_nothing("zeta").await;
}
