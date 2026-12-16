use serde_json::{Value, json};

use crate::ctl::commands::schemas::{number, session_scoped, text};
use crate::ctl::registry::{
    CommandSpec, DestructiveRule, Precheck, backend_spec, frontend_spec, with_precheck,
    with_timeout,
};
use crate::ctl::registry_args::{no_args, object};

const NEVER: DestructiveRule = DestructiveRule::Never;
const ALWAYS: DestructiveRule = DestructiveRule::Always;

const LOCAL_SECS: u64 = 20;
const NETWORK_SECS: u64 = 30;

const fn local_read(
    name: &'static str,
    summary: &'static str,
    schema: fn() -> Value,
) -> CommandSpec {
    with_timeout(backend_spec(name, summary, schema, NEVER, true), LOCAL_SECS)
}

const fn network_read(
    name: &'static str,
    summary: &'static str,
    schema: fn() -> Value,
) -> CommandSpec {
    with_timeout(
        backend_spec(name, summary, schema, NEVER, true),
        NETWORK_SECS,
    )
}

const fn local_effect(
    name: &'static str,
    summary: &'static str,
    schema: fn() -> Value,
    destructive: DestructiveRule,
) -> CommandSpec {
    with_timeout(
        backend_spec(name, summary, schema, destructive, false),
        LOCAL_SECS,
    )
}

const fn checked(spec: CommandSpec, name: &'static str) -> CommandSpec {
    with_precheck(spec, Precheck::Integration(name))
}

fn session_only() -> Value {
    session_scoped(json!({}), &[])
}

fn project_path_args() -> Value {
    object(
        json!({"project_path": text("Absolute path of the project folder")}),
        &["project_path"],
    )
}

fn override_set_args() -> Value {
    object(
        json!({
            "project_path": text("Absolute path of the project folder"),
            "agent": {"description": "An agent id from agent.list, or null to remove the override"},
        }),
        &["project_path", "agent"],
    )
}

fn asset_args() -> Value {
    object(
        json!({"asset": text("The name of an asset listed by the last updater.check")}),
        &["asset"],
    )
}

fn provider_args() -> Value {
    object(
        json!({"provider": text("The status page to read: claude or openai")}),
        &["provider"],
    )
}

fn url_args() -> Value {
    object(
        json!({"url": text("An http, https or about:blank URL")}),
        &["url"],
    )
}

fn port_args() -> Value {
    object(
        json!({"port": number("A TCP port from browser.ports", 1, 65_535)}),
        &["port"],
    )
}

fn keymap_set_args() -> Value {
    object(
        json!({
            "action": text("A shortcut id from keymap.list"),
            "keys": text("The new binding, for example ctrl+alt+y or leader g"),
        }),
        &["action", "keys"],
    )
}

fn keymap_set_is_destructive(args: &Value, _: &crate::config::AgentControlConfig) -> bool {
    args.get("action")
        .and_then(Value::as_str)
        .is_some_and(crate::ctl::commands::ui_actions::guarded_by_rule)
}

fn keymap_reset_args() -> Value {
    object(
        json!({"action": text("A shortcut id from keymap.list")}),
        &["action"],
    )
}

fn fonts_prop() -> Value {
    json!({
        "type": "object",
        "properties": {
            "interface": {"type": "string"},
            "terminal": {"type": "string"},
            "markdown": {"type": "string"},
        },
        "required": [],
        "additionalProperties": false,
        "description": "Curated font option ids from the custom theme editor, never a raw font stack",
    })
}

fn theme_create_args() -> Value {
    object(
        json!({
            "base_id": text("A built-in theme id from theme.list"),
            "label": text("A name for the new theme"),
            "primary": text("The accent color as #rrggbb"),
            "fonts": fonts_prop(),
        }),
        &["base_id"],
    )
}

fn theme_update_args() -> Value {
    object(
        json!({
            "id": text("A custom theme id from theme.list"),
            "label": text("A new name"),
            "primary": text("The accent color as #rrggbb"),
            "fonts": fonts_prop(),
        }),
        &["id"],
    )
}

fn theme_delete_args() -> Value {
    object(
        json!({"id": text("A custom theme id from theme.list")}),
        &["id"],
    )
}

fn history_args() -> Value {
    object(
        json!({"limit": {"type": "integer", "minimum": 1, "maximum": 100, "default": 50}}),
        &[],
    )
}

