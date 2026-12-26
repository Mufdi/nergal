use serde_json::json;

use super::get_session_within;
use crate::mcp::search_window_support::*;
use crate::mcp::summary::runner::was_triggered;

#[tokio::test]
async fn get_session_reads_an_older_session_on_request() {
    let env = env_with_window(7);
    add(&env.ctx, past("window-older", None, 30 * DAY));

    let narrow = get_session_within(&env.ctx, "window-older", 7).unwrap();
    assert!(narrow.is_none(), "30 days old is outside 7 days");
    assert!(!was_triggered("window-older"));

    let wide = get_session_within(&env.ctx, "window-older", 60)
        .unwrap()
        .expect("inside 60 days");
    assert!(!wide.is_live);
    assert_eq!(wide.summary, None);
    assert!(was_triggered("window-older"), "a summary is requested");

    let off = env_with_window(0);
    add(&off.ctx, past("window-off", None, 30 * DAY));
    let refused = call_tool(
        &off.ctx,
        "get_session",
        json!({ "session_id": "window-off", "days_back": 60 }),
    )
    .await;
    assert_eq!(
        refused.error.map(|e| e.message).as_deref(),
        Some("no live session with that id")
    );
}

#[tokio::test]
async fn get_session_refuses_a_bad_days_back() {
    let env = env_with_window(7);
    add(&env.ctx, past("window-bad", Some("Fixed the toast"), HOUR));

    for value in bad_days_back_values() {
        let response = call_tool(
            &env.ctx,
            "get_session",
            json!({ "session_id": "window-bad", "days_back": value }),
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
