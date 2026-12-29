use serde_json::{Value, json};

use super::commands::ui_actions;
use crate::config::AgentControlConfig;

pub(super) fn object(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

pub(super) fn no_args() -> Value {
    object(json!({}), &[])
}

const PLACEMENT: [&str; 2] = ["focused", "side"];
const DIRECTIONS: [&str; 2] = ["next", "prev"];

pub const SETTINGS_SECTIONS: [&str; 14] = [
    "paths",
    "agents",
    "editor",
    "appearance",
    "notifications",
    "keymap",
    "ai-model",
    "agent-control",
    "mcp",
    "scratchpad",
    "obsidian",
    "linear",
    "about",
    "getting-started",
];

pub const PANEL_VIEWS: [&str; 9] = [
    "plan",
    "file",
    "diff",
    "spec",
    "git",
    "browser",
    "obsidiannote",
    "linear",
    "crosssession",
];

fn workspace_id() -> Value {
    json!({"type": "string", "description": "A workspace id from workspace.list"})
}

fn session_id() -> Value {
    json!({"type": "string", "description": "A session id from session.list"})
}

pub(super) fn workspace_only_args() -> Value {
    object(json!({"workspace_id": workspace_id()}), &["workspace_id"])
}

pub(super) fn session_only_args() -> Value {
    object(json!({"session_id": session_id()}), &["session_id"])
}

pub(super) fn workspace_create_args() -> Value {
    object(
        json!({"path": {"type": "string", "description": "Absolute path of a directory"}}),
        &["path"],
    )
}

pub(super) fn workspace_reorder_args() -> Value {
    object(
        json!({"ordered_ids": {
            "type": "array",
            "items": {"type": "string"},
            "description": "Every workspace id, in the new order",
        }}),
        &["ordered_ids"],
    )
}

pub(super) fn workspace_dir_args() -> Value {
    object(
        json!({
            "workspace_id": workspace_id(),
            "dir": {"description": "A directory path, or null or blank to clear the override"},
        }),
        &["workspace_id", "dir"],
    )
}

fn env_shell_item() -> Value {
    json!({
        "type": "object",
        "properties": {
            "label": {"type": "string"},
            "command": {"type": "string", "description": "Runs as code in a shell; blank means none"},
            "cwd": {"type": "string"},
        },
        "required": ["label", "command"],
        "additionalProperties": false,
    })
}

pub(super) fn workspace_env_shells_args() -> Value {
    object(
        json!({
            "workspace_id": workspace_id(),
            "suggestions": {"type": "array", "items": env_shell_item()},
        }),
        &["workspace_id", "suggestions"],
    )
}

pub(super) fn session_env_shells_args() -> Value {
    object(
        json!({
            "session_id": session_id(),
            "env_shells": {"type": "array", "items": env_shell_item()},
        }),
        &["session_id", "env_shells"],
    )
}

pub(super) fn session_create_args() -> Value {
    object(
        json!({
            "workspace_id": workspace_id(),
            "name": {"type": "string", "description": "Shown in the sidebar and used for the branch"},
            "agent": {"type": "string"},
            "prompt": {"type": "string", "description": "The first turn of the new session"},
            "placement": {"type": "string", "enum": PLACEMENT},
            "launch_options": {
                "type": "object",
                "properties": {
                    "permission_preset": {"type": "string"},
                    "startup_command": {"type": "string"},
                    "allow_skip_in_cycle": {"type": "boolean"},
                },
                "additionalProperties": false,
            },
            "permission_preset": {"type": "string", "description": "Same as launch_options.permission_preset"},
            "startup_command": {"type": "string", "description": "Same as launch_options.startup_command"},
            "allow_skip_in_cycle": {"type": "boolean", "description": "Same as launch_options.allow_skip_in_cycle"},
            "env_shells": {"type": "array", "items": env_shell_item()},
        }),
        &["workspace_id", "name"],
    )
}

pub(super) fn session_rename_args() -> Value {
    object(
        json!({
            "session_id": session_id(),
            "name": {"type": "string", "description": "1 to 200 characters"},
        }),
        &["session_id", "name"],
    )
}

pub(super) fn session_send_args() -> Value {
    object(
        json!({
            "session_id": session_id(),
            "text": {"type": "string", "description": "Up to 16000 characters; delivered only when the agent is idle"},
        }),
        &["session_id", "text"],
    )
}

pub(super) fn session_resume_args() -> Value {
    object(
        json!({
            "session_id": session_id(),
            "message": {"type": "string", "description": "Reaches the revived session as its first turn"},
            "placement": {"type": "string", "enum": PLACEMENT},
        }),
        &["session_id"],
    )
}

pub(super) fn session_search_args() -> Value {
    object(
        json!({
            "session_id": session_id(),
            "query": {"type": "string", "description": "Up to 256 characters"},
            "case_sensitive": {"type": "boolean", "default": false},
            "limit": {"type": "integer", "minimum": 1, "maximum": 100, "default": 20},
        }),
        &["session_id", "query"],
    )
}

fn request_id() -> Value {
    json!({"type": "string", "description": "A request id from worktree.list"})
}

pub(super) fn request_only_args() -> Value {
    object(json!({"request_id": request_id()}), &["request_id"])
}

pub(super) fn worktree_approve_args() -> Value {
    object(
        json!({
            "request_id": request_id(),
            "prompt": {"type": "string"},
            "branch": {"type": "string"},
            "preset": {"type": "string"},
            "agent": {"type": "string"},
            "placement": {"type": "string", "enum": PLACEMENT},
        }),
        &["request_id"],
    )
}

pub(super) fn layout_set_args() -> Value {
    object(
        json!({
            "sidebar": {"type": "string", "enum": ["open", "collapsed"]},
            "right_panel": {"type": "string", "enum": ["open", "collapsed"]},
            "fullscreen": {"type": "boolean"},
        }),
        &[],
    )
}

pub(super) fn pane_split_args() -> Value {
    object(json!({"session_id": session_id()}), &[])
}

pub(super) fn pane_close_args() -> Value {
    object(json!({"index": {"type": "integer", "minimum": 0}}), &[])
}

pub(super) fn pane_close_shell_args() -> Value {
    object(json!({"shell_id": {"type": "string"}}), &["shell_id"])
}

pub(super) fn pane_focus_args() -> Value {
    object(
        json!({
            "index": {"type": "integer", "minimum": 0},
            "direction": {"type": "string", "enum": ["left", "right"]},
            "session_id": session_id(),
        }),
        &[],
    )
}

pub(super) fn panel_open_args() -> Value {
    object(
        json!({"view": {"type": "string", "description": PANEL_VIEWS.join(", ")}}),
        &["view"],
    )
}

pub(super) fn tab_open_args() -> Value {
    object(
        json!({
            "type": {"type": "string", "enum": ["file", "diff", "transcript"]},
            "path": {"type": "string", "description": "Absolute, or relative to the worktree of session_id"},
            "session_id": {"type": "string", "description": "Resolves a relative path; the session of a transcript"},
        }),
        &["type"],
    )
}

pub(super) fn tab_focus_args() -> Value {
    object(
        json!({
            "tab_id": {"type": "string"},
            "direction": {"type": "string", "enum": DIRECTIONS},
        }),
        &[],
    )
}

pub(super) fn tab_close_args() -> Value {
    object(
        json!({
            "tab_id": {"type": "string"},
            "discard": {"type": "boolean", "description": "Close a tab that has unsaved edits"},
        }),
        &[],
    )
}

pub(super) fn open_flag_args() -> Value {
    object(json!({"open": {"type": "boolean"}}), &["open"])
}

pub(super) fn quake_shell_focus_args() -> Value {
    object(
        json!({
            "shell_id": {"type": "string"},
            "direction": {"type": "string", "enum": DIRECTIONS},
        }),
        &[],
    )
}

pub(super) fn quake_shell_close_args() -> Value {
    object(json!({"shell_id": {"type": "string"}}), &[])
}

pub(super) fn settings_open_args() -> Value {
    object(
        json!({"section": {"type": "string", "enum": SETTINGS_SECTIONS}}),
        &[],
    )
}

pub(super) fn ui_action_args() -> Value {
    object(
        json!({
            "id": {"type": "string", "description": "A shortcut id from ui.actions"},
            "zone": {"type": "string", "enum": ["terminal", "panel", "sidebar"]},
            "session_id": {"type": "string", "description": "Must be the active session"},
        }),
        &["id"],
    )
}

pub(super) fn ui_workspace_upsert_args() -> Value {
    object(json!({"workspace": {"type": "object"}}), &["workspace"])
}

pub(super) fn ui_workspaces_reordered_args() -> Value {
    object(
        json!({"ordered_ids": {"type": "array", "items": {"type": "string"}}}),
        &["ordered_ids"],
    )
}

pub(super) fn ui_session_renamed_args() -> Value {
    object(
        json!({"session_id": {"type": "string"}, "name": {"type": "string"}}),
        &["session_id", "name"],
    )
}

pub(super) fn escalating_env_shells(args: &Value, field: &str) -> bool {
    args.get(field)
        .and_then(Value::as_array)
        .is_some_and(|shells| {
            shells.iter().any(|shell| {
                shell
                    .get("command")
                    .and_then(Value::as_str)
                    .is_some_and(|command| !command.trim().is_empty())
            })
        })
}

pub(super) fn session_create_is_destructive(args: &Value, _: &AgentControlConfig) -> bool {
    super::registry::has_escalation_input(args) || escalating_env_shells(args, "env_shells")
}

pub(super) fn session_env_shells_is_destructive(args: &Value, _: &AgentControlConfig) -> bool {
    escalating_env_shells(args, "env_shells")
}

pub(super) fn workspace_env_shells_is_destructive(args: &Value, _: &AgentControlConfig) -> bool {
    escalating_env_shells(args, "suggestions")
}

pub(super) fn dir_is_set(args: &Value, _: &AgentControlConfig) -> bool {
    args.get("dir")
        .and_then(Value::as_str)
        .is_some_and(|dir| !dir.trim().is_empty())
}

pub(super) fn tab_close_is_destructive(args: &Value, _: &AgentControlConfig) -> bool {
    args.get("discard") == Some(&Value::Bool(true))
}

pub(crate) fn decided_by_precheck(_: &Value, _: &AgentControlConfig) -> bool {
    false
}

pub(super) fn ui_action_is_destructive(args: &Value, cfg: &AgentControlConfig) -> bool {
    ui_actions::is_destructive(args, cfg)
}
