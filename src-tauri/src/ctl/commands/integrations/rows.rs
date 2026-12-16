use serde_json::{Value, json};

use crate::ctl::commands::schemas::{number, session_scoped, text};
use crate::ctl::registry::{
    CommandSpec, DestructiveRule, Precheck, backend_spec, frontend_spec, internal_spec,
    with_precheck, with_timeout,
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

/// `browser-agent-stop` has rule `Never` in `ui.action` but is the user's stop chord for the
/// browser agent, so moving it needs the same consent as a guarded action.
fn keymap_action_is_protected(id: &str) -> bool {
    id == "browser-agent-stop" || crate::ctl::commands::ui_actions::guarded_by_rule(id)
}

fn keymap_set_is_destructive(args: &Value, _: &crate::config::AgentControlConfig) -> bool {
    args.get("action")
        .and_then(Value::as_str)
        .is_some_and(keymap_action_is_protected)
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

fn tab_args() -> Value {
    object(
        json!({"tab_id": text("A note id from scratchpad.tabs")}),
        &["tab_id"],
    )
}

fn panel_args() -> Value {
    object(
        json!({"panel_id": text("The panel id, scratchpad for the Scratchpad window")}),
        &["panel_id"],
    )
}

fn set_geometry_args() -> Value {
    object(
        json!({
            "panel_id": text("The panel id, scratchpad for the Scratchpad window"),
            "geometry_json": text("The window position and size as a JSON text"),
            "opacity": {"type": "number", "minimum": 0, "maximum": 1, "description": "Window opacity from 0 to 1"},
        }),
        &["panel_id", "geometry_json", "opacity"],
    )
}

fn scratchpad_write_args() -> Value {
    object(
        json!({
            "tab_id": text("A note id from scratchpad.tabs"),
            "content": text("The text to add to the note, or the new whole text in replace mode (at most 20000 characters)"),
            "mode": {"type": "string", "enum": ["append", "replace"], "default": "append", "description": "append adds to the end; replace overwrites the note and asks the user first"},
            "expected_hash": text("The hash from scratchpad.read; the write is refused when the note changed since"),
        }),
        &["tab_id", "content"],
    )
}

fn scratchpad_write_is_destructive(args: &Value, _: &crate::config::AgentControlConfig) -> bool {
    args.get("mode").and_then(Value::as_str) == Some("replace")
}

fn editors_args() -> Value {
    no_args()
}

fn summary_set_args() -> Value {
    object(
        json!({
            "backend": {"type": "string", "enum": ["off", "agent_cli", "api_key"], "description": "Which backend writes summaries; off reads no transcript and runs no model"},
            "agent_command": {"description": "The headless agent command for agent_cli, or null to use the default"},
            "api_base_url": {"description": "An OpenAI-compatible base URL for api_key, or null to clear"},
            "api_model": {"description": "The model id for api_key, or null to clear"},
        }),
        &[],
    )
}

fn summary_set_is_destructive(args: &Value, _: &crate::config::AgentControlConfig) -> bool {
    let set = |field: &str| args.get(field).is_some_and(|value| !value.is_null());
    let backend_on = args
        .get("backend")
        .and_then(Value::as_str)
        .is_some_and(|backend| backend != "off");
    backend_on || set("agent_command") || set("api_base_url")
}

fn project_disabled_args() -> Value {
    object(
        json!({
            "project_path": text("Absolute path of the project folder"),
            "disabled": {"type": "boolean", "description": "true opts the project out of summaries; false opts it back in and asks the user"},
        }),
        &["project_path", "disabled"],
    )
}

fn summary_enabling_is_destructive(args: &Value, _: &crate::config::AgentControlConfig) -> bool {
    args.get("disabled") != Some(&Value::Bool(true))
}

fn api_key_args() -> Value {
    object(
        json!({"api_key": text("The API key; it is kept in the system keyring and never shown again")}),
        &["api_key"],
    )
}

fn workspace_only() -> Value {
    object(
        json!({"workspace_id": text("A workspace id from workspace.list")}),
        &["workspace_id"],
    )
}

fn obsidian_uri_args() -> Value {
    object(
        json!({
            "workspace_id": text("A workspace id from workspace.list"),
            "path": text("Absolute path of a note inside the vault"),
            "heading": text("A heading inside the note"),
            "block": text("A block id inside the note"),
        }),
        &["workspace_id", "path"],
    )
}

fn pins_args() -> Value {
    session_scoped(
        json!({"workspace_id": text("Read the default pins of a workspace instead of a session's pins")}),
        &[],
    )
}

fn read_note_args() -> Value {
    object(
        json!({
            "workspace_id": text("A workspace id from workspace.list"),
            "session_id": text("A session id; its workspace's vault is used when workspace_id is absent"),
            "path": text("A Markdown note inside the vault, absolute or relative to the vault folder"),
        }),
        &["path"],
    )
}

fn resolve_note_args() -> Value {
    object(
        json!({
            "workspace_id": text("A workspace id from workspace.list"),
            "name": text("A wikilink target such as Projects/Alpha or Alpha"),
        }),
        &["workspace_id", "name"],
    )
}

fn config_set_args() -> Value {
    object(
        json!({
            "workspace_id": text("A workspace id from workspace.list"),
            "config": {"type": "object", "description": "The settings to change; the others keep their value. Fields: vault_root, vault_name, session_log_path, quick_capture_path, moc_path, templates_path, backlinks_enabled, render_wikilinks, search_subdir, default_pinned_note_paths"},
        }),
        &["workspace_id", "config"],
    )
}

fn project_note_args() -> Value {
    object(
        json!({
            "workspace_id": text("A workspace id from workspace.list"),
            "target_path": text("Where to create the project index note inside the vault"),
        }),
        &["workspace_id", "target_path"],
    )
}

fn quick_capture_args() -> Value {
    object(
        json!({
            "workspace_id": text("A workspace id from workspace.list"),
            "text": {"type": "string", "maxLength": 20000, "description": "The text to append to the quick capture note"},
        }),
        &["workspace_id", "text"],
    )
}

fn pin_args() -> Value {
    session_scoped(
        json!({"path": text("A Markdown note inside the vault, absolute or relative to the vault folder")}),
        &["path"],
    )
}

fn thread_args() -> Value {
    object(
        json!({"thread_id": text("A thread id from crosssession.threads")}),
        &["thread_id"],
    )
}

fn participants_prop() -> Value {
    json!({
        "type": "array",
        "items": {"type": "string"},
        "description": "The session ids of one conversation",
    })
}

fn conversation_args() -> Value {
    object(
        json!({"participants": participants_prop()}),
        &["participants"],
    )
}

fn mark_seen_args() -> Value {
    object(
        json!({
            "thread_id": text("One thread to mark as seen"),
            "participants": participants_prop(),
        }),
        &[],
    )
}

fn crosssession_send_args() -> Value {
    object(
        json!({
            "to": text("The live session to message, from crosssession.live-sessions"),
            "text": {"type": "string", "maxLength": 16000, "description": "The message"},
            "thread_id": text("Reply inside an existing thread instead of opening one"),
        }),
        &["to", "text"],
    )
}

fn clear_args() -> Value {
    object(
        json!({"conversations": {
            "type": "array",
            "items": participants_prop(),
            "description": "The conversations to delete, each as the list of its session ids",
        }}),
        &["conversations"],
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
            when: "the shortcut belongs to a protected action: one that ui.action asks about (push, merge, clear tasks and the like), or the browser agent stop shortcut",
            predicate: keymap_set_is_destructive,
        },
        false,
    ),
    frontend_spec(
        "keymap.reset",
        "Restore the default binding of one shortcut; restoring a protected action asks",
        keymap_reset_args,
        DestructiveRule::Depends {
            when: "the shortcut belongs to a protected action: one that ui.action asks about, or the browser agent stop shortcut",
            predicate: keymap_set_is_destructive,
        },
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
    local_read(
        "scratchpad.path",
        "Read the folder the Scratchpad keeps its notes in and the default folder",
        no_args,
    ),
    local_read(
        "scratchpad.tabs",
        "List the Scratchpad notes, oldest first",
        no_args,
    ),
    local_read(
        "scratchpad.read",
        "Read a Scratchpad note and the hash to pass to scratchpad.write",
        tab_args,
    ),
    local_read(
        "scratchpad.geometry",
        "Read the saved window position, size and opacity of a panel",
        panel_args,
    ),
    local_effect(
        "scratchpad.create",
        "Create an empty Scratchpad note",
        no_args,
        NEVER,
    ),
    local_effect(
        "scratchpad.close",
        "Move a Scratchpad note to the trash, where scratchpad.restore brings it back",
        tab_args,
        NEVER,
    ),
    local_effect(
        "scratchpad.restore",
        "Bring a closed Scratchpad note back from the trash",
        tab_args,
        NEVER,
    ),
    local_effect(
        "scratchpad.set-geometry",
        "Save the window position, size and opacity of a panel",
        set_geometry_args,
        NEVER,
    ),
    checked(
        local_effect(
            "scratchpad.write",
            "Append to a Scratchpad note, or replace it (replace asks the user); refused while the note is open in the editor",
            scratchpad_write_args,
            DestructiveRule::Depends {
                when: "mode is replace",
                predicate: scratchpad_write_is_destructive,
            },
        ),
        "scratchpad.write",
    ),
    internal_spec(
        "scratchpad.editors",
        "Report which Scratchpad notes an editor is showing and which have unsaved edits",
        editors_args,
        true,
    ),
    local_read(
        "summary.get",
        "Read the AI summary settings; the API key is never returned, only whether one is stored",
        no_args,
    ),
    checked(
        local_effect(
            "summary.set",
            "Change the AI summary backend and its fields; turning summaries on or naming a command or URL asks the user",
            summary_set_args,
            DestructiveRule::Depends {
                when: "the call turns a backend on or sets a command or base URL",
                predicate: summary_set_is_destructive,
            },
        ),
        "summary.set",
    ),
    checked(
        local_effect(
            "summary.set-project-disabled",
            "Opt a project out of AI summaries, or back in (opting in asks the user)",
            project_disabled_args,
            DestructiveRule::Depends {
                when: "disabled is false",
                predicate: summary_enabling_is_destructive,
            },
        ),
        "summary.set-project-disabled",
    ),
    local_effect(
        "summary.set-api-key",
        "Store the AI summary API key in the system keyring",
        api_key_args,
        ALWAYS,
    ),
    local_effect(
        "summary.clear-api-key",
        "Remove the AI summary API key from the system keyring",
        no_args,
        NEVER,
    ),
    local_read(
        "obsidian.config-get",
        "Read the Obsidian settings of a workspace",
        workspace_only,
    ),
    local_read(
        "obsidian.uri",
        "Build the obsidian:// link of a note inside the vault",
        obsidian_uri_args,
    ),
    local_read(
        "obsidian.pre-bootstrap",
        "Say which vault a new project note would use and where it would go",
        workspace_only,
    ),
    local_read(
        "obsidian.templates",
        "List the note templates of the vault's templates folder",
        workspace_only,
    ),
    local_read(
        "obsidian.pins",
        "List the notes pinned to a session, or the default pins of a workspace",
        pins_args,
    ),
    local_read(
        "obsidian.read-note",
        "Read a Markdown note inside the vault",
        read_note_args,
    ),
    local_read(
        "obsidian.resolve-note",
        "Find the note a wikilink names inside the vault",
        resolve_note_args,
    ),
    local_read(
        "obsidian.injection-tier",
        "Say how a session's agent receives pinned notes",
        session_only,
    ),
    checked(
        local_effect(
            "obsidian.config-set",
            "Change Obsidian settings of a workspace; every folder and note path must stay inside the vault",
            config_set_args,
            ALWAYS,
        ),
        "obsidian.config-set",
    ),
    local_effect(
        "obsidian.create-project-note",
        "Create a project index note inside the vault; an existing note is never overwritten",
        project_note_args,
        NEVER,
    ),
    local_effect(
        "obsidian.quick-capture",
        "Append text to the workspace's quick capture note",
        quick_capture_args,
        NEVER,
    ),
    local_effect(
        "obsidian.pin",
        "Pin a vault note to a session",
        pin_args,
        NEVER,
    ),
    local_effect(
        "obsidian.unpin",
        "Remove a pinned vault note from a session",
        pin_args,
        NEVER,
    ),
    local_effect(
        "obsidian.reinject-note",
        "Paste a pinned note into the session's terminal without pressing Enter",
        pin_args,
        NEVER,
    ),
    local_read(
        "crosssession.threads",
        "List every cross-session thread",
        no_args,
    ),
    local_read(
        "crosssession.thread-messages",
        "Read the messages of a thread",
        thread_args,
    ),
    local_read(
        "crosssession.conversations",
        "List the conversations between sessions with unread and pending state",
        no_args,
    ),
    local_read(
        "crosssession.conversation-messages",
        "Read every thread and message of one conversation",
        conversation_args,
    ),
    local_read(
        "crosssession.unread-counts",
        "Count the unread cross-session messages per session",
        no_args,
    ),
    local_read(
        "crosssession.live-sessions",
        "List the sessions that can receive a cross-session message",
        no_args,
    ),
    local_effect(
        "crosssession.mark-seen",
        "Mark a thread or a conversation as seen by the user; agent delivery is untouched",
        mark_seen_args,
        NEVER,
    ),
    local_effect(
        "crosssession.send",
        "Send a message from the caller's session to another live session",
        crosssession_send_args,
        NEVER,
    ),
    checked(
        local_effect(
            "crosssession.clear",
            "Delete conversations and all their messages",
            clear_args,
            ALWAYS,
        ),
        "crosssession.clear",
    ),
];
