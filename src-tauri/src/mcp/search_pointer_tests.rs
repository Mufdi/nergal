use serde_json::{Value, json};

use crate::mcp::search_window_support::*;
use crate::mcp::tool_definitions;

const TODAY: &str = "messageable=false sessions are inactive (read-only); revive via request_session_resume to involve them.";
const POINTER: &str = r#"To find a command or a message inside transcripts, run the ctl tool: search.global with scopes [{"kind":"sessionTranscripts"}] (needs Agent control)."#;

#[tokio::test]
async fn nothing_found_points_to_the_transcript_search() {
    let env = env_with_window(7);

    let response = call_tool(&env.ctx, "search_sessions", json!({ "query": "quake" })).await;
    let found = tool_value(&response);

    assert_eq!(found["results"], Value::Array(Vec::new()));
    let note = found["note"].as_str().unwrap();
    assert!(
        note.starts_with(&format!("{TODAY} ")) && note.ends_with(POINTER),
        "{note}"
    );
    let tool = tool_definitions()
        .into_iter()
        .find(|t| t["name"] == "search_sessions")
        .unwrap();
    let text = tool["description"].as_str().unwrap();
    assert!(text.contains("search.global"), "{text}");
}
