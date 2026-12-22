use super::*;
use crate::cli::{Cli, Commands};
use clap::Parser;
use serde_json::json;

fn parse(argv: &[&str]) -> Result<CtlInvocation, UsageError> {
    let mut full = vec!["nergal", "ctl"];
    full.extend_from_slice(argv);
    let cli = Cli::try_parse_from(full).map_err(|e| UsageError(e.to_string()))?;
    match cli.command {
        Some(Commands::Ctl { argv }) => parse_ctl_argv(&argv),
        _ => Err(UsageError("not a ctl command".into())),
    }
}

fn envelope_with(reason: &str) -> Value {
    json!({"ok": false, "command": "x", "error": {"reason": reason, "message": "m"}})
}

#[test]
fn pairs_merge_over_args() {
    let inv = parse(&[
        "settings.set",
        "--args",
        r#"{"key":"panel_glow","value":false}"#,
        "value=true",
        "--json",
    ])
    .unwrap();

    assert_eq!(inv.command, "settings.set");
    assert_eq!(inv.args, json!({"key": "panel_glow", "value": true}));
    assert!(inv.json);
}

#[test]
fn flags_work_before_the_command() {
    let inv = parse(&["--json", "--timeout", "5", "settings.get", "key=panel_glow"]).unwrap();

    assert_eq!(inv.timeout_secs, 5);
    assert_eq!(inv.args, json!({"key": "panel_glow"}));
    assert_eq!(inv.command, "settings.get");
}

#[test]
fn a_non_json_pair_value_is_a_string() {
    let inv = parse(&["session.create-worktree", "prompt=fix the build"]).unwrap();

    assert_eq!(inv.args, json!({"prompt": "fix the build"}));
}

#[test]
fn help_for_one_command_with_json() {
    let inv = parse(&["help", "settings.get", "--json"]).unwrap();

    assert_eq!(inv.command, "help");
    assert_eq!(inv.help_topic.as_deref(), Some("settings.get"));
    assert!(inv.json);
    assert_eq!(inv.args, json!({}));
}

