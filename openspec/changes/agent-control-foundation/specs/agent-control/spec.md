## ADDED Requirements

### Requirement: nergal ctl CLI

The binary SHALL accept `nergal ctl <command> [--args <json-object>] [key=value ...] [--json] [--timeout <secs>]`. `--args` SHALL take a JSON object. Each `key=value` pair SHALL set one top-level argument; the value SHALL be parsed as JSON when it parses, and SHALL be a string otherwise. `--args` and pairs SHALL merge, and a pair SHALL win on the same key. With `--json` the CLI SHALL print one JSON envelope on stdout: `{"ok":true,"command":<name>,"result":<value>}` or `{"ok":false,"command":<name>,"error":{"reason":<code>,"message":<text>,"hint":<text|null>}}`. Without `--json` it SHALL print a one-line human summary. The client timeout SHALL default to 180 seconds. The exit code SHALL be `0` for success, `1` for a command error, `2` for a usage error, `3` when the app is not running, and `4` for a refusal (`agent_control_disabled`, `confirmation_denied`, `confirmation_timeout`).

#### Scenario: Pairs merge over --args

- **GIVEN** the app runs with agent control on
- **WHEN** the user runs `nergal ctl settings.set --args '{"key":"panel_glow","value":false}' value=true --json`
- **THEN** the command SHALL receive `{"key":"panel_glow","value":true}`
- **AND** stdout SHALL be `{"ok":true,"command":"settings.set","result":{"key":"panel_glow","value":true}}` and the exit code SHALL be `0`

#### Scenario: Non-JSON pair value is a string

- **WHEN** the CLI parses the pair `prompt=fix the build`
- **THEN** the argument `prompt` SHALL be the string `"fix the build"`

#### Scenario: App not running

- **GIVEN** no process listens on the MCP socket
- **WHEN** the user runs `nergal ctl session.list --json`
- **THEN** stdout SHALL hold an envelope with `"ok":false` and `"reason":"app_not_running"`, and the exit code SHALL be `3`

#### Scenario: Invalid --args JSON

- **WHEN** the user runs `nergal ctl settings.get --args '{bad'`
- **THEN** the CLI SHALL send nothing to the app and SHALL exit with code `2`

### Requirement: Command registry and help

The system SHALL keep one command registry. Each entry SHALL have a unique name matching `^[a-z][a-z0-9-]*(\.[a-z][a-z0-9-]*)*$`, a summary, a JSON Schema for its arguments, a destructive rule (`always`, `never` or `depends` with a `destructive_when` text), a read-only flag and an executor (`backend` or `frontend`). `nergal ctl help --json` SHALL return `{"app_running":bool,"agent_control":{"enabled":bool,"free_mode":bool}|null,"commands":[...]}` with every public entry. `nergal ctl help <command> --json` SHALL return one entry. Help SHALL be answered from the registry built into the CLI binary, so it SHALL work when the app is not running; `agent_control` SHALL be `null` then. Help SHALL work while agent control is off. Before it runs a command, the system SHALL validate the arguments against the schema (required keys, types, enums, no extra keys). A failed validation SHALL return `invalid_args` and SHALL NOT run the command. An unknown name SHALL return `unknown_command`.

#### Scenario: Help lists the first command set

- **WHEN** the user runs `nergal ctl help --json`
- **THEN** `commands` SHALL contain exactly the names `help`, `agent-control.status`, `agent-control.set`, `settings.list`, `settings.get`, `settings.set`, `theme.list`, `theme.set`, `workspace.list`, `session.list`, `session.create-worktree`, `session.open`, `session.close`, `activity.list`

#### Scenario: Help without the app

- **GIVEN** the app is not running
- **WHEN** the user runs `nergal ctl help --json`
- **THEN** the exit code SHALL be `0`, `app_running` SHALL be `false` and `agent_control` SHALL be `null`

#### Scenario: Missing required argument

- **GIVEN** agent control is on
- **WHEN** an agent runs `nergal ctl session.open --json` without `session_id`
- **THEN** the result SHALL be an error with reason `invalid_args`, no session SHALL change, and the exit code SHALL be `1`

#### Scenario: Extra argument

- **GIVEN** agent control is on
- **WHEN** an agent runs `nergal ctl settings.get key=theme_mode color=red --json`
- **THEN** the result SHALL be an error with reason `invalid_args`

