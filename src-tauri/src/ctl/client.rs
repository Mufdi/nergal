use std::path::Path;

use serde_json::{Map, Value, json};

use crate::mcp::transport;

pub const DEFAULT_TIMEOUT_SECS: u64 = 100;

#[derive(Debug, Clone, PartialEq)]
pub struct CtlInvocation {
    pub command: String,
    pub args: Value,
    pub json: bool,
    pub timeout_secs: u64,
    pub help_topic: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageError(pub String);

pub fn parse_ctl_argv(argv: &[String]) -> Result<CtlInvocation, UsageError> {
    use std::io::IsTerminal;
    let mut stdin = stdin_reader(std::io::stdin().is_terminal());
    parse_with_stdin(argv, &mut stdin)
}

/// A terminal never reaches EOF on its own, so reading it would hang with no prompt.
pub(crate) fn stdin_args_refusal(is_terminal: bool) -> Option<String> {
    is_terminal.then(|| {
        "`--args -` reads the JSON object from a pipe; pipe it in, for example `echo '{...}' | nergal ctl <command> --args -`".to_string()
    })
}

pub(crate) fn stdin_reader(is_terminal: bool) -> Box<dyn std::io::Read> {
    match stdin_args_refusal(is_terminal) {
        Some(message) => Box::new(RefusedStdin(message)),
        None => Box::new(std::io::stdin()),
    }
}

struct RefusedStdin(String);

impl std::io::Read for RefusedStdin {
    fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other(self.0.clone()))
    }
}

/// `--args -` reads the JSON object from `stdin`, so a key never appears in argv, where any
/// local user reads it from the process list, or in the shell history.
pub(crate) fn parse_with_stdin(
    argv: &[String],
    stdin: &mut dyn std::io::Read,
) -> Result<CtlInvocation, UsageError> {
    let mut json = false;
    let mut timeout_secs = DEFAULT_TIMEOUT_SECS;
    let mut args_flag: Option<Value> = None;
    let mut command: Option<String> = None;
    let mut topic: Option<String> = None;
    let mut pairs = Map::new();
    let mut only_positionals = false;
    let mut iter = argv.iter();

    while let Some(token) = iter.next() {
        if !only_positionals && token.starts_with("--") {
            if token == "--" {
                only_positionals = true;
                continue;
            }
            let (name, inline) = match token.split_once('=') {
                Some((n, v)) => (n, Some(v.to_string())),
                None => (token.as_str(), None),
            };
            let mut value = |flag: &str| {
                inline
                    .clone()
                    .or_else(|| iter.next().cloned())
                    .ok_or_else(|| UsageError(format!("{flag} needs a value")))
            };
            match name {
                "--json" => json = true,
                "--timeout" => {
                    let raw = value("--timeout")?;
                    timeout_secs = raw
                        .parse()
                        .map_err(|_| UsageError(format!("--timeout needs seconds, got '{raw}'")))?;
                }
                "--args" => {
                    let mut raw = value("--args")?;
                    if raw == "-" {
                        raw.clear();
                        stdin
                            .read_to_string(&mut raw)
                            .map_err(|e| UsageError(format!("--args - could not read stdin: {e}")))?;
                    }
                    let parsed: Value = serde_json::from_str(&raw)
                        .map_err(|e| UsageError(format!("--args is not valid JSON: {e}")))?;
                    if !parsed.is_object() {
                        return Err(UsageError("--args must be a JSON object".into()));
                    }
                    args_flag = Some(parsed);
                }
                "--help" => return Err(UsageError("usage: nergal ctl <command> [key=value ...] [--args JSON|-] [--json] [--timeout SECS]; run `nergal ctl help` for the commands".into())),
                other => return Err(UsageError(format!("unknown flag {other}"))),
            }
            continue;
        }
        if !only_positionals && token.starts_with('-') && token.len() > 1 {
            return Err(UsageError(format!("unknown flag {token}")));
        }
        if let Some((key, raw)) = token.split_once('=')
            && !key.is_empty()
            && !key.starts_with('-')
        {
            let parsed =
                serde_json::from_str(raw).unwrap_or_else(|_| Value::String(raw.to_string()));
            pairs.insert(key.to_string(), parsed);
        } else if command.is_none() {
            command = Some(token.clone());
        } else if command.as_deref() == Some("help") && topic.is_none() {
            topic = Some(token.clone());
        } else {
            return Err(UsageError(format!("unexpected argument '{token}'")));
        }
    }

    let mut args = match args_flag {
        Some(Value::Object(map)) => map,
        _ => Map::new(),
    };
    args.extend(pairs);
    Ok(CtlInvocation {
        command: command.unwrap_or_else(|| "help".into()),
        args: Value::Object(args),
        json,
        timeout_secs,
        help_topic: topic,
    })
}

