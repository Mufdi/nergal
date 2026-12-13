use serde_json::{Value, json};

use crate::ctl::CtlError;
use crate::ctl::registry_args::PANEL_VIEWS;
use crate::mcp::CallerInfo;

fn present(args: &Value, name: &str) -> bool {
    args.get(name).is_some()
}

fn exactly_one(command: &str, args: &Value, names: &[&str]) -> Result<(), CtlError> {
    let given = names.iter().filter(|name| present(args, name)).count();
    if given == 1 {
        return Ok(());
    }
    Err(CtlError::new(
        "invalid_args",
        format!("`{command}` takes exactly one of {}", names.join(", ")),
    ))
}

fn requires(command: &str, args: &Value, name: &str, when: &str) -> Result<(), CtlError> {
    if present(args, name) {
        return Ok(());
    }
    Err(CtlError::new(
        "invalid_args",
        format!("`{command}` needs `{name}` {when}"),
    ))
}

/// Combinations the schema cannot express, refused before the window or a dialog is involved.
pub fn check_args(command: &str, args: &Value) -> Result<(), CtlError> {
    match command {
        "pane.focus" => exactly_one(command, args, &["index", "direction", "session_id"]),
        "tab.focus" => exactly_one(command, args, &["tab_id", "direction"]),
        "quake.shell-focus" => exactly_one(command, args, &["shell_id", "direction"]),
        "tab.open" => match args.get("type").and_then(Value::as_str) {
            Some("file" | "diff") => requires(command, args, "path", "for a file or a diff"),
            Some("transcript") => requires(command, args, "session_id", "for a transcript"),
            _ => Ok(()),
        },
        "panel.open" => {
            let view = args.get("view").and_then(Value::as_str).unwrap_or_default();
            if PANEL_VIEWS.contains(&view) {
                return Ok(());
            }
            Err(CtlError::new(
                "unknown_view",
                format!("`{view}` is not a view an agent can open"),
            )
            .with_hint(format!("use one of {}", PANEL_VIEWS.join(", "))))
        }
        _ => Ok(()),
    }
}

/// A relative tab path resolves against the worktree of a session, which only the window knows.
pub fn prepare(command: &str, caller: &CallerInfo, args: &Value) -> Value {
    let mut sent = args.clone();
    if command == "tab.open"
        && sent.get("session_id").is_none()
        && sent.get("cwd").is_none()
        && let Some(session) = caller.session.as_deref()
        && let Some(object) = sent.as_object_mut()
    {
        object.insert("session_id".into(), json!(session));
    }
    sent
}

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;