### Requirement: Caller identity

The system SHALL identify each `ctl` caller with the existing MCP caller identity. A caller that resolves to a live Nergal session SHALL be recorded as kind `session` with that session id and name. Any other caller of the same uid SHALL be recorded as kind `external` with its peer pid and executable name. Both kinds SHALL follow the same authorization rules. A peer of another uid SHALL be rejected at connect, as today.

#### Scenario: Agent inside a Nergal session

- **GIVEN** live session `S` named `api-fix` whose PTY shell is an ancestor of the `nergal ctl` process
- **WHEN** that process runs `nergal ctl session.list`
- **THEN** the activity entry SHALL have caller kind `session`, caller session id `S` and caller label `api-fix`

#### Scenario: External terminal of the same user

- **GIVEN** a `zsh` with pid `4242` outside every Nergal PTY runs `nergal ctl session.list`
- **WHEN** the call is logged
- **THEN** the activity entry SHALL have caller kind `external`, no caller session id, and the caller label `external: zsh (pid 4242)`

### Requirement: Agent control switch

The config SHALL hold `agent_control.enabled` (default `false`) and `agent_control.free_mode` (default `false`). Both fields SHALL be backend-owned: `save_config` SHALL drop them, and only the `agent_control_set` Tauri command and the `agent-control.set` ctl command SHALL write them. The daemon SHALL read them from disk on every `ctl` call. While `agent_control.enabled` is `false`, only `help`, `agent-control.status` and `agent-control.set` SHALL run. Every other command SHALL return `agent_control_disabled` with exit code `4` and SHALL be logged with outcome `refused`. `free_mode` SHALL have no effect while agent control is off.

#### Scenario: Default config refuses commands

- **GIVEN** a config without an `agent_control` section
- **WHEN** an agent runs `nergal ctl settings.get key=theme_mode --json`
- **THEN** the error reason SHALL be `agent_control_disabled`, the exit code SHALL be `4`, and one activity entry SHALL have outcome `refused`

#### Scenario: Status works while off

- **GIVEN** agent control is off
- **WHEN** an agent runs `nergal ctl agent-control.status --json`
- **THEN** the result SHALL be `{"enabled":false,"free_mode":false}`

#### Scenario: A stale frontend save keeps the switch

- **GIVEN** the disk holds `agent_control.enabled: true` and the frontend copy holds `false`
- **WHEN** the frontend calls `save_config` with `{"agent_control":{"enabled":false,"free_mode":false},"panel_glow":true}`
- **THEN** the disk SHALL hold `agent_control.enabled: true` and `panel_glow: true`

### Requirement: Agents enable switches only with a confirmation

`agent-control.set` SHALL take `{"enabled"?: bool, "free_mode"?: bool}` with at least one key. A call that turns `enabled` or `free_mode` from `false` to `true` SHALL always raise the confirmation dialog, also in free mode. A call that only turns switches off SHALL run without a dialog. `free_mode: true` SHALL fail with `invalid_state` when agent control stays off after the call. Every switch change made through `ctl` SHALL be logged and SHALL raise a toast that names the caller, whatever the toast rate limit.

#### Scenario: Agent turns agent control on

- **GIVEN** agent control is off and the user is at the app
- **WHEN** session `api-fix` runs `nergal ctl agent-control.set enabled=true` and the user clicks "Allow"
- **THEN** the disk SHALL hold `agent_control.enabled: true`
- **AND** a toast "Agent control enabled" with the description `by api-fix` SHALL show, and one activity entry SHALL have confirmation `confirmed` and outcome `ok`

#### Scenario: User denies

- **GIVEN** agent control is off
- **WHEN** an agent runs `nergal ctl agent-control.set enabled=true` and the user clicks "Deny"
- **THEN** the disk SHALL hold `agent_control.enabled: false`, the error reason SHALL be `confirmation_denied`, and the exit code SHALL be `4`

#### Scenario: Free mode does not skip the switch dialog

- **GIVEN** agent control and free mode are on, then the user turns agent control off in Settings (free mode stays stored as `true`)
- **WHEN** an agent runs `nergal ctl agent-control.set enabled=true`
- **THEN** the confirmation dialog SHALL show

#### Scenario: Turning off needs no dialog

- **GIVEN** agent control is on
- **WHEN** an agent runs `nergal ctl agent-control.set enabled=false`
- **THEN** no dialog SHALL show and the disk SHALL hold `agent_control.enabled: false`

