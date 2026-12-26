use std::time::Duration;

use serde_json::{Value, json};

use super::registry_args::{self as args, no_args, object};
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
    CreateSession,
    SendTarget,
    ResumeTarget,
    OpenTarget,
    ApproveRequest,
    DeleteSession,
    DeleteWorkspace,
    UiAction,
    RenameSession,
    FrontendReady,
    ResolveSession,
    ResolvePath,
    OpenspecWrite,
    PlanReview,
    PlanTarget,
    Cleanup,
    GhAvailable,
    PrMerge,
    PlanNoteDelete,
    SpecNoteDelete,
    Publish,
    PublishMerge,
    PublishCompleteMerge,
    PublishGh,
    PublishShip,
    StashEntry,
    NotesClear,
    SpecNotesClear,
    TaskScope,
    BrowserAccess,
    Integration(&'static str),
}

#[derive(Clone, Copy)]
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

pub(crate) fn create_worktree_args() -> Value {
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

fn browser_access_set_args() -> Value {
    object(
        json!({
            "enabled": {"type": "boolean", "description": "Turn the browser permission of the session on or off"},
            "session_id": {"type": "string", "description": "Defaults to the caller's own session"},
        }),
        &["enabled"],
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

/// The part of the escalation rule that needs no agent; `session_escalates` builds on the same
/// `launch_escalates`, so the two cannot drift.
pub fn has_escalation_input(args: &Value) -> bool {
    matches!(
        super::commands::session::launch_options_from(args),
        Ok(Some(options)) if crate::mcp::worktree_sessions::launch_escalates(&options)
    )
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
        _ => !args
            .get("value")
            .and_then(Value::as_str)
            .is_some_and(|value| setting.safe_values.contains(&value)),
    }
}

fn agent_control_set_is_destructive(args: &Value, stored: &AgentControlConfig) -> bool {
    turns_on(args, "enabled", stored.enabled)
        || turns_on(args, "free_mode", stored.effective_free_mode())
}

fn turns_on(args: &Value, name: &str, stored: bool) -> bool {
    !stored && args.get(name) == Some(&Value::Bool(true))
}

pub(crate) const fn spec(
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

pub(crate) const fn frontend_spec(
    name: &'static str,
    summary: &'static str,
    args_schema: fn() -> Value,
    destructive: DestructiveRule,
    read_only: bool,
) -> CommandSpec {
    spec(
        name,
        summary,
        args_schema,
        destructive,
        read_only,
        Executor::Frontend,
    )
}

pub(crate) const fn backend_spec(
    name: &'static str,
    summary: &'static str,
    args_schema: fn() -> Value,
    destructive: DestructiveRule,
    read_only: bool,
) -> CommandSpec {
    spec(
        name,
        summary,
        args_schema,
        destructive,
        read_only,
        Executor::Backend,
    )
}

pub(crate) const fn internal_spec(
    name: &'static str,
    summary: &'static str,
    args_schema: fn() -> Value,
    read_only: bool,
) -> CommandSpec {
    CommandSpec {
        public: false,
        ..frontend_spec(
            name,
            summary,
            args_schema,
            DestructiveRule::Never,
            read_only,
        )
    }
}

pub(crate) const fn with_precheck(spec: CommandSpec, precheck: Precheck) -> CommandSpec {
    CommandSpec {
        precheck: Some(precheck),
        ..spec
    }
}

pub(crate) const fn with_timeout(spec: CommandSpec, secs: u64) -> CommandSpec {
    CommandSpec {
        timeout_secs: secs,
        ..spec
    }
}

static REGISTRY: &[CommandSpec] = &[
    backend_spec(
        "help",
        "List the commands, or describe one",
        help_args,
        DestructiveRule::Never,
        true,
    ),
    backend_spec(
        "agent-control.status",
        "Show the agent control and free mode switches",
        no_args,
        DestructiveRule::Never,
        true,
    ),
    backend_spec(
        "agent-control.set",
        "Turn agent control or free mode on or off; turning one on asks the user",
        agent_control_set_args,
        DestructiveRule::Depends {
            when: "the call turns a switch on",
            predicate: agent_control_set_is_destructive,
        },
        false,
    ),
    backend_spec(
        "settings.list",
        "List the settings that settings.set can change",
        no_args,
        DestructiveRule::Never,
        true,
    ),
    backend_spec(
        "settings.get",
        "Read the whole config or one setting",
        settings_get_args,
        DestructiveRule::Never,
        true,
    ),
    with_precheck(
        backend_spec(
            "settings.set",
            "Change one allowlisted setting",
            settings_set_args,
            DestructiveRule::Depends {
                when: "the setting runs code, moves a path the app executes, raises a limit, or turns a capability on",
                predicate: settings_set_is_destructive,
            },
            false,
        ),
        Precheck::Integration("settings.set"),
    ),
    frontend_spec(
        "theme.list",
        "List the themes and the current one",
        no_args,
        DestructiveRule::Never,
        true,
    ),
    frontend_spec(
        "theme.set",
        "Apply a theme",
        theme_set_args,
        DestructiveRule::Never,
        false,
    ),
    backend_spec(
        "workspace.list",
        "List the workspaces",
        no_args,
        DestructiveRule::Never,
        true,
    ),
    backend_spec(
        "session.list",
        "List the sessions, optionally of one workspace",
        session_list_args,
        DestructiveRule::Never,
        true,
    ),
    with_precheck(
        backend_spec(
            "session.create-worktree",
            "Create a worktree session and send it a first prompt",
            create_worktree_args,
            DestructiveRule::Depends {
                when: "a launch option bypasses permissions or runs a startup command",
                predicate: create_worktree_is_destructive,
            },
            false,
        ),
        Precheck::CreateWorktree,
    ),
    with_precheck(
        backend_spec(
            "session.open",
            "Open a session in the window",
            open_args,
            DestructiveRule::Depends {
                when: "the session is inactive and its stored launch options run without approval prompts",
                predicate: args::decided_by_precheck,
            },
            false,
        ),
        Precheck::OpenTarget,
    ),
    with_precheck(
        backend_spec(
            "browser.access-set",
            "Turn the browser permission of a session on or off",
            browser_access_set_args,
            DestructiveRule::Depends {
                when: "the session permission is off",
                predicate: args::decided_by_precheck,
            },
            false,
        ),
        Precheck::BrowserAccess,
    ),
    backend_spec(
        "session.close",
        "Close a session's tab",
        close_args,
        DestructiveRule::Never,
        false,
    ),
    backend_spec(
        "activity.list",
        "List the agent activity log, newest first",
        activity_list_args,
        DestructiveRule::Never,
        true,
    ),
    CommandSpec {
        public: false,
        ..frontend_spec(
            "session.activate-new",
            "Open a session the backend just created",
            activate_new_args,
            DestructiveRule::Never,
            false,
        )
    },
    CommandSpec {
        public: false,
        ..frontend_spec(
            "session.tabs",
            "List the session ids that have a tab",
            no_args,
            DestructiveRule::Never,
            true,
        )
    },
    backend_spec(
        "workspace.get",
        "Read one workspace with its sessions and env shell suggestions",
        args::workspace_only_args,
        DestructiveRule::Never,
        true,
    ),
    backend_spec(
        "workspace.create",
        "Add a directory as a workspace; an existing path returns the existing workspace",
        args::workspace_create_args,
        DestructiveRule::Never,
        false,
    ),
    with_precheck(
        backend_spec(
            "workspace.delete",
            "Delete a workspace through the sidebar flow, with its Undo window; without a dialog, worktrees with uncommitted work are kept",
            args::workspace_only_args,
            DestructiveRule::Always,
            false,
        ),
        Precheck::DeleteWorkspace,
    ),
    backend_spec(
        "workspace.reorder",
        "Set the order of the workspaces in the sidebar",
        args::workspace_reorder_args,
        DestructiveRule::Never,
        false,
    ),
    backend_spec(
        "workspace.set-openspec-dir",
        "Set or clear the OpenSpec directory of a workspace",
        args::workspace_dir_args,
        DestructiveRule::Depends {
            when: "the call sets a directory the app reads and writes",
            predicate: args::dir_is_set,
        },
        false,
    ),
    backend_spec(
        "workspace.set-plans-dir",
        "Set or clear the plans directory of a workspace",
        args::workspace_dir_args,
        DestructiveRule::Depends {
            when: "the call sets a directory the app reads and writes",
            predicate: args::dir_is_set,
        },
        false,
    ),
    backend_spec(
        "workspace.set-env-shells",
        "Set the env shell suggestions of a workspace",
        args::workspace_env_shells_args,
        DestructiveRule::Depends {
            when: "a suggestion carries a command that runs in a shell",
            predicate: args::workspace_env_shells_is_destructive,
        },
        false,
    ),
    backend_spec(
        "workspace.init-git",
        "Run git init in a workspace that is not a repository; idempotent",
        args::workspace_only_args,
        DestructiveRule::Always,
        false,
    ),
    with_precheck(
        backend_spec(
            "session.create",
            "Create a session in a workspace, with an optional first prompt",
            args::session_create_args,
            DestructiveRule::Depends {
                when: "a launch option bypasses permissions or runs a startup command, or an env shell carries a command",
                predicate: args::session_create_is_destructive,
            },
            false,
        ),
        Precheck::CreateSession,
    ),
    with_precheck(
        backend_spec(
            "session.rename",
            "Rename a session; renaming a session other than your own asks first",
            args::session_rename_args,
            DestructiveRule::Never,
            false,
        ),
        Precheck::RenameSession,
    ),
    with_precheck(
        backend_spec(
            "session.delete",
            "Delete a session through the sidebar flow, with its Undo window",
            args::session_only_args,
            DestructiveRule::Always,
            false,
        ),
        Precheck::DeleteSession,
    ),
    with_precheck(
        backend_spec(
            "session.send",
            "Type a prompt into a live session that is idle; nothing is queued",
            args::session_send_args,
            DestructiveRule::Depends {
                when: "the target runs without approval prompts or has browser control",
                predicate: args::decided_by_precheck,
            },
            false,
        ),
        Precheck::SendTarget,
    ),
    with_precheck(
        backend_spec(
            "session.resume",
            "Revive a session that has no live terminal and no open tab",
            args::session_resume_args,
            DestructiveRule::Depends {
                when: "the revived session runs without approval prompts or has browser control",
                predicate: args::decided_by_precheck,
            },
            false,
        ),
        Precheck::ResumeTarget,
    ),
    backend_spec(
        "session.set-env-shells",
        "Set the env shells of a session",
        args::session_env_shells_args,
        DestructiveRule::Depends {
            when: "an env shell carries a command that runs in a shell",
            predicate: args::session_env_shells_is_destructive,
        },
        false,
    ),
    backend_spec(
        "session.search-output",
        "Search the terminal output of a live session",
        args::session_search_args,
        DestructiveRule::Never,
        true,
    ),
    backend_spec(
        "worktree.list",
        "List the worktree requests waiting for approval",
        no_args,
        DestructiveRule::Never,
        true,
    ),
    with_precheck(
        backend_spec(
            "worktree.approve",
            "Approve a worktree request, optionally editing it",
            args::worktree_approve_args,
            DestructiveRule::Always,
            false,
        ),
        Precheck::ApproveRequest,
    ),
    backend_spec(
        "worktree.deny",
        "Deny a worktree request",
        args::request_only_args,
        DestructiveRule::Never,
        false,
    ),
    frontend_spec(
        "layout.get",
        "Read the panes, panels, quake, zen and sidebar state of the window",
        no_args,
        DestructiveRule::Never,
        true,
    ),
    frontend_spec(
        "layout.set",
        "Open or collapse the sidebar and the right panel, or set fullscreen",
        args::layout_set_args,
        DestructiveRule::Never,
        false,
    ),
    frontend_spec(
        "pane.split",
        "Show a session in a new pane beside the focused one",
        args::pane_split_args,
        DestructiveRule::Never,
        false,
    ),
    frontend_spec(
        "pane.close",
        "Close a session pane; the session keeps running",
        args::pane_close_args,
        DestructiveRule::Never,
        false,
    ),
    frontend_spec(
        "pane.close-shell",
        "Close a shell pane, which ends the shell",
        args::pane_close_shell_args,
        DestructiveRule::Always,
        false,
    ),
    frontend_spec(
        "pane.focus",
        "Focus a pane by index, direction or session",
        args::pane_focus_args,
        DestructiveRule::Never,
        false,
    ),
    frontend_spec(
        "pane.open-shell",
        "Open a shell pane beside the focused one",
        no_args,
        DestructiveRule::Never,
        false,
    ),
    frontend_spec(
        "panel.open",
        "Open a view of the right panel; never closes one",
        args::panel_open_args,
        DestructiveRule::Never,
        false,
    ),
    frontend_spec(
        "panel.close",
        "Close the open view of the right panel",
        no_args,
        DestructiveRule::Never,
        false,
    ),
    frontend_spec(
        "tab.list",
        "List the tabs of the right panel",
        no_args,
        DestructiveRule::Never,
        true,
    ),
    frontend_spec(
        "tab.open",
        "Open a file, diff or transcript tab",
        args::tab_open_args,
        DestructiveRule::Never,
        false,
    ),
    frontend_spec(
        "tab.reopen",
        "Reopen the last closed tab",
        no_args,
        DestructiveRule::Never,
        false,
    ),
    frontend_spec(
        "tab.focus",
        "Focus a tab by id or by direction",
        args::tab_focus_args,
        DestructiveRule::Never,
        false,
    ),
    frontend_spec(
        "tab.close",
        "Close a tab; a tab with unsaved edits needs discard",
        args::tab_close_args,
        DestructiveRule::Depends {
            when: "the call discards unsaved edits",
            predicate: args::tab_close_is_destructive,
        },
        false,
    ),
    frontend_spec(
        "quake.set",
        "Open or close the quake terminal of the active session; does not take keyboard focus",
        args::open_flag_args,
        DestructiveRule::Never,
        false,
    ),
    frontend_spec(
        "quake.shell-new",
        "Add a shell to the quake terminal",
        no_args,
        DestructiveRule::Never,
        false,
    ),
    frontend_spec(
        "quake.shell-focus",
        "Focus a quake shell by id or direction",
        args::quake_shell_focus_args,
        DestructiveRule::Never,
        false,
    ),
    frontend_spec(
        "quake.shell-close",
        "Close a quake shell, which ends it",
        args::quake_shell_close_args,
        DestructiveRule::Always,
        false,
    ),
    frontend_spec(
        "zen.set",
        "Open or close the Zen view of the active panel",
        args::open_flag_args,
        DestructiveRule::Never,
        false,
    ),
    frontend_spec(
        "settings.open",
        "Open the Settings panel, optionally at a section",
        args::settings_open_args,
        DestructiveRule::Never,
        false,
    ),
    frontend_spec(
        "settings.close",
        "Close the Settings panel",
        no_args,
        DestructiveRule::Never,
        false,
    ),
    frontend_spec(
        "palette.set",
        "Open or close the command palette; does not take keyboard focus",
        args::open_flag_args,
        DestructiveRule::Never,
        false,
    ),
    backend_spec(
        "ui.actions",
        "List every keyboard action with its class and destructive rule",
        no_args,
        DestructiveRule::Never,
        true,
    ),
    with_precheck(
        frontend_spec(
            "ui.action",
            "Run a keyboard action by id; prefer the typed command when one exists",
            args::ui_action_args,
            DestructiveRule::Depends {
                when: "the action deletes or ships something, or closes a shell or a session tab",
                predicate: args::ui_action_is_destructive,
            },
            false,
        ),
        Precheck::UiAction,
    ),
    internal_spec(
        "ui.pending-deletes",
        "List the ids in their delete grace window",
        no_args,
        true,
    ),
    internal_spec(
        "ui.workspace-upsert",
        "Add or replace a workspace in the sidebar",
        args::ui_workspace_upsert_args,
        false,
    ),
    internal_spec(
        "ui.workspaces-reordered",
        "Apply a workspace order to the sidebar",
        args::ui_workspaces_reordered_args,
        false,
    ),
    internal_spec(
        "ui.session-renamed",
        "Apply a session name to the sidebar",
        args::ui_session_renamed_args,
        false,
    ),
    internal_spec(
        "ui.workspace-delete",
        "Start the delete flow of a workspace",
        args::workspace_only_args,
        false,
    ),
    internal_spec(
        "ui.session-delete",
        "Start the delete flow of a session",
        args::session_only_args,
        false,
    ),
    internal_spec(
        "ui.openspec-retarget",
        "Point the OpenSpec watcher at the directory of a workspace",
        args::workspace_only_args,
        false,
    ),
    internal_spec(
        "browser.tab-open",
        "Open a browser tab for an agent in the session panel",
        || {
            object(
                json!({"session_id": {"type": "string"}, "url": {"type": "string"}}),
                &["session_id", "url"],
            )
        },
        false,
    ),
    internal_spec(
        "browser.tab-close",
        "Close a browser tab of the session panel",
        || {
            object(
                json!({"session_id": {"type": "string"}, "tab_id": {"type": "string"}}),
                &["session_id", "tab_id"],
            )
        },
        false,
    ),
];

const CREATING_COMMANDS: [&str; 4] = [
    "session.create",
    "session.create-worktree",
    "session.resume",
    "worktree.approve",
];

const CREATING_ALLOWANCE: Duration = Duration::from_secs(60);
const BUDGET_MARGIN: Duration = Duration::from_secs(5);

pub fn is_creating(command: &str) -> bool {
    CREATING_COMMANDS.contains(&command)
}

pub fn execution_allowance(command: &str) -> Duration {
    if CREATING_COMMANDS.contains(&command) {
        return CREATING_ALLOWANCE;
    }
    Duration::from_secs(find(command).map_or(FRONTEND_WAIT_SECS, |spec| spec.timeout_secs))
}

/// An Allow must leave the command its whole allowance inside the client's budget, so the
/// dialog closes early enough for that.
pub fn confirm_wait(budget: super::CallBudget, allowance: Duration) -> Duration {
    super::CONFIRM_TIMEOUT.min(
        budget
            .total
            .saturating_sub(allowance)
            .saturating_sub(BUDGET_MARGIN),
    )
}

static ALL: std::sync::LazyLock<Vec<CommandSpec>> = std::sync::LazyLock::new(|| {
    REGISTRY
        .iter()
        .chain(super::commands::git_files::REGISTRY.iter())
        .chain(super::commands::integrations::rows().iter())
        .copied()
        .collect()
});

pub fn registry() -> &'static [CommandSpec] {
    ALL.as_slice()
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

#[cfg(test)]
#[path = "registry_git_files_tests.rs"]
mod git_files_tests;

#[cfg(test)]
#[path = "registry_focus_help_tests.rs"]
mod focus_help_tests;
