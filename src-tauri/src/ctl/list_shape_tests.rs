use super::*;
use crate::config::AgentControlConfig;
use crate::ctl::cancel;
use crate::ctl::fake_host::TestEnv;
use serde_json::json;

async fn result_of(command: &str) -> Value {
    let env = TestEnv::new(AgentControlConfig {
        enabled: true,
        free_mode: false,
    });
    env.seed_workspace("W1");
    env.seed_session("S1", "W1", "one");
    let caller = CallerInfo::none();
    let out = execute(
        &env.ctx,
        &caller,
        &json!({"command": command, "args": {}}),
        cancel::CancelToken::never(),
    )
    .await;
    assert_eq!(out["ok"], true, "{out}");
    out["result"].clone()
}

#[tokio::test]
async fn every_list_command_returns_the_array_as_the_result() {
    for command in [
        "session.list",
        "workspace.list",
        "settings.list",
        "activity.list",
    ] {
        let result = result_of(command).await;

        assert!(result.is_array(), "{command} returned {result}");
    }
}

#[tokio::test]
async fn the_lists_are_not_empty_when_there_is_something_to_list() {
    assert_eq!(
        result_of("session.list").await.as_array().map(Vec::len),
        Some(1)
    );
    assert_eq!(
        result_of("workspace.list").await.as_array().map(Vec::len),
        Some(1)
    );
}