pub static ROWS: &[CommandSpec] = &[
    local_read(
        "session.cost",
        "Read the token usage and cost of a session from its recorded transcript",
        session_only,
    ),
    local_read(
        "session.worktree-status",
        "Say whether a session's worktree has uncommitted changes or commits ahead of the main branch",
        session_only,
    ),
    local_read(
        "agent.list",
        "List the registered agents with detection status, capabilities and permission presets",
        no_args,
    ),
    local_effect(
        "agent.rescan",
        "Rescan the installed agents, the same as the Rescan button in Settings",
        no_args,
        NEVER,
    ),
    local_read(
        "agent.resolve",
        "Resolve the agent a project uses: its override, then the default agent, then claude-code",
        project_path_args,
    ),
    local_read(
        "agent.overrides",
        "List the per-project agent overrides",
        no_args,
    ),
    local_effect(
        "agent.override-set",
        "Set or remove (agent null) the agent override of a project",
        override_set_args,
        NEVER,
    ),
    local_read(
        "hooks.status",
        "Say whether the Claude Code and Codex hooks are registered",
        no_args,
    ),
    local_effect(
        "hooks.setup",
        "Register the Nergal hooks in the Claude Code settings file",
        no_args,
        ALWAYS,
    ),
    local_effect(
        "hooks.setup-codex",
        "Register the Nergal hooks for Codex",
        no_args,
        ALWAYS,
    ),
    network_read(
        "updater.check",
        "Check the latest release and list its assets for updater.download",
        no_args,
    ),
    network_read(
        "updater.release-notes",
        "Read the release notes of the running version",
        no_args,
    ),
    local_read(
        "updater.downloaded",
        "Say whether an asset of the last updater.check is already in the downloads folder",
        asset_args,
    ),
    with_timeout(
        checked(
            backend_spec(
                "updater.download",
                "Download an asset of the last updater.check into the downloads folder; installing stays with the user",
                asset_args,
                ALWAYS,
                false,
            ),
            "updater.download",
        ),
        NETWORK_SECS,
    ),
    local_read(
        "system.health",
        "List the binaries Nergal needs that are missing",
        no_args,
    ),
    local_read(
        "system.diagnostics",
        "Build the diagnostics bundle, with the home directory hidden and secrets masked",
        no_args,
    ),
    network_read(
        "provider.status",
        "Read the status page of a model provider: components and open incidents",
        provider_args,
    ),
    local_read(
        "browser.validate-url",
        "Validate and normalize a URL for the browser panel",
        url_args,
    ),
    local_read(
        "browser.ports",
        "List the listening user ports, without the port that serves the app in a dev build",
        no_args,
    ),
    local_read(
        "browser.port-info",
        "Say which process or container owns a listening port",
        port_args,
    ),
    checked(
        local_effect(
            "browser.kill-port",
            "Stop the process or container that owns a listening port",
            port_args,
            ALWAYS,
        ),
        "browser.kill-port",
    ),
    frontend_spec(
        "keymap.list",
        "List every shortcut with its binding, default and whether it is locked or overridden",
        no_args,
        NEVER,
        true,
    ),
    frontend_spec(
        "keymap.set",
        "Rebind a shortcut after the same checks as the Settings keymap editor; rebinding an action that ui.action would ask about asks too",
        keymap_set_args,
        DestructiveRule::Depends {
            when: "the shortcut belongs to an action that ui.action asks about (push, merge, clear tasks and the like)",
            predicate: keymap_set_is_destructive,
        },
        false,
    ),
    frontend_spec(
        "keymap.reset",
        "Restore the default binding of one shortcut",
        keymap_reset_args,
        NEVER,
        false,
    ),
    frontend_spec(
        "keymap.reset-all",
        "Remove every shortcut override",
        no_args,
        ALWAYS,
        false,
    ),
    frontend_spec(
        "theme.custom-create",
        "Create a custom theme from a built-in one",
        theme_create_args,
        NEVER,
        false,
    ),
    frontend_spec(
        "theme.custom-update",
        "Change the label, accent color or fonts of a custom theme",
        theme_update_args,
        NEVER,
        false,
    ),
    frontend_spec(
        "theme.custom-delete",
        "Delete a custom theme",
        theme_delete_args,
        ALWAYS,
        false,
    ),
    frontend_spec(
        "notification.history",
        "Read the toast history, newest first",
        history_args,
        NEVER,
        true,
    ),
    frontend_spec(
        "notification.clear",
        "Empty the toast history",
        no_args,
        NEVER,
        false,
    ),
];
