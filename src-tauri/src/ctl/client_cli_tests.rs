use super::*;
use serde_json::json;

fn parse(argv: &[&str]) -> Result<CtlInvocation, UsageError> {
    let owned: Vec<String> = argv.iter().map(|s| s.to_string()).collect();
    parse_ctl_argv(&owned)
}

fn invocation(command: &str, topic: Option<&str>) -> CtlInvocation {
    CtlInvocation {
        command: command.into(),
        args: json!({}),
        json: true,
        timeout_secs: 5,
        help_topic: topic.map(String::from),
    }
}

async fn offline(topic: Option<&str>) -> Value {
    let dir = tempfile::tempdir().unwrap();
    run_invocation(
        &invocation("help", topic),
        &dir.path().join("missing.sock"),
        None,
    )
    .await
}

#[tokio::test]
async fn offline_help_for_one_command_returns_that_entry_only() {
    let out = offline(Some("settings.get")).await;

    let commands = out["result"]["commands"].as_array().unwrap();
    assert_eq!(commands.len(), 1);
    assert_eq!(commands[0]["name"], "settings.get");
    assert_eq!(out["result"]["agent_control"], Value::Null);
}

#[tokio::test]
async fn offline_help_for_an_unknown_command_is_unknown_command() {
    let out = offline(Some("nope")).await;

    assert_eq!(out["ok"], false);
    assert_eq!(out["error"]["reason"], "unknown_command");
}

#[tokio::test]
async fn offline_help_hides_internal_commands() {
    let out = offline(Some("session.tabs")).await;

    assert_eq!(out["error"]["reason"], "unknown_command");
}

#[cfg(unix)]
#[tokio::test]
async fn help_topic_against_an_old_app_uses_the_local_registry() {
    use crate::mcp::transport::{read_frame, write_frame};
    use crate::platform::PlatformListener;
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("d.sock");
    let listener = PlatformListener::bind(&socket).unwrap();
    tokio::spawn(async move {
        while let Ok((mut stream, _, _)) = listener.accept().await {
            while let Ok(Some(frame)) = read_frame(&mut stream).await {
                let req: Value = serde_json::from_slice(&frame).unwrap();
                let reply = if req["method"] == "nergal/ctl" {
                    json!({"jsonrpc": "2.0", "id": req["id"], "error": {"code": -32601, "message": "x"}})
                } else {
                    json!({"jsonrpc": "2.0", "id": req["id"], "result": {}})
                };
                if write_frame(&mut stream, &serde_json::to_vec(&reply).unwrap())
                    .await
                    .is_err()
                {
                    break;
                }
            }
        }
    });

    let out = run_invocation(&invocation("help", Some("nope")), &socket, None).await;

    assert_eq!(out["error"]["reason"], "unknown_command");
}

#[test]
fn a_success_renders_as_one_line() {
    let envelope = json!({"ok": true, "command": "settings.get",
        "result": {"a": 1, "b": ["x", "y"], "c": {"d": "multi\nline"}}});

    let text = render(&envelope);

    assert!(!text.contains('\n'), "{text:?}");
    assert!(text.contains("settings.get"));
}

#[test]
fn an_error_renders_as_one_line_with_its_hint() {
    let envelope = json!({"ok": false, "command": "x",
        "error": {"reason": "app_not_running", "message": "Nergal is not running.\nSecond", "hint": "Start the app."}});

    let text = render(&envelope);

    assert!(!text.contains('\n'), "{text:?}");
    assert!(text.contains("app_not_running"));
    assert!(text.contains("Start the app."));
}

#[test]
fn a_single_dash_token_with_an_equals_is_not_a_pair() {
    assert!(parse(&["settings.get", "-x=1"]).is_err());
}

#[test]
fn after_a_double_dash_values_are_still_parsed_as_json() {
    let inv = parse(&["settings.set", "--", "value=true", "key=a"]).unwrap();

    assert_eq!(inv.args, json!({"value": true, "key": "a"}));
}

#[test]
fn json_is_requested_even_when_the_parse_fails() {
    let argv: Vec<String> = ["settings.get", "--bogus", "--json"]
        .iter()
        .map(|s| s.to_string())
        .collect();

    assert!(parse_ctl_argv(&argv).is_err());
    assert!(wants_json(&argv));
    assert!(!wants_json(&[
        "x".to_string(),
        "--".to_string(),
        "--json".to_string()
    ]));
}

#[test]
fn help_without_json_lists_one_command_per_line() {
    let envelope = json!({"ok": true, "command": "help", "result": super::super::registry::help_json(None, false)});

    let text = render(&envelope);

    let lines: Vec<&str> = text.lines().collect();
    assert!(lines.len() > 5, "{text}");
    assert!(
        lines.iter().any(|line| line.starts_with("settings.get")),
        "{text}"
    );
    assert!(
        lines.iter().all(|line| line.chars().count() <= 200),
        "{text}"
    );
}

#[test]
fn help_for_one_command_prints_its_line_only() {
    let mut listing = super::super::registry::help_json(None, true);
    let one = listing["commands"][0].clone();
    listing["commands"] = json!([one]);

    let text = render(&json!({"ok": true, "command": "help", "result": listing}));

    assert!(text.lines().filter(|l| !l.starts_with("app")).count() >= 1);
}