#### Scenario: Free mode alone while off

- **GIVEN** agent control is off
- **WHEN** an agent runs `nergal ctl agent-control.set free_mode=true`
- **THEN** the error reason SHALL be `invalid_state` and no dialog SHALL show

### Requirement: Destructive commands ask the user unless free mode is on

A command is destructive for a call when its rule is `always`, or when its rule is `depends` and its predicate holds for the arguments. With agent control on and free mode off, a destructive call SHALL raise the confirmation dialog before it runs. The dialog SHALL show the caller label, the command name, the arguments as escaped text and the reason it is destructive, with the buttons "Allow" and "Deny". Enter SHALL NOT allow. "Allow" SHALL run the command; "Deny" SHALL return `confirmation_denied`. No answer within 120 seconds SHALL return `confirmation_timeout` and SHALL close the dialog. With free mode on, a destructive call SHALL run without a dialog, except the switch-enabling calls of "Agents enable switches only with a confirmation". The destructive rules of the first command set SHALL be: `agent-control.set` depends (turns a switch on); `settings.set` depends (the key is `claude_binary`, `default_shell`, `hook_socket_path`, `transcripts_directory`, `summary.agent_command` or `summary.api_base_url`, or the key is `mcp_server_enabled`, `cross_session.enabled` or `agent_spawned_worktrees.enabled` with value `true`); `session.create-worktree` depends (an escalation input is present: `launch_options.permission_preset` is `bypass`, `launch_options.startup_command` is non-blank, or `launch_options.allow_skip_in_cycle` is `true`); every other command never.

#### Scenario: Destructive setting asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl settings.set key=claude_binary value=/opt/claude/bin/claude`
- **THEN** the dialog SHALL show the command `settings.set` and the key `claude_binary`, and the config SHALL NOT change before the user clicks "Allow"

#### Scenario: Timeout refuses and closes the dialog

- **GIVEN** a destructive call waits on the dialog
- **WHEN** 120 seconds pass without an answer
- **THEN** the error reason SHALL be `confirmation_timeout`, the dialog SHALL close, and the activity entry SHALL have confirmation `timed_out`

#### Scenario: Free mode runs without a dialog

- **GIVEN** agent control and free mode are on
- **WHEN** an agent runs `nergal ctl settings.set key=claude_binary value=/opt/claude/bin/claude`
- **THEN** no dialog SHALL show, the config SHALL hold the new value, and the activity entry SHALL have confirmation `free_mode`

