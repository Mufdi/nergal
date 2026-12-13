use serde_json::{Value, json};

use crate::config::AgentControlConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Executor {
    Backend,
    Frontend,
}

#[derive(Clone, Copy)]
pub enum DestructiveRule {
    Always,
    Never,
    Depends {
        when: &'static str,
        predicate: fn(&Value, &AgentControlConfig) -> bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Precheck {
    CreateWorktree,
}

pub struct CommandSpec {
    pub name: &'static str,
    pub summary: &'static str,
    pub args_schema: fn() -> Value,
    pub destructive: DestructiveRule,
    pub read_only: bool,
    pub executor: Executor,
    pub timeout_secs: u64,
    pub public: bool,
    pub precheck: Option<Precheck>,
}

const FRONTEND_WAIT_SECS: u64 = 10;

fn object(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

fn no_args() -> Value {
    object(json!({}), &[])
}

fn help_args() -> Value {
    object(
        json!({"command": {"type": "string", "description": "Show only this command"}}),
        &[],
    )
}

fn agent_control_set_args() -> Value {
    object(
        json!({
            "enabled": {"type": "boolean", "description": "Turn agent control on or off"},
            "free_mode": {"type": "boolean", "description": "Skip confirmation dialogs for destructive commands"},
        }),
        &[],
    )
}

fn settings_get_args() -> Value {
    object(
        json!({"key": {"type": "string", "description": "Dot path of a setting; omit for the whole config"}}),
        &[],
    )
}

fn settings_set_args() -> Value {
    object(
        json!({
            "key": {"type": "string", "description": "Dot path of an allowlisted setting (see settings.list)"},
            "value": {"description": "The new value; its type must match the setting"},
        }),
        &["key", "value"],
    )
}

fn theme_set_args() -> Value {
    object(
        json!({"id": {"type": "string", "description": "A theme id from theme.list"}}),
        &["id"],
    )
}

fn session_list_args() -> Value {
    object(
        json!({"workspace_id": {"type": "string", "description": "Only sessions of this workspace"}}),
        &[],
    )
}

fn create_worktree_args() -> Value {
    object(
        json!({
            "prompt": {"type": "string", "description": "The first turn of the new session"},
            "workspace_id": {"type": "string"},
            "session_id": {"type": "string", "description": "Use the workspace of this session"},
            "branch_name": {"type": "string"},
            "agent": {"type": "string"},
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
            "placement": {"type": "string", "enum": ["focused", "side"]},
        }),
        &["prompt"],
    )
}

fn open_args() -> Value {
    object(
        json!({
            "session_id": {"type": "string"},
            "placement": {"type": "string", "enum": ["focused", "side"]},
        }),
        &["session_id"],
    )
}

fn close_args() -> Value {
    object(json!({"session_id": {"type": "string"}}), &["session_id"])
}

fn activity_list_args() -> Value {
    object(
        json!({
            "limit": {"type": "integer", "minimum": 1, "maximum": 200, "default": 50},
            "before_id": {"type": "integer"},
        }),
        &[],
    )
}

fn activate_new_args() -> Value {
    object(
        json!({
            "session": {"type": "object"},
            "kind": {"type": "string", "enum": ["create", "resume"]},
            "placement": {"type": "string", "enum": ["focused", "side"]},
        }),
        &["session", "kind"],
    )
}

/// A flat `permission_preset` / `startup_command` / `allow_skip_in_cycle` is the
/// same input as its `launch_options` field, so the dialog cannot be skipped by
/// choosing the other spelling.
pub fn launch_option<'a>(args: &'a Value, name: &str) -> Option<&'a Value> {
    args.get("launch_options")
        .and_then(|options| options.get(name))
        .or_else(|| args.get(name))
}

pub fn has_escalation_input(args: &Value) -> bool {
    launch_option(args, "permission_preset").and_then(Value::as_str) == Some("bypass")
        || launch_option(args, "startup_command")
            .and_then(Value::as_str)
            .is_some_and(|command| !command.trim().is_empty())
        || launch_option(args, "allow_skip_in_cycle").and_then(Value::as_bool) == Some(true)
}

/// The stored options live in the database, so `execute` decides this rule where it can read
/// them; the arguments alone never make `session.open` destructive.
fn decided_from_stored_session(_: &Value, _: &AgentControlConfig) -> bool {
    false
}

fn create_worktree_is_destructive(args: &Value, _: &AgentControlConfig) -> bool {
    has_escalation_input(args)
}

fn settings_set_is_destructive(args: &Value, _: &AgentControlConfig) -> bool {
    let Some(key) = args.get("key").and_then(Value::as_str) else {
        return false;
    };
    let Some(setting) = super::commands::settable::lookup(key) else {
        return false;
    };
    if !setting.destructive {
        return false;
    }
    match setting.kind {
        super::commands::settable::SettableKind::Bool => {
            args.get("value") == Some(&Value::Bool(true))
        }
        _ => true,
    }
}

fn agent_control_set_is_destructive(args: &Value, stored: &AgentControlConfig) -> bool {
    turns_on(args, "enabled", stored.enabled)
        || turns_on(args, "free_mode", stored.effective_free_mode())
}

fn turns_on(args: &Value, name: &str, stored: bool) -> bool {
    !stored && args.get(name) == Some(&Value::Bool(true))
}

const fn spec(
    name: &'static str,
    summary: &'static str,
    args_schema: fn() -> Value,
    destructive: DestructiveRule,
    read_only: bool,
    executor: Executor,
) -> CommandSpec {
    CommandSpec {
        name,
        summary,
        args_schema,
        destructive,
        read_only,
        executor,
        timeout_secs: FRONTEND_WAIT_SECS,
        public: true,
        precheck: None,
    }
}

static REGISTRY: [CommandSpec; 16] = [
    spec(
        "help",
        "List the commands, or describe one",
        help_args,
        DestructiveRule::Never,
        true,
        Executor::Backend,
    ),
    spec(
        "agent-control.status",
        "Show the agent control and free mode switches",
        no_args,
        DestructiveRule::Never,
        true,
        Executor::Backend,
    ),
    spec(
        "agent-control.set",
        "Turn agent control or free mode on or off; turning one on asks the user",
        agent_control_set_args,
        DestructiveRule::Depends {
            when: "the call turns a switch on",
            predicate: agent_control_set_is_destructive,
        },
        false,
        Executor::Backend,
    ),
    spec(
        "settings.list",
        "List the settings that settings.set can change",
        no_args,
        DestructiveRule::Never,
        true,
        Executor::Backend,
    ),
    spec(
        "settings.get",
        "Read the whole config or one setting",
        settings_get_args,
        DestructiveRule::Never,
        true,
        Executor::Backend,
    ),
    spec(
        "settings.set",
        "Change one allowlisted setting",
        settings_set_args,
        DestructiveRule::Depends {
            when: "the setting runs code, moves a path the app executes, raises a limit, or turns a capability on",
            predicate: settings_set_is_destructive,
        },
        false,
        Executor::Backend,
    ),
    spec(
        "theme.list",
        "List the themes and the current one",
        no_args,
        DestructiveRule::Never,
        true,
        Executor::Frontend,
    ),
    spec(
        "theme.set",
        "Apply a theme",
        theme_set_args,
        DestructiveRule::Never,
        false,
        Executor::Frontend,
    ),
    spec(
        "workspace.list",
        "List the workspaces",
        no_args,
        DestructiveRule::Never,
        true,
        Executor::Backend,
    ),
    spec(
        "session.list",
        "List the sessions, optionally of one workspace",
        session_list_args,
        DestructiveRule::Never,
        true,
        Executor::Backend,
    ),
    CommandSpec {
        precheck: Some(Precheck::CreateWorktree),
        ..spec(
            "session.create-worktree",
            "Create a worktree session and send it a first prompt",
            create_worktree_args,
            DestructiveRule::Depends {
                when: "a launch option bypasses permissions or runs a startup command",
                predicate: create_worktree_is_destructive,
            },
            false,
            Executor::Backend,
        )
    },
    spec(
        "session.open",
        "Open a session in the window",
        open_args,
        DestructiveRule::Depends {
            when: "the session is inactive and its stored launch options use the bypass preset, a startup command or skip-in-cycle",
            predicate: decided_from_stored_session,
        },
        false,
        Executor::Backend,
    ),
    spec(
        "session.close",
        "Close a session's tab",
        close_args,
        DestructiveRule::Never,
        false,
        Executor::Backend,
    ),
    spec(
        "activity.list",
        "List the agent activity log, newest first",
        activity_list_args,
        DestructiveRule::Never,
        true,
        Executor::Backend,
    ),
    CommandSpec {
        public: false,
        ..spec(
            "session.activate-new",
            "Open a session the backend just created",
            activate_new_args,
            DestructiveRule::Never,
            false,
            Executor::Frontend,
        )
    },
    CommandSpec {
        public: false,
        ..spec(
            "session.tabs",
            "List the session ids that have a tab",
            no_args,
            DestructiveRule::Never,
            true,
            Executor::Frontend,
        )
    },
];

#[allow(dead_code)]
pub fn execution_allowance(_command: &str) -> std::time::Duration {
    unimplemented!("execution_allowance")
}

#[allow(dead_code)]
pub fn confirm_wait(
    _budget: super::CallBudget,
    _allowance: std::time::Duration,
) -> std::time::Duration {
    unimplemented!("confirm_wait")
}

pub fn registry() -> &'static [CommandSpec] {
    &REGISTRY
}

