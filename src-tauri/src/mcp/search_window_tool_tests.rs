use serde_json::{Value, json};

use crate::mcp::search_window_support::*;
use crate::mcp::tool_definitions;

fn tool(name: &str) -> Value {
    tool_definitions()
        .into_iter()
        .find(|t| t["name"] == name)
        .unwrap()
}

#[tokio::test]
async fn an_out_of_range_days_back_is_refused() {
    let env = env_with_window(7);

    for value in bad_days_back_values() {
        let response = call_tool(
            &env.ctx,
            "search_sessions",
            json!({ "query": "toast", "days_back": value }),
        )
        .await;
        let error = response.error.map(|e| (e.code, e.message));
        assert_eq!(
            error,
            Some((-32602, BAD_DAYS_BACK.to_string())),
            "days_back {value}"
        );
    }
}

#[tokio::test]
async fn the_tools_take_days_back_through_a_call() {
    let env = env_with_window(7);
    add(&env.ctx, past("s1", Some("Fixed the toast"), 30 * DAY));

    let search = call_tool(
        &env.ctx,
        "search_sessions",
        json!({ "query": "toast", "days_back": 60 }),
    )
    .await;
    assert_eq!(ids(&tool_value(&search)), ["s1"]);

    let read = call_tool(
        &env.ctx,
        "get_session",
        json!({ "session_id": "s1", "days_back": 60 }),
    )
    .await;
    assert_eq!(tool_value(&read)["session_id"], json!("s1"));

    for (name, sentence) in [
        ("search_sessions", "Search without days_back first"),
        (
            "get_session",
            "Pass the same days_back that found the session",
        ),
    ] {
        let definition = tool(name);
        assert!(
            definition["inputSchema"]["properties"]["days_back"].is_object(),
            "{name} declares days_back"
        );
        let text = definition["description"].as_str().unwrap();
        assert!(text.contains(sentence), "{name}: {text}");
    }
}