#[test]
fn the_equals_forms_of_the_flags_work() {
    let inv = parse(&["settings.get", "--timeout=7", r#"--args={"a":1}"#]).unwrap();

    assert_eq!(inv.timeout_secs, 7);
    assert_eq!(inv.args, json!({"a": 1}));
}

#[test]
fn after_a_double_dash_a_pair_stays_a_pair() {
    let inv = parse(&["settings.get", "--", "a=b"]).unwrap();

    assert_eq!(inv.args, json!({"a": "b"}));
}

#[test]
fn unknown_flag_is_a_usage_error() {
    let err = parse(&["settings.get", "--jsno"]).unwrap_err();

    assert_eq!(exit_code(&usage_envelope(&err)), 2);
}

#[test]
fn invalid_args_json() {
    let err = parse(&["settings.get", "--args", "{bad"]).unwrap_err();

    assert_eq!(exit_code(&usage_envelope(&err)), 2);
}

#[test]
fn a_second_command_a_missing_flag_value_and_help_are_usage_errors() {
    for argv in [
        vec!["settings.get", "settings.set"],
        vec!["settings.get", "--timeout"],
        vec!["--help"],
    ] {
        assert!(parse(&argv).is_err(), "{argv:?} must be a usage error");
    }
}

#[test]
fn exit_codes_follow_the_reason() {
    assert_eq!(exit_code(&json!({"ok": true})), 0);
    for (reason, code) in [
        ("invalid_args", 1),
        ("client_timeout", 1),
        ("usage", 2),
        ("app_not_running", 3),
        ("app_outdated", 3),
        ("agent_control_disabled", 4),
        ("confirmation_denied", 4),
        ("confirmation_timeout", 4),
        ("confirmation_pending", 4),
        ("confirmation_cooldown", 4),
        ("rate_limited", 4),
        ("worktree_limit", 4),
    ] {
        assert_eq!(exit_code(&envelope_with(reason)), code, "{reason}");
    }
}

#[test]
fn a_usage_error_becomes_a_usage_envelope() {
    let env = usage_envelope(&UsageError("bad flag".into()));

    assert_eq!(env["ok"], false);
    assert_eq!(env["error"]["reason"], "usage");
}

fn invocation(command: &str) -> CtlInvocation {
    CtlInvocation {
        command: command.into(),
        args: json!({}),
        json: true,
        timeout_secs: 5,
        help_topic: None,
    }
}

#[tokio::test]
async fn help_without_the_app_says_it_is_not_running() {
    let dir = tempfile::tempdir().unwrap();

    let out = run_invocation(&invocation("help"), &dir.path().join("missing.sock"), None).await;

    assert_eq!(out["result"]["app_running"], false);
}

#[tokio::test]
async fn a_missing_app_is_app_not_running() {
    let dir = tempfile::tempdir().unwrap();

    let out = run_invocation(
        &invocation("session.list"),
        &dir.path().join("missing.sock"),
        None,
    )
    .await;

    assert_eq!(out["error"]["reason"], "app_not_running");
    assert_eq!(exit_code(&out), 3);
}

#[cfg(unix)]
mod daemon {
    use super::*;
    use crate::mcp::transport::{read_frame, write_frame};
    use crate::platform::PlatformListener;
    use std::sync::{Arc, Mutex};

    type Seen = Arc<Mutex<Vec<(String, Value)>>>;

    fn spawn_daemon(
        socket: &Path,
        answer: impl Fn(&str, &Value) -> Option<Value> + Send + Sync + 'static,
    ) -> Seen {
        let seen: Seen = Arc::new(Mutex::new(Vec::new()));
        let listener = PlatformListener::bind(socket).unwrap();
        let log = seen.clone();
        tokio::spawn(async move {
            while let Ok((mut stream, _, _)) = listener.accept().await {
                let (log, answer_for) = (log.clone(), &answer);
                while let Ok(Some(frame)) = read_frame(&mut stream).await {
                    let req: Value = serde_json::from_slice(&frame).unwrap();
                    let method = req["method"].as_str().unwrap_or_default().to_string();
                    log.lock()
                        .unwrap()
                        .push((method.clone(), req["params"].clone()));
                    if req.get("id").is_none() {
                        continue;
                    }
                    let reply = match answer_for(&method, &req["params"]) {
                        Some(result) => {
                            json!({"jsonrpc": "2.0", "id": req["id"], "result": result})
                        }
                        None => json!({"jsonrpc": "2.0", "id": req["id"],
                            "error": {"code": -32601, "message": "method not found"}}),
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
        seen
    }

    fn ctl_calls(seen: &Seen) -> Vec<Value> {
        seen.lock()
            .unwrap()
            .iter()
            .filter(|(method, _)| method == "nergal/ctl")
            .map(|(_, params)| params.clone())
            .collect()
    }

    #[tokio::test]
    async fn help_prints_the_daemon_registry_with_one_call() {
        let dir = tempfile::tempdir().unwrap();
        let socket = dir.path().join("d.sock");
        let seen = spawn_daemon(&socket, |method, _| match method {
            "nergal/ctl" => Some(json!({"ok": true, "command": "help",
                "result": {"app_running": true, "commands": [{"name": "only-daemon"}]}})),
            _ => Some(json!({})),
        });

        let out = run_invocation(&invocation("help"), &socket, None).await;

        let calls = ctl_calls(&seen);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0]["command"], "help");
        assert_eq!(out["result"]["commands"], json!([{"name": "only-daemon"}]));
    }

    #[tokio::test]
    async fn running_app_without_the_ctl_method() {
        let dir = tempfile::tempdir().unwrap();
        let socket = dir.path().join("d.sock");
        spawn_daemon(&socket, |method, _| {
            (method != "nergal/ctl").then(|| json!({}))
        });

        let help = run_invocation(&invocation("help"), &socket, None).await;
        let list = run_invocation(&invocation("session.list"), &socket, None).await;

        assert_eq!(help["result"]["app_running"], true);
        assert_eq!(list["error"]["reason"], "app_outdated");
        assert_eq!(exit_code(&list), 3);
    }

    #[tokio::test]
    async fn client_timeout_closes_the_connection() {
        let dir = tempfile::tempdir().unwrap();
        let socket = dir.path().join("d.sock");
        let listener = PlatformListener::bind(&socket).unwrap();
        let held = tokio::spawn(async move {
            let (mut stream, _, _) = listener.accept().await.unwrap();
            let request = read_frame(&mut stream).await;
            let after = read_frame(&mut stream).await;
            request.is_ok_and(|frame| frame.is_some()) && matches!(after, Ok(None))
        });
        let mut inv = invocation("session.list");
        inv.timeout_secs = 1;

        let out = run_invocation(&inv, &socket, None).await;

        assert_eq!(out["error"]["reason"], "client_timeout");
        assert_eq!(exit_code(&out), 1);
        assert!(
            tokio::time::timeout(std::time::Duration::from_secs(2), held)
                .await
                .expect("the server must see the connection close")
                .unwrap(),
            "the client must close its connection"
        );
    }
}