pub fn find(name: &str) -> Option<&'static CommandSpec> {
    registry().iter().find(|spec| spec.name == name)
}

pub fn read_only(name: &str) -> bool {
    find(name).is_some_and(|spec| spec.read_only)
}

impl CommandSpec {
    pub fn to_json(&self) -> Value {
        let (destructive, when) = match self.destructive {
            DestructiveRule::Always => ("always", None),
            DestructiveRule::Never => ("never", None),
            DestructiveRule::Depends { when, .. } => ("depends", Some(when)),
        };
        json!({
            "name": self.name,
            "summary": self.summary,
            "args_schema": (self.args_schema)(),
            "destructive": destructive,
            "destructive_when": when,
            "read_only": self.read_only,
            "executor": match self.executor {
                Executor::Backend => "backend",
                Executor::Frontend => "frontend",
            },
        })
    }
}

pub fn help_json(status: Option<AgentControlConfig>, app_running: bool) -> Value {
    let commands: Vec<Value> = registry()
        .iter()
        .filter(|spec| spec.public)
        .map(CommandSpec::to_json)
        .collect();
    json!({
        "app_running": app_running,
        "agent_control": status.map(|s| json!({"enabled": s.enabled, "free_mode": s.free_mode})),
        "commands": commands,
    })
}

#[cfg(test)]
#[path = "registry_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "registry_create_args_tests.rs"]
mod create_args_tests;