#### Scenario: Non-destructive setting runs at once

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl settings.set key=panel_glow value=true`
- **THEN** no dialog SHALL show and the activity entry SHALL have confirmation `not_needed`

### Requirement: Backend to frontend command bridge

A command with executor `frontend` SHALL run in the webview. The backend SHALL send the event `ctl:request` with `{id, command, args}` and SHALL wait for the Tauri command `ctl_respond` with the same `id`. The default wait SHALL be 10 seconds; a command MAY declare a longer wait in the registry. No answer in time SHALL return `frontend_timeout`. When the webview has not reported ready through `ctl_frontend_ready` since its last load, the call SHALL return `frontend_unavailable` at once. Every frontend-executor command in the registry SHALL have a frontend handler, and every frontend handler SHALL name a registry command.

#### Scenario: Frontend answers

- **GIVEN** the webview reported ready
- **WHEN** an agent runs `nergal ctl theme.list --json`
- **THEN** the backend SHALL emit one `ctl:request` with command `theme.list`, and the CLI SHALL print the result the webview returned through `ctl_respond`

#### Scenario: Webview not ready

- **GIVEN** the webview never called `ctl_frontend_ready`
- **WHEN** an agent runs `nergal ctl session.open session_id=S`
- **THEN** the error reason SHALL be `frontend_unavailable` and no `ctl:request` SHALL be emitted

#### Scenario: Frontend never answers

- **GIVEN** the webview reported ready but its handler hangs
- **WHEN** 10 seconds pass after `ctl:request` for `theme.set`
- **THEN** the error reason SHALL be `frontend_timeout`, and a later `ctl_respond` for that id SHALL be ignored

### Requirement: Activity log

The system SHALL record every `ctl` call in the SQLite table `agent_activity`, also refused, invalid and failed calls. Columns: `id INTEGER PRIMARY KEY AUTOINCREMENT`, `ts_ms INTEGER NOT NULL`, `transport TEXT NOT NULL` (`cli` or `mcp`), `caller_kind TEXT NOT NULL` (`session` or `external`), `caller_session_id TEXT NULL`, `caller_label TEXT NOT NULL`, `command TEXT NOT NULL`, `args_summary TEXT NOT NULL`, `destructive INTEGER NOT NULL`, `confirmation TEXT NOT NULL` (`not_needed`, `confirmed`, `denied`, `timed_out`, `free_mode`), `outcome TEXT NOT NULL` (`ok`, `error`, `refused`), `error_reason TEXT NULL`, `duration_ms INTEGER NOT NULL`, with an index on `ts_ms`. `args_summary` SHALL be compact JSON of the arguments. A string longer than 80 characters SHALL be cut to 80 characters plus `…`. The value of any key whose name contains `key`, `token`, `secret` or `password` (case-insensitive) SHALL be `"***"`; the setting name in `settings.set`'s `key` argument is not a secret and SHALL stay. The whole summary SHALL be at most 400 characters. The table SHALL keep the newest 5000 rows. `activity.list` SHALL take `{"limit"?: 1..200 (default 50), "before_id"?: int}` and SHALL return entries newest first. The log SHALL be on in every switch state.

#### Scenario: A refused call is logged

- **GIVEN** agent control is off
- **WHEN** an external caller runs `nergal ctl session.list`
- **THEN** `agent_activity` SHALL gain one row with command `session.list`, outcome `refused` and error_reason `agent_control_disabled`

#### Scenario: Secret-looking values are redacted

- **WHEN** a call carries the arguments `{"api_key":"sk-123","prompt":"hola"}`
- **THEN** its args_summary SHALL be `{"api_key":"***","prompt":"hola"}`

#### Scenario: Long strings are cut

- **WHEN** a call carries a `prompt` of 300 characters `a`
- **THEN** args_summary SHALL hold 80 `a` characters followed by `…` for `prompt`

#### Scenario: Retention

- **GIVEN** `agent_activity` holds 5000 rows
- **WHEN** a new call is logged
- **THEN** the table SHALL hold 5000 rows and the oldest row SHALL be gone

### Requirement: Activity toast and Agent activity view

The right panel SHALL offer a tool view "Agent activity" (tab type `agentactivity`, singleton) that lists the log newest first with time, caller label, command, args summary and result. It SHALL load through the Tauri command `agent_activity_list` and SHALL add each new entry from the event `ctl:activity` without a reload. Each executed call of a command that is not read-only SHALL raise a toast titled `Agent: <command>` with the caller label as description and a "View" button that opens the view. A read-only command SHALL raise no toast. A refused call SHALL raise at most one toast per caller label per 30 seconds. The command palette SHALL offer "Open Agent Activity" with no keybinding. The Settings Agent control section SHALL offer an "Open agent activity" button.

#### Scenario: Mutating call toasts

- **GIVEN** agent control is on
- **WHEN** session `api-fix` runs `nergal ctl theme.set id=v1-light`
- **THEN** a toast `Agent: theme.set` with the description `api-fix` and a "View" button SHALL show
- **AND** clicking "View" SHALL show the Agent activity view with that entry first

#### Scenario: Read-only call does not toast

- **GIVEN** agent control is on
- **WHEN** an agent runs `nergal ctl session.list`
- **THEN** no toast SHALL show and the view SHALL gain one entry

#### Scenario: Refused calls are rate limited

- **GIVEN** agent control is off
- **WHEN** the same external caller runs three refused commands within 10 seconds
- **THEN** exactly one toast SHALL show and three entries SHALL be logged

### Requirement: Settings commands

`settings.list` SHALL return every settable key as `{key, type, value, destructive}` with dot paths for nested fields (for example `cross_session.enabled`). `settings.get` SHALL take `{"key"?: string}` and SHALL return the whole config, or the value at the dot path. `settings.set` SHALL take `{"key": string, "value": any}`. An unknown key SHALL return `unknown_setting`. A value that does not deserialize into the config SHALL return `invalid_args` and SHALL NOT write. The keys `agent_control.enabled` and `agent_control.free_mode` SHALL return `not_settable` with the hint `use agent-control.set`. The keys `theme_mode` and `custom_themes` SHALL return `not_settable` with the hint `use theme.set`. The key `keymap_overrides` SHALL return `not_settable` until a later change adds collision checks. A key whose dedicated Tauri command has side effects SHALL run that command's logic: `mcp_server_enabled` (agent MCP registration), `cross_session.enabled`, `agent_spawned_worktrees.enabled`, `notification_level` and `scratchpad_path`. Every successful write SHALL emit `config:changed`.

#### Scenario: Set a plain key

- **GIVEN** agent control is on
- **WHEN** an agent runs `nergal ctl settings.set key=panel_glow value=true --json`
- **THEN** the disk SHALL hold `panel_glow: true`, `config:changed` SHALL be emitted once, and the result SHALL be `{"key":"panel_glow","value":true}`

#### Scenario: Wrong type

- **WHEN** an agent runs `nergal ctl settings.set key=panel_glow value='"yes"'`
- **THEN** the error reason SHALL be `invalid_args` and the disk SHALL keep the old `panel_glow`

#### Scenario: Side-effect key uses the dedicated logic

- **GIVEN** agent control and free mode are on and `mcp_server_enabled` is `false`
- **WHEN** an agent runs `nergal ctl settings.set key=mcp_server_enabled value=true`
- **THEN** the disk SHALL hold `mcp_server_enabled: true` and the `nergal mcp` entry SHALL be registered in the agent MCP configs, as `mcp_set_enabled(true)` does

#### Scenario: Redirected key

- **WHEN** an agent runs `nergal ctl settings.set key=theme_mode value='"v1-light"'`
- **THEN** the error reason SHALL be `not_settable` and the hint SHALL be `use theme.set`

### Requirement: Theme commands

`theme.list` SHALL return `{"current": <id>, "themes": [{"id","label","custom":bool}]}` with every visible built-in theme and every custom theme. `theme.set` SHALL take `{"id": string}`. An id that is not a built-in or custom theme SHALL return `unknown_theme` and SHALL NOT write. A known id SHALL be applied to the UI and to the agents' palette as the Appearance picker does, and SHALL be saved as `theme_mode`.

#### Scenario: Set a theme

- **GIVEN** agent control is on and the theme is `v1-dark`
- **WHEN** an agent runs `nergal ctl theme.set id=v1-light`
- **THEN** the disk SHALL hold `theme_mode: "v1-light"` and the document theme SHALL be `v1-light`

#### Scenario: Unknown theme

- **WHEN** an agent runs `nergal ctl theme.set id=neon-pink`
- **THEN** the error reason SHALL be `unknown_theme` and `theme_mode` SHALL NOT change

### Requirement: Workspace and session read commands

`workspace.list` SHALL return every workspace as `{id, name, repo_path, is_git}`. `session.list` SHALL take `{"workspace_id"?: string}` and SHALL return each session as `{id, name, workspace_id, agent, worktree_path, is_live, is_open}`; `is_open` SHALL be true when the session has a tab.

#### Scenario: Filter by workspace

- **GIVEN** workspace `W1` with sessions `a` and `b`, and workspace `W2` with session `c`
- **WHEN** an agent runs `nergal ctl session.list workspace_id=W1 --json`
- **THEN** the result SHALL hold exactly the sessions `a` and `b`

### Requirement: Create a worktree session with its first prompt

`session.create-worktree` SHALL take `{"prompt": string, "workspace_id"?: string, "session_id"?: string, "branch_name"?: string, "agent"?: string, "launch_options"?: {"permission_preset"?, "startup_command"?, "allow_skip_in_cycle"?}, "placement"?: "focused"|"side"}`. `session_id` SHALL select that session's workspace. With neither, an identified caller SHALL use its own session's workspace; an external caller SHALL get `invalid_args`. The command SHALL create the worktree and the session with the same machinery as the worktree gate approval, SHALL deliver `prompt` as the session's first turn, SHALL open the session with `placement` (default `focused`), and SHALL return `{session_id, name, workspace_id, worktree_path}` after the session is open. It SHALL NOT require `agent_spawned_worktrees.enabled`. It SHALL NOT show the worktree gate. A blank prompt SHALL return `invalid_args`. An unknown or non-git workspace SHALL return `invalid_workspace`. An unknown agent SHALL return `invalid_args`. A slug collision, a create failure and a spawn failure SHALL behave as in the worktree gate approval and SHALL return `failed` with the reason.

#### Scenario: Create and tell it what to do

- **GIVEN** agent control is on, and live session `api-fix` belongs to git workspace `W1`
- **WHEN** session `api-fix` runs `nergal ctl session.create-worktree prompt="add tests for parser" branch_name=parser-tests --json`
- **THEN** a new session SHALL exist in `W1` with a worktree under `.worktrees/nergal/parser-tests`, it SHALL be the active session, its first turn SHALL be `add tests for parser`, and the result SHALL carry its `session_id`

#### Scenario: Escalation input asks first

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl session.create-worktree workspace_id=W1 prompt=go launch_options='{"permission_preset":"bypass"}'`
- **THEN** the confirmation dialog SHALL show the preset `bypass`, and no worktree SHALL exist before the user clicks "Allow"

