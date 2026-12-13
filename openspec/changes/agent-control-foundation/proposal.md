Linear: FRI-687 (parent FRI-679)

## Why

An agent cannot drive Nergal today. It can read the session directory and request a worktree session over MCP, but a human must approve each request, and settings, layout and sessions have no agent-facing command. The user wants an agent to control all of Nergal from the CLI, behind an explicit switch, with every action logged. This change builds the foundation that later sub-issues extend domain by domain.

Ceremony: **deep**. The change crosses the CLI, the MCP daemon, the config layer, the worktree approval gate, the frontend stores and the Settings UI.

## What Changes

- New CLI subcommand `nergal ctl <command> [--args <json>] [key=value ...] [--json]`. It talks to the running app over the existing MCP socket with a new JSON-RPC method `nergal/ctl`.
- One command registry in Rust: name, summary, JSON Schema of the arguments, a destructive rule, a read-only flag and an executor (backend or frontend). `nergal ctl help --json` prints it. Help works even when the app is not running.
- A request/response bridge from the backend to the frontend. Commands that change UI state (Jotai atoms) run in the frontend and answer the backend.
- Two switches in Settings → MCP, both off by default. **Agent control** lets agents run `ctl` commands. **Free mode** skips the confirmation dialog for destructive commands.
- An agent may turn agent control on only through `agent-control.set`. That call always raises a confirmation dialog, and it is always logged and toasted.
- A persisted activity log of every `ctl` call (allowed, refused or failed). A new right-panel view "Agent activity" lists it. Each mutating action raises a toast with a "View" button that opens the view.
- A `config:changed` event carries every backend config write to the UI. The frontend merges it without losing unsaved Settings edits. `save_config` callers send only the keys they changed, so a stale frontend copy can no longer overwrite a backend write.
- First commands: `help`, `agent-control.status`, `agent-control.set`, `settings.list`, `settings.get`, `settings.set`, `theme.list`, `theme.set`, `workspace.list`, `session.list`, `session.create-worktree`, `session.open`, `session.close`, `activity.list`.
- `session.create-worktree` creates a worktree session with its first prompt and returns the new session id. No human gate runs unless the request carries an escalation input and free mode is off.
- When agent control is on, the MCP tools `create_worktree_session` and `request_session_resume` are approved at once, unless the request carries an escalation input and free mode is off. The outcome still reaches the requester through the existing ledger.
- A coverage ledger test lists every Tauri command and every shortcut action as covered, pending (with the sub-issue that covers it), not agent-facing, or frozen. Later sub-issues empty the pending list.

## Capabilities

### New Capabilities

- `agent-control`: the `nergal ctl` CLI, the command registry and help, caller identity and authorization, the two switches, the confirmation dialog, the backend→frontend bridge, the activity log and its view, and the first command set.

### Modified Capabilities

- `agent-spawned-worktrees`: the human gate is mandatory only while agent control is off. With agent control on, requests without escalation inputs are approved at creation time.
- `config-persistence`: every backend config write emits `config:changed`. The frontend merges it and saves only changed keys.
- `nergal-mcp-server`: the daemon socket also serves `nergal/ctl` requests. They are gated by agent control, not by `mcp_server_enabled`.

## Impact

- Rust: new module `src-tauri/src/ctl/` (registry, executor, bridge, activity log, caller identity); `main.rs` (new `Ctl` subcommand); `mcp/mod.rs` (`nergal/ctl` method, `DaemonContext` host handle); `mcp/worktree_sessions.rs` (approval core extracted from the Tauri command, auto-approval); `config.rs` (`agent_control` section, change notifier); `commands/config_misc.rs` (backend-owned key, notifier on the raw notification-level write); `lib.rs` (state, new Tauri commands, wiring); `db/` + new migration `037_agent_activity.sql`.
- Frontend: new `src/lib/ctl/` (bridge, handlers, pure helpers); `stores/config.ts` (baseline + merge); `App.tsx` (listeners); `SettingsPanel.tsx` (changed-keys save); `McpSection.tsx` (Agent control section); `stores/rightPanel.ts` + `RightPanel.tsx` (new `agentactivity` view); `stores/worktreeGate.ts` (shared activation helper); `stores/shortcuts.ts` (key-less palette entry "Open Agent Activity"); `lib/confirm.ts` (cancel by signal).
- No new crate. No change to the hook socket. No new keybinding.
- Security posture: Nergal's uid wall stays the only hard boundary. The switches, the confirmation dialog and the log are consent and visibility controls for agents of the same user (see design.md, Security model).