/// 0 ok, 1 command error, 2 usage, 3 app not running or outdated, 4 refusal.
pub fn exit_code(envelope: &Value) -> i32 {
    if envelope["ok"].as_bool().unwrap_or(false) {
        return 0;
    }
    match envelope["error"]["reason"].as_str().unwrap_or_default() {
        "usage" => 2,
        "app_not_running" | "app_outdated" => 3,
        "agent_control_disabled"
        | "confirmation_denied"
        | "confirmation_timeout"
        | "confirmation_pending"
        | "confirmation_cooldown"
        | "rate_limited"
        | "worktree_limit" => 4,
        _ => 1,
    }
}

fn failure(command: &str, reason: &str, message: &str, hint: &str) -> Value {
    json!({
        "ok": false,
        "command": command,
        "error": {"reason": reason, "message": message, "hint": hint},
    })
}

pub fn usage_envelope(err: &UsageError) -> Value {
    failure(
        "",
        "usage",
        &err.0,
        "Run `nergal ctl help` for the command list.",
    )
}

fn offline_help(app_running: bool, topic: Option<&str>) -> Value {
    let mut listing = super::registry::help_json(None, app_running);
    if let Some(topic) = topic {
        let Some(spec) = super::registry::find(topic).filter(|spec| spec.public) else {
            return failure(
                "help",
                "unknown_command",
                &format!("no command named `{topic}`"),
                "Run `nergal ctl help` for the command list.",
            );
        };
        listing["commands"] = json!([spec.to_json()]);
    }
    json!({"ok": true, "command": "help", "result": listing})
}

async fn exchange(
    stream: &mut crate::platform::PlatformStream,
    request: &Value,
    mut on_notification: impl FnMut(&Value),
) -> anyhow::Result<Value> {
    let bytes = serde_json::to_vec(request)?;
    transport::write_frame(stream, &bytes).await?;
    loop {
        let frame = transport::read_frame(stream)
            .await?
            .ok_or_else(|| anyhow::anyhow!("daemon closed the connection"))?;
        let message: Value = serde_json::from_slice(&frame)?;
        // The daemon's parse-error answer has no id either.
        if message.get("id").is_some() || message.get("error").is_some() {
            return Ok(message);
        }
        on_notification(&message);
    }
}

fn waiting_line(frame: &Value, timeout_secs: u64, elapsed_secs: u64) -> Option<String> {
    if frame["method"] != "nergal/ctl-notice" {
        return None;
    }
    let dialog = frame["params"]["timeout_secs"].as_u64()?;
    let left = timeout_secs.saturating_sub(elapsed_secs);
    Some(if left < dialog {
        format!(
            "nergal: a confirmation dialog is open in Nergal; this command stops waiting in {left} s (--timeout). Then the dialog closes and a cooldown starts."
        )
    } else {
        format!(
            "nergal: a confirmation dialog is open in Nergal; answer it within {dialog} s. If this command stops first, the dialog closes and a cooldown starts."
        )
    })
}

async fn talk<F: FnMut(&str) + ?Sized>(
    inv: &CtlInvocation,
    socket: &Path,
    session_hint: Option<&str>,
    notice: &mut F,
) -> Value {
    let started = tokio::time::Instant::now();
    let is_help = inv.command == "help";
    let Ok(mut stream) = crate::platform::PlatformStream::connect(socket).await else {
        return if is_help {
            offline_help(false, inv.help_topic.as_deref())
        } else {
            failure(
                &inv.command,
                "app_not_running",
                "Nergal is not running.",
                "Start the Nergal app, then retry.",
            )
        };
    };

    let mut init_params = json!({});
    if let Some(hint) = session_hint {
        init_params["_nergal_session_hint"] = json!(hint);
    }
    let init = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": init_params});
    if exchange(&mut stream, &init, |_| {}).await.is_err() {
        return failure(
            &inv.command,
            "app_not_running",
            "Nergal did not answer.",
            "Restart the Nergal app, then retry.",
        );
    }

    let args = match (&inv.help_topic, is_help) {
        (Some(topic), true) => json!({"command": topic}),
        _ => inv.args.clone(),
    };
    let call = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "nergal/ctl",
        "params": {"command": inv.command, "args": args, "notices": true},
    });
    let print = |frame: &Value| {
        let elapsed = started.elapsed().as_secs();
        if let Some(line) = waiting_line(frame, inv.timeout_secs, elapsed) {
            notice(&line);
        }
    };
    let reply = match exchange(&mut stream, &call, print).await {
        Ok(reply) => reply,
        Err(e) => {
            return failure(
                &inv.command,
                "failed",
                &format!("{e:#}"),
                "Retry the command.",
            );
        }
    };
    if let Some(result) = reply.get("result") {
        return result.clone();
    }
    let code = reply["error"]["code"].as_i64().unwrap_or_default();
    if code == -32601 {
        if is_help {
            return offline_help(true, inv.help_topic.as_deref());
        }
        return failure(
            &inv.command,
            "app_outdated",
            "The running Nergal does not support `nergal ctl`.",
            "Update and restart the Nergal app.",
        );
    }
    failure(
        &inv.command,
        "failed",
        reply["error"]["message"].as_str().unwrap_or("daemon error"),
        "Retry the command.",
    )
}