#### Scenario: External caller must name a workspace

- **GIVEN** agent control is on
- **WHEN** an external caller runs `nergal ctl session.create-worktree prompt=go`
- **THEN** the error reason SHALL be `invalid_args`

#### Scenario: Works with agent-spawned worktrees off

- **GIVEN** agent control is on and `agent_spawned_worktrees.enabled` is `false`
- **WHEN** an agent runs `nergal ctl session.create-worktree workspace_id=W1 prompt=go`
- **THEN** the session SHALL be created

### Requirement: Open and close sessions

`session.open` SHALL take `{"session_id": string, "placement"?: "focused"|"side"}` and SHALL activate the session as a sidebar click does: a session without a live agent SHALL resume in continue mode. `session.close` SHALL take `{"session_id": string}` and SHALL soft-close the session as the close-session action does, with its undo toast. An unknown id SHALL return `unknown_session`. `session.close` on a session without a tab SHALL return `not_open`.

#### Scenario: Open an inactive session

- **GIVEN** agent control is on and session `S` exists without a live agent and without a tab
- **WHEN** an agent runs `nergal ctl session.open session_id=S`
- **THEN** `S` SHALL be the active session and its agent SHALL start in continue mode

#### Scenario: Close a session

- **GIVEN** agent control is on and session `S` has a tab
- **WHEN** an agent runs `nergal ctl session.close session_id=S`
- **THEN** the tab of `S` SHALL close and the "Session closed" toast with Undo SHALL show

