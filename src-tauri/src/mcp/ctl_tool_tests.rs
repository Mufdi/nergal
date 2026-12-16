use serde_json::{Value, json};

use super::{JsonRpcRequest, dispatch_with_caller, tool_definitions};
use crate::ctl::fake_host::ConfirmStep;
use crate::ctl::host::ConfirmOutcome;
use crate::ctl::sessions_layout_support::*;

fn call(tool: &str, arguments: Value) -> JsonRpcRequest {
    JsonRpcRequest {
        id: Some(json!(1)),
        method: "tools/call".into(),
        params: json!({"name": tool, "arguments": arguments}),
    }
}

fn world(control: crate::config::AgentControlConfig) -> SlEnv {
    let sl = SlEnv::new(control);
    sl.git_workspace("W1");
    sl.session("S1", "W1", "caller");
    sl
}

async fn over_mcp(
    sl: &SlEnv,
    enabled: bool,
    tool: &str,
    arguments: Value,
) -> super::JsonRpcResponse {
    dispatch_with_caller(
        sl.ctx(),
        Some("S1"),
        &session_caller("S1"),
        enabled,
        &call(tool, arguments),
    )
    .await
}

fn envelope(resp: &super::JsonRpcResponse) -> (Value, bool) {
    let result = resp.result.clone().unwrap_or(Value::Null);
    let text = result["content"][0]["text"].as_str().unwrap_or("null");
    (
        serde_json::from_str(text).unwrap_or(Value::Null),
        result["isError"].as_bool().unwrap_or(false),
    )
}

#[test]
fn the_tool_list_holds_the_two_new_tools_besides_the_fifteen() {
    let names: Vec<String> = tool_definitions()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_string())
        .collect();

    assert_eq!(names.len(), 35, "{names:?}");
    assert!(names.contains(&"ctl".to_string()));
    assert!(names.contains(&"ctl_help".to_string()));
}

#[test]
fn the_ctl_tool_description_points_to_help_and_warns_about_the_dialog() {
    let tools = tool_definitions();
    let ctl = tools.iter().find(|t| t["name"] == "ctl").unwrap();
    let description = ctl["description"].as_str().unwrap();

    assert!(description.contains("ctl_help"));
    for reason in [
        "agent_control_disabled",
        "confirmation_denied",
        "confirmation_timeout",
        "not_ready",
    ] {
        assert!(description.contains(reason), "{reason}");
    }
    assert_eq!(ctl["inputSchema"]["required"], json!(["command"]));
}

#[tokio::test]
async fn ctl_runs_a_command_like_the_cli_and_records_the_mcp_transport() {
    let sl = world(ON);
    sl.fake()
        .script_frontend("theme.set", vec![Ok(json!({"applied": true}))]);

    let resp = over_mcp(
        &sl,
        true,
        "ctl",
        json!({"command": "theme.set", "args": {"id": "v1-light"}}),
    )
    .await;

    let (envelope, is_error) = envelope(&resp);
    assert_eq!(envelope["ok"], true, "{resp:?}");
    assert!(!is_error);
    let rows = sl.rows();
    let last = rows.last().unwrap();
    assert_eq!(last.transport, "mcp");
    assert_eq!(last.caller_session_id.as_deref(), Some("S1"));
}

#[tokio::test]
async fn a_refusal_is_an_error_result_with_the_reason_in_the_envelope() {
    let sl = world(OFF);

    let resp = over_mcp(&sl, true, "ctl", json!({"command": "settings.get"})).await;

    let (envelope, is_error) = envelope(&resp);
    assert!(is_error, "{resp:?}");
    assert_eq!(envelope["error"]["reason"], "agent_control_disabled");
}

#[tokio::test]
async fn help_works_while_agent_control_is_off_and_never_asks() {
    let sl = world(OFF);

    let resp = over_mcp(&sl, true, "ctl_help", json!({})).await;

    let (envelope, is_error) = envelope(&resp);
    assert!(!is_error, "{resp:?}");
    assert_eq!(envelope["ok"], true);
    assert!(sl.fake().confirm_prompts().is_empty());
}

#[tokio::test]
async fn a_destructive_call_over_mcp_asks_and_names_the_calling_session() {
    let sl = world(ON);
    sl.session("S2", "W1", "other");
    sl.fake()
        .script_confirm(ConfirmStep::Outcome(ConfirmOutcome::Deny));

    let resp = over_mcp(
        &sl,
        true,
        "ctl",
        json!({"command": "session.delete", "args": {"session_id": "S2"}}),
    )
    .await;

    let (envelope, is_error) = envelope(&resp);
    assert!(is_error);
    assert_eq!(envelope["error"]["reason"], "confirmation_denied");
    assert!(
        sl.prompt_json(0)["caller_label"]
            .as_str()
            .unwrap()
            .contains("S1")
    );
}

#[tokio::test]
async fn with_the_mcp_server_off_the_tool_is_refused_but_the_cli_path_still_works() {
    let sl = world(ON);

    let tool = over_mcp(&sl, false, "ctl", json!({"command": "session.list"})).await;
    let cli = sl
        .run(&session_caller("S1"), "session.list", json!({}))
        .await;

    assert_eq!(
        tool.error.as_ref().and_then(|e| e.data.clone()).unwrap()["reason"],
        "mcp_disabled"
    );
    assert_eq!(cli["ok"], true, "{cli}");
}

#[tokio::test]
async fn an_unknown_command_is_an_error_result() {
    let sl = world(ON);

    let resp = over_mcp(&sl, true, "ctl", json!({"command": "nope"})).await;

    let (envelope, is_error) = envelope(&resp);
    assert!(is_error);
    assert_eq!(envelope["error"]["reason"], "unknown_command");
}

#[tokio::test]
async fn a_missing_command_argument_is_an_error_result_not_a_protocol_error() {
    let sl = world(ON);

    let resp = over_mcp(&sl, true, "ctl", json!({})).await;

    assert!(resp.error.is_none(), "{resp:?}");
    assert!(envelope(&resp).1);
}

#[test]
fn initialize_instructions_mention_ctl_help_and_agent_control() {
    let instructions = super::initialize_result()["instructions"]
        .as_str()
        .unwrap()
        .to_string();

    assert!(instructions.contains("ctl_help"));
    assert!(instructions.contains("agent control"));
    assert!(instructions.contains("nergal ctl"));
}