async fn run_bounded<F: FnMut(&str) + ?Sized>(
    inv: &CtlInvocation,
    socket: &Path,
    session_hint: Option<&str>,
    notice: &mut F,
) -> Value {
    let limit = std::time::Duration::from_secs(inv.timeout_secs);
    match tokio::time::timeout(limit, talk(inv, socket, session_hint, notice)).await {
        Ok(envelope) => envelope,
        Err(_) => failure(
            &inv.command,
            "client_timeout",
            &format!("No answer within {} s.", inv.timeout_secs),
            "The command may still be running in the app; raise --timeout.",
        ),
    }
}

pub async fn run_invocation(
    inv: &CtlInvocation,
    socket: &Path,
    session_hint: Option<&str>,
) -> Value {
    run_bounded(inv, socket, session_hint, &mut |_: &str| {}).await
}

pub async fn run_invocation_with_notices(
    inv: &CtlInvocation,
    socket: &Path,
    session_hint: Option<&str>,
    notice: &mut dyn FnMut(&str),
) -> Value {
    run_bounded(inv, socket, session_hint, notice).await
}

pub fn wants_json(argv: &[String]) -> bool {
    argv.iter()
        .take_while(|token| token.as_str() != "--")
        .any(|token| token == "--json")
}

const SUMMARY_LIMIT: usize = 200;

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn render_help(result: &Value) -> String {
    let mut lines = vec![format!(
        "app_running: {}",
        result["app_running"].as_bool().unwrap_or(false)
    )];
    for entry in result["commands"].as_array().into_iter().flatten() {
        let line = format!(
            "{:<26} {}",
            entry["name"].as_str().unwrap_or_default(),
            entry["summary"].as_str().unwrap_or_default()
        );
        lines.push(one_line(&line));
    }
    lines.join("\n")
}

fn render(envelope: &Value) -> String {
    if envelope["ok"].as_bool().unwrap_or(false) {
        if envelope["command"] == "help" && envelope["result"]["commands"].is_array() {
            return render_help(&envelope["result"]);
        }
        let command = envelope["command"].as_str().unwrap_or_default();
        let result = serde_json::to_string(&envelope["result"]).unwrap_or_default();
        let mut text = format!("ok {command} {result}");
        if text.chars().count() > SUMMARY_LIMIT {
            text = text.chars().take(SUMMARY_LIMIT).collect::<String>() + "…";
        }
        return one_line(&text);
    }
    let error = &envelope["error"];
    let mut text = format!(
        "error [{}]: {}",
        error["reason"].as_str().unwrap_or("failed"),
        error["message"].as_str().unwrap_or_default()
    );
    if let Some(hint) = error["hint"].as_str().filter(|h| !h.is_empty()) {
        text.push_str(&format!(" (hint: {hint})"));
    }
    one_line(&text)
}

pub fn run(argv: Vec<String>) -> i32 {
    use std::io::Write;
    let (inv, envelope) = match parse_ctl_argv(&argv) {
        Ok(inv) => {
            let envelope = match tokio::runtime::Runtime::new() {
                Ok(rt) => {
                    let hint = crate::mcp::shim::session_hint();
                    rt.block_on(run_invocation_with_notices(
                        &inv,
                        &crate::mcp::socket_path(),
                        hint.as_deref(),
                        // `eprintln!` panics on a closed stderr, which would lose the answer.
                        &mut |line| {
                            let _ = writeln!(std::io::stderr(), "{line}");
                        },
                    ))
                }
                Err(e) => failure(&inv.command, "failed", &format!("runtime: {e}"), ""),
            };
            (Some(inv), envelope)
        }
        Err(usage) => (None, usage_envelope(&usage)),
    };

    let as_json = inv.as_ref().map_or_else(|| wants_json(&argv), |i| i.json);
    let ok = envelope["ok"].as_bool().unwrap_or(false);
    if as_json {
        println!("{}", serde_json::to_string(&envelope).unwrap_or_default());
    } else if ok {
        println!("{}", render(&envelope));
    } else {
        eprintln!("{}", render(&envelope));
    }
    exit_code(&envelope)
}

#[cfg(test)]
#[path = "client_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "client_cli_tests.rs"]
mod cli_tests;

#[cfg(all(test, unix))]
#[path = "client_notice_tests.rs"]
mod notice_tests;

#[cfg(all(test, unix))]
#[path = "client_error_frame_tests.rs"]
mod error_frame_tests;