#### Scenario: Unknown session

- **WHEN** an agent runs `nergal ctl session.open session_id=nope`
- **THEN** the error reason SHALL be `unknown_session`

### Requirement: Agent control settings section

Settings → MCP SHALL show an "Agent control" group with two switches: "Agent control" and "Free mode". "Free mode" SHALL be disabled while "Agent control" is off. Each switch SHALL save at once through `agent_control_set`, without the Settings Save button. Turning "Free mode" on from the UI SHALL first ask the user to confirm. The group SHALL show an "Open agent activity" button. The switches SHALL follow `config:changed`, so a change made through `ctl` shows without reopening Settings.

#### Scenario: Free mode is locked while agent control is off

- **GIVEN** agent control is off
- **WHEN** the user opens Settings → MCP
- **THEN** the "Free mode" switch SHALL be disabled

#### Scenario: Switch follows a ctl change

- **GIVEN** Settings → MCP is open with "Agent control" off
- **WHEN** an agent turns agent control on through `ctl` and the user allows it
- **THEN** the "Agent control" switch SHALL show on without reopening Settings

### Requirement: Coverage ledger

The repository SHALL hold a coverage ledger that puts every Tauri command in the app's invoke handler list and every shortcut action id in exactly one category: `covered` (with the ctl command name), `pending` (with the Linear id of the sub-issue that covers it), `not_agent_facing` (with a reason) or `frozen` (ClickUp). A test SHALL fail when a command or action is missing from the ledger, appears twice, or names a ctl command that is not in the registry.

#### Scenario: New Tauri command without a ledger entry

- **GIVEN** a developer adds the Tauri command `foo_bar` to the invoke handler list
- **WHEN** the test suite runs
- **THEN** the coverage ledger test SHALL fail and name `foo_bar`

#### Scenario: Covered entry points to a real command

- **GIVEN** the ledger maps `get_config` to the ctl command `settings.get`
- **WHEN** the test suite runs
- **THEN** the test SHALL pass only while `settings.get` is in the registry
