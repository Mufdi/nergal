## ADDED Requirements

### Requirement: nergal ctl CLI

The binary SHALL accept `nergal ctl [--json] [--timeout <secs>] <command> [--args <json-object>] [key=value ...]`. The flags `--json`, `--timeout` and `--args` SHALL work at any position after `ctl`, before or after the command name and the pairs. An argument SHALL be a pair when it contains `=` and does not start with `-`. Each pair SHALL set one top-level argument; the value SHALL be parsed as JSON when it parses, and SHALL be a string otherwise. `--args` SHALL take a JSON object. `--args` and pairs SHALL merge, and a pair SHALL win on the same key. An unknown `--flag`, a second command name, or a missing flag value SHALL be a usage error. With `--json` the CLI SHALL print one JSON envelope on stdout: `{"ok":true,"command":<name>,"result":<value>}` or `{"ok":false,"command":<name>,"error":{"reason":<code>,"message":<text>,"hint":<text|null>}}`. Without `--json` it SHALL print a one-line human summary. The client timeout SHALL default to 100 seconds. When it expires, the CLI SHALL close its connection and exit with reason `client_timeout`. The exit code SHALL be `0` for success, `1` for a command error, `2` for a usage error, `3` when the app is not running or is too old to know `nergal/ctl` (`app_outdated`), and `4` for a refusal (`agent_control_disabled`, `confirmation_denied`, `confirmation_timeout`, `confirmation_pending`, `confirmation_cooldown`, `rate_limited`, `worktree_limit`).

#### Scenario: Pairs merge over --args

- **GIVEN** the app runs with agent control on
- **WHEN** the user runs `nergal ctl settings.set --args '{"key":"panel_glow","value":false}' value=true --json`
- **THEN** the command SHALL receive `{"key":"panel_glow","value":true}`
- **AND** stdout SHALL be `{"ok":true,"command":"settings.set","result":{"key":"panel_glow","value":true}}` and the exit code SHALL be `0`

#### Scenario: Flags work before the command

- **WHEN** the CLI parses `nergal ctl --json --timeout 5 settings.get key=panel_glow`
- **THEN** the invocation SHALL be command `settings.get`, arguments `{"key":"panel_glow"}`, json on, timeout 5

#### Scenario: Non-JSON pair value is a string

- **WHEN** the CLI parses the pair `prompt=fix the build`
- **THEN** the argument `prompt` SHALL be the string `"fix the build"`

#### Scenario: Help for one command with --json

- **WHEN** the CLI parses `nergal ctl help settings.get --json`
- **THEN** the invocation SHALL be the local help for the entry `settings.get` with json on, and no pair SHALL be built from `settings.get`

#### Scenario: Unknown flag is a usage error

- **WHEN** the user runs `nergal ctl settings.get --jsno`
- **THEN** the CLI SHALL send nothing to the app and SHALL exit with code `2`

#### Scenario: Running app without the ctl method

- **GIVEN** the running app answers `nergal/ctl` with the JSON-RPC error `METHOD_NOT_FOUND` (an app older than this change)
- **WHEN** the user runs `nergal ctl help --json`, and then `nergal ctl session.list --json`
- **THEN** `help` SHALL print the local registry with `app_running: true`, and `session.list` SHALL return `"ok":false` with reason `app_outdated` and exit code `3`

#### Scenario: App not running

- **GIVEN** no process listens on the MCP socket
- **WHEN** the user runs `nergal ctl session.list --json`
- **THEN** stdout SHALL hold an envelope with `"ok":false` and `"reason":"app_not_running"`, and the exit code SHALL be `3`

#### Scenario: Invalid --args JSON

- **WHEN** the user runs `nergal ctl settings.get --args '{bad'`
- **THEN** the CLI SHALL send nothing to the app and SHALL exit with code `2`

#### Scenario: Client timeout closes the connection

- **GIVEN** a destructive call waits on the dialog
- **WHEN** the user runs the call with `--timeout 1` and one second passes
- **THEN** the CLI SHALL exit with code `1` and reason `client_timeout`, and SHALL close its connection

### Requirement: Command registry and help

The system SHALL keep one command registry. Each entry SHALL have a unique name matching `^[a-z][a-z0-9-]*(\.[a-z][a-z0-9-]*)*$`, a summary, a JSON Schema for its arguments, a destructive rule (`always`, `never` or `depends` with a `destructive_when` text), a read-only flag and an executor (`backend` or `frontend`). `nergal ctl help --json` SHALL return `{"app_running":bool,"agent_control":{"enabled":bool,"free_mode":bool}|null,"commands":[...]}` with every public entry. `nergal ctl help <command> --json` SHALL return one entry, and an unknown `<command>` SHALL return `unknown_command`. Help SHALL be answered from the registry built into the CLI binary, so it SHALL work when the app is not running; `agent_control` SHALL be `null` then. Help SHALL work while agent control is off. With the app running, the CLI SHALL send one `nergal/ctl` call with the command `help` (an app that does not know the method makes `help` fall back to the local registry and every other command return `app_outdated`, exit code `3`); the daemon SHALL answer it from the registry plus the stored switches, and SHALL log it as one read-only call (no separate `agent-control.status` call); without `--json` the CLI SHALL print `app_running` and then one command per line (name and summary); the CLI SHALL print the command list the daemon returns, so a still-running older app never has `help` announce a command it would answer with `unknown_command`. An entry marked internal (the webview-only commands `session.activate-new` and `session.tabs`) SHALL be omitted from help and SHALL return `unknown_command` when sent as a command. Before it runs a command, the system SHALL validate the arguments against the schema (required keys, types, enums, no extra keys). A failed validation SHALL return `invalid_args` and SHALL NOT run the command. An unknown name SHALL return `unknown_command`.

#### Scenario: Help lists the first command set

- **WHEN** the user runs `nergal ctl help --json`
- **THEN** `commands` SHALL contain exactly the names `help`, `agent-control.status`, `agent-control.set`, `settings.list`, `settings.get`, `settings.set`, `theme.list`, `theme.set`, `workspace.list`, `session.list`, `session.create-worktree`, `session.open`, `session.close`, `activity.list`

#### Scenario: Help prints the daemon registry

- **GIVEN** the app is running and its daemon registry lacks a command that the CLI binary knows
- **WHEN** the user runs `nergal ctl help --json`
- **THEN** `commands` SHALL hold only the daemon's entries

#### Scenario: Internal command is not callable

- **GIVEN** agent control is on
- **WHEN** an agent runs `nergal ctl session.activate-new --args '{"kind":"create"}'`
- **THEN** the result SHALL be an error with reason `unknown_command`, no frontend call SHALL be made and no session SHALL change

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

The system SHALL identify each `ctl` caller with the existing MCP caller identity. A caller that resolves to a live Nergal session SHALL be recorded as kind `session` with that session id and name. Any other caller of the same uid SHALL be recorded as kind `external`. The peer of the socket is the `nergal ctl` process itself, so the external label SHALL name the first process in the chain peer, parent, grandparent, and so on (at most 16 ancestors) whose executable name is not `nergal`, formatted `external: <exe> (pid <pid>)`. The peer's start time SHALL be revalidated against the one recorded at connect before the chain is read; a mismatch, or a chain made only of `nergal` processes, SHALL give the label `external (pid <peer pid>)`. On targets without `/proc` the label SHALL be `external (pid <peer pid>)`. When the session hint does not match but an ancestor of the peer is the shell of a live Nergal session, the caller SHALL NOT be recorded as `external`: it SHALL be recorded as kind `session` with that session id and the label `unverified: <session name>`, and its caller key for limits SHALL be that session id. When neither of those holds but the peer lives in Nergal's own cgroup (`/proc/<pid>/cgroup` equals Nergal's) or its controlling terminal is the PTY of a live session shell, the caller SHALL NOT be recorded as `external` either: it SHALL be recorded as kind `external` with the label `unattributed (inside Nergal): <full exe path> (pid <pid>)` and its caller key for limits and cooldowns SHALL be `unattributed`, apart from the key `external` of terminals outside Nergal. Both kinds SHALL follow the same authorization rules. A peer of another uid SHALL be rejected at connect, as today.

#### Scenario: Mismatching hint is not an external terminal

- **GIVEN** live session `S` named `api-fix` whose PTY shell is an ancestor of the `nergal ctl` process, and the process exports `NERGAL_SESSION_ID=other`
- **WHEN** it runs `nergal ctl session.list`
- **THEN** the activity entry SHALL have caller kind `session`, caller session id `S` and caller label `unverified: api-fix`, never `external`

#### Scenario: Agent inside a Nergal session

- **GIVEN** live session `S` named `api-fix` whose PTY shell is an ancestor of the `nergal ctl` process
- **WHEN** that process runs `nergal ctl session.list`
- **THEN** the activity entry SHALL have caller kind `session`, caller session id `S` and caller label `api-fix`

#### Scenario: External terminal of the same user

- **GIVEN** a `zsh` with pid `4242` outside every Nergal PTY runs `nergal ctl session.list`, so the socket peer is the `nergal` process with pid `5000` whose parent is `4242`
- **WHEN** the call is logged
- **THEN** the activity entry SHALL have caller kind `external`, no caller session id, and the caller label `external: zsh (pid 4242)`

#### Scenario: Chain without a foreign process

- **GIVEN** the peer `nergal` process with pid `5000` has only `nergal` ancestors
- **WHEN** the call is logged
- **THEN** the caller label SHALL be `external (pid 5000)`

#### Scenario: Reused peer pid is not labeled

- **GIVEN** the start time read for pid `5000` differs from the one recorded at connect
- **WHEN** the call is logged
- **THEN** the caller label SHALL be `external (pid 5000)`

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

`agent-control.set` SHALL take `{"enabled"?: bool, "free_mode"?: bool}` with at least one key. A call is switch-enabling when, against the stored state at call time, it turns `enabled` or `free_mode` from `false` to `true`. A switch-enabling call SHALL always raise the confirmation dialog, also in free mode. A call that sets a switch to the value it already has, or only turns switches off, SHALL run without a dialog. The write SHALL recompute, inside the config update that performs it, which switches go from `false` to `true` against the freshly loaded state; when that set is not contained in the set the call was authorized for (none when no dialog was needed, the confirmed ones after "Allow"), the call SHALL return `invalid_state` and write nothing. `free_mode: true` SHALL fail with `invalid_state` when agent control stays off after the call. At most one switch-enabling confirmation SHALL be pending at a time; another switch-enabling call SHALL return `confirmation_pending` without raising a dialog. After a switch-enabling dialog that was shown ends in anything but Allow (the user denies it, it times out, or the caller goes away and the dialog is cancelled), further switch-enabling calls SHALL return `confirmation_cooldown` for 60 seconds. Turning `enabled` off, from the UI or through `ctl`, SHALL also store `free_mode: false`, and turning `enabled` on SHALL NOT restore a stored `free_mode` (a call that also sets `free_mode: true` and was confirmed keeps it); the UI SHALL always be able to turn agent control off. Every switch change made through `ctl` SHALL be logged and SHALL raise a toast that names the caller, whatever the toast rate limit. The toast SHALL name the switch that changed ("Agent control enabled", "Agent control disabled", "Free mode enabled", "Free mode disabled", or both when one call turned both on), taken from the before and after states carried by the `ctl:switch-changed` event.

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

- **GIVEN** agent control and free mode are on, then the user turns agent control off in Settings (turning agent control off also stores free mode as `false`; this scenario also holds for an older config that kept `free_mode: true` with agent control off)
- **WHEN** an agent runs `nergal ctl agent-control.set enabled=true`
- **THEN** the confirmation dialog SHALL show

#### Scenario: Turning off needs no dialog

- **GIVEN** agent control is on
- **WHEN** an agent runs `nergal ctl agent-control.set enabled=false`
- **THEN** no dialog SHALL show and the disk SHALL hold `agent_control.enabled: false` and `agent_control.free_mode: false`

#### Scenario: Setting a switch to its current value needs no dialog

- **GIVEN** agent control is on
- **WHEN** an agent runs `nergal ctl agent-control.set enabled=true`
- **THEN** no dialog SHALL show, the result SHALL be `{"enabled":true,"free_mode":false}`, and no `ctl:switch-changed` event SHALL be emitted

#### Scenario: Free mode alone while off

- **GIVEN** agent control is off
- **WHEN** an agent runs `nergal ctl agent-control.set free_mode=true`
- **THEN** the error reason SHALL be `invalid_state` and no dialog SHALL show

#### Scenario: Switch turned off between decision and write

- **GIVEN** agent control is on and `agent-control.set enabled=true` was decided as a no-op (no dialog)
- **WHEN** the user turns agent control off before the write
- **THEN** the call SHALL return `invalid_state` and the disk SHALL hold `agent_control.enabled: false`

#### Scenario: Dialog confirmed free mode only

- **GIVEN** agent control is on, free mode is off, and the dialog for `agent-control.set enabled=true free_mode=true` shows free mode as the only switch turned on
- **WHEN** the user turns agent control off in Settings and then clicks "Allow"
- **THEN** the call SHALL return `invalid_state` and the disk SHALL hold `agent_control.enabled: false` and `free_mode: false`

#### Scenario: Second switch dialog is refused while one is pending

- **GIVEN** agent control is off and a switch-enabling dialog from session `api-fix` waits for an answer
- **WHEN** an external caller runs `nergal ctl agent-control.set enabled=true`
- **THEN** the error reason SHALL be `confirmation_pending`, no second dialog SHALL show, and the exit code SHALL be `4`

#### Scenario: Cooldown after a denied switch dialog

- **GIVEN** the user clicked "Deny" on a switch-enabling dialog 10 seconds ago
- **WHEN** an agent runs `nergal ctl agent-control.set enabled=true`
- **THEN** the error reason SHALL be `confirmation_cooldown`, no dialog SHALL show, and after 60 seconds the same call SHALL raise the dialog again

#### Scenario: Cooldown after the caller gives up

- **GIVEN** agent control is off and `nergal ctl --timeout 1 agent-control.set enabled=true` shows the dialog and exits with `client_timeout`, so the dialog is cancelled
- **WHEN** the same call runs again 2 seconds later
- **THEN** the error reason SHALL be `confirmation_cooldown` and no dialog SHALL show

### Requirement: Destructive commands ask the user unless free mode is on

A command is destructive for a call when its rule is `always`, or when its rule is `depends` and its predicate holds for the arguments and the stored switch state. With agent control on and free mode off, a destructive call SHALL raise the confirmation dialog before it runs. The dialog SHALL show the caller label, the command name, the arguments as escaped text and the reason it is destructive, the full executable path and pid of the caller process (`Process: <path> (pid <pid>)`), a line `Orphan chain: yes` when the process that started the caller is gone (its parent's parent is pid 1 or a systemd manager), and for an unattributed caller the kind `unattributed (inside Nergal, no session accounts for it)`, with the buttons "Allow" and "Deny". The dialog SHALL open with keyboard focus on the dialog itself, not on its body; the body SHALL take focus only by Tab, and its focus ring SHALL use the theme ring color. The dialog SHALL take keyboard focus also when a browser page in the panel held it; when the last queued dialog closes, that page SHALL get keyboard focus back. The dialog SHALL show above the terminal also while the terminal fills the window. Enter alone SHALL do nothing: it neither allows nor denies. Escape SHALL deny, as a click on "Deny" does. Ctrl+Enter SHALL allow, as a click on "Allow" does, and only while "Allow" is enabled. "Allow" SHALL run the command, after the system reads `agent_control.enabled` again and returns `agent_control_disabled` without running when it is now off (every command except `agent-control.set`, which re-checks inside its own write, and `help` and `agent-control.status`, which run while off); the same re-read SHALL happen right before every command runs, also when no dialog was shown (free mode, or a command that waited on a limit check); "Deny" SHALL return `confirmation_denied`. No answer within 90 seconds SHALL return `confirmation_timeout` and SHALL close the dialog. When the caller's connection closes while the dialog is open, the system SHALL close the dialog, SHALL NOT run the command, and SHALL log the call with outcome `cancelled`. When the webview is not ready or reloads while a confirmation waits, the call SHALL return `frontend_unavailable` and SHALL NOT run. After a destructive dialog that was shown ends in anything but Allow, further destructive calls of the same caller key SHALL return `confirmation_cooldown` for 30 seconds. The dialog SHALL show first the fields that make the call dangerous (the `enabled`, `free_mode`, `key`, `value` and `launch_options` arguments, with `permission_preset`, `allow_skip_in_cycle` and `startup_command` first inside it) and then the rest, free text cut to 200 characters (escalation text to 500, the whole body to 1500), control and bidi characters escaped; the fields that run as code (`startup_command`, and the `value` of `settings.set` for `claude_binary`, `default_shell` or `summary.agent_command`) SHALL never be cut: they SHALL be shown with every character outside printable ASCII as `\u{hex}`, tabs and newlines as `\t` and `\n`, runs of two or more spaces (and a leading or trailing space) as `\x20`, and a backslash as `\\`, in a block that wraps (`whitespace-pre-wrap break-all`); such a value longer than 300 characters SHALL be refused with `invalid_args` before any dialog; it SHALL state the caller kind and the session id on lines of their own apart from the label, and the caller label SHALL have control and bidi characters removed. The "Allow" button SHALL stay disabled for 700 ms after the dialog appears. At most 4 confirmations SHALL be pending at once, and at most 1 destructive confirmation per caller (all external callers share one caller key); a call over a limit SHALL return `confirmation_pending` without a dialog. With free mode on, a destructive call SHALL run without a dialog, except the switch-enabling calls of "Agents enable switches only with a confirmation". The destructive rules of the first command set SHALL be: `agent-control.set` depends (a switch-enabling call); `settings.set` depends (the key is `claude_binary`, `default_shell`, `hook_socket_path`, `transcripts_directory`, `summary.agent_command`, `summary.api_base_url` or `agent_spawned_worktrees.soft_worktree_cap`, or the key is `mcp_server_enabled`, `cross_session.enabled` or `agent_spawned_worktrees.enabled` with value `true`); `session.create-worktree` depends (an escalation input is present: `launch_options.permission_preset` is `bypass`, `launch_options.startup_command` is non-blank, or `launch_options.allow_skip_in_cycle` is `true`); `session.open` depends (the session is not live and its stored launch options use the bypass preset, a startup command or skip-in-cycle; an unreadable session row counts as escalating); every other command never.

#### Scenario: Destructive setting asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl settings.set key=claude_binary value=/opt/claude/bin/claude`
- **THEN** the dialog SHALL show the command `settings.set` and the key `claude_binary`, and the config SHALL NOT change before the user clicks "Allow"

#### Scenario: User allows

- **GIVEN** agent control is on, free mode is off, and a dialog for `settings.set key=claude_binary` is open
- **WHEN** the user clicks "Allow"
- **THEN** the config SHALL hold the new value, the exit code SHALL be `0`, and the activity entry SHALL have confirmation `confirmed` and outcome `ok`

#### Scenario: Ctrl+Enter allows and Enter alone does not

- **GIVEN** a dialog for `settings.set key=claude_binary` has been open for 1 second
- **WHEN** the user presses Enter, and then presses Ctrl+Enter
- **THEN** after Enter the dialog SHALL still be open, the call SHALL still wait and the config SHALL NOT change; after Ctrl+Enter the config SHALL hold the new value and the activity entry SHALL have confirmation `confirmed`

#### Scenario: Ctrl+Enter does nothing while Allow is locked

- **GIVEN** a dialog for `settings.set key=claude_binary` appeared 300 ms ago
- **WHEN** the user presses Ctrl+Enter
- **THEN** the dialog SHALL still be open and the config SHALL NOT change

#### Scenario: User denies a destructive call

- **GIVEN** a dialog for `settings.set key=claude_binary` is open
- **WHEN** the user clicks "Deny"
- **THEN** the error reason SHALL be `confirmation_denied`, the config SHALL NOT change, and the activity entry SHALL have confirmation `denied` and outcome `refused`

#### Scenario: The dialog opens with no ring on its body

- **GIVEN** a destructive call whose dialog body is 20 lines long, under a theme whose ring color is `#39ff14`
- **WHEN** the dialog opens
- **THEN** keyboard focus SHALL be on the dialog and the body SHALL show no focus ring
- **AND** after one Tab the body SHALL show a ring in `#39ff14`, never white

#### Scenario: The dialog takes the keyboard from a focused browser page

- **GIVEN** a page in the browser panel has keyboard focus and the user pressed no key
- **WHEN** a destructive call raises the dialog and the user presses Tab, then Escape
- **THEN** after Tab the dialog body SHALL show its ring and the page SHALL NOT receive the Tab; Escape SHALL deny the call
- **AND** after the dialog closes, keys typed SHALL reach the page

#### Scenario: The dialog shows over the fullscreen terminal

- **GIVEN** the terminal fills the window (fullscreen on)
- **WHEN** a destructive call raises the dialog
- **THEN** the dialog SHALL be visible above the terminal and Escape SHALL deny the call
- **AND** the terminal SHALL stay fullscreen after the dialog closes

#### Scenario: Timeout refuses and closes the dialog

- **GIVEN** a destructive call waits on the dialog
- **WHEN** 90 seconds pass without an answer
- **THEN** the error reason SHALL be `confirmation_timeout`, a `ctl:confirm-cancel` event SHALL close the dialog, and the activity entry SHALL have confirmation `timed_out`

#### Scenario: Caller gives up while the dialog is open

- **GIVEN** a destructive call waits on the dialog
- **WHEN** the `nergal ctl` process is killed and its connection closes
- **THEN** a `ctl:confirm-cancel` event SHALL close the dialog, the command SHALL NOT run even if the user had clicked "Allow" a moment later, and the activity entry SHALL have outcome `cancelled`

#### Scenario: Switch turned off while a destructive dialog is open

- **GIVEN** a dialog for `settings.set key=claude_binary` is open
- **WHEN** the user turns agent control off in Settings and then clicks "Allow"
- **THEN** the error reason SHALL be `agent_control_disabled` and the config SHALL NOT change

#### Scenario: Webview unavailable fails closed

- **GIVEN** agent control is on, free mode is off, and the webview never reported ready
- **WHEN** an agent runs `nergal ctl settings.set key=claude_binary value=/opt/claude/bin/claude`
- **THEN** the error reason SHALL be `frontend_unavailable`, the config SHALL NOT change, and the activity entry SHALL have confirmation `unavailable`

#### Scenario: Reload drops pending confirmations

- **GIVEN** a destructive call waits on the dialog
- **WHEN** the webview reloads
- **THEN** the call SHALL return `frontend_unavailable` at once, the command SHALL NOT run, and the activity entry SHALL have confirmation `unavailable`

#### Scenario: One destructive dialog per caller

- **GIVEN** session `api-fix` has a destructive dialog open
- **WHEN** `api-fix` runs another destructive command
- **THEN** the error reason SHALL be `confirmation_pending` and no second dialog SHALL show

#### Scenario: Free mode runs without a dialog

- **GIVEN** agent control and free mode are on
- **WHEN** an agent runs `nergal ctl settings.set key=claude_binary value=/opt/claude/bin/claude`
- **THEN** no dialog SHALL show, the config SHALL hold the new value, and the activity entry SHALL have confirmation `free_mode`

#### Scenario: Non-destructive setting runs at once

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl settings.set key=panel_glow value=true`
- **THEN** no dialog SHALL show and the activity entry SHALL have confirmation `not_needed`

#### Scenario: Opening a stored bypass session asks the user

- **GIVEN** agent control is on, free mode is off, and the inactive session `T` was stored with `permission_preset: bypass`
- **WHEN** an agent runs `nergal ctl session.open session_id=T`
- **THEN** the confirmation dialog SHALL show, and the session SHALL NOT open until the user allows it

### Requirement: Backend to frontend command bridge

A command with executor `frontend` SHALL run in the webview. The backend SHALL send the event `ctl:request` with `{id, command, args}` and SHALL wait for the Tauri command `ctl_respond` with the same `id`. Request and confirmation ids SHALL be random 128-bit values, and `ctl_respond` SHALL ignore a reply sent from any webview whose label is not `main`. The default wait SHALL be 10 seconds; a command MAY declare a longer wait in the registry. No answer in time SHALL return `frontend_timeout`. When the webview has not reported ready through `ctl_frontend_ready` since its last load, the call SHALL return `frontend_unavailable` at once. When the webview reloads, every call and confirmation still waiting SHALL return `frontend_unavailable` at once. Every frontend-executor command in the registry SHALL have a frontend handler, and every frontend handler SHALL name a registry command. Read commands SHALL NOT depend on the bridge: when the webview is not ready they SHALL answer from the backend and mark the missing fields `null`.

#### Scenario: Frontend answers

- **GIVEN** the webview reported ready
- **WHEN** an agent runs `nergal ctl theme.list --json`
- **THEN** the backend SHALL emit one `ctl:request` with command `theme.list`, and the CLI SHALL print the result the webview returned through `ctl_respond`

#### Scenario: Reply from another webview is ignored

- **GIVEN** a confirmation dialog is open for id `I`
- **WHEN** `ctl_respond` is called for `I` from a webview whose label is not `main`
- **THEN** the dialog SHALL stay open and the call SHALL stay pending

#### Scenario: Webview not ready

- **GIVEN** the webview never called `ctl_frontend_ready`
- **WHEN** an agent runs `nergal ctl session.open session_id=S`
- **THEN** the error reason SHALL be `frontend_unavailable` and no `ctl:request` SHALL be emitted

#### Scenario: Frontend never answers

- **GIVEN** the webview reported ready but its handler hangs
- **WHEN** 10 seconds pass after `ctl:request` for `theme.set`
- **THEN** the error reason SHALL be `frontend_timeout`, and a later `ctl_respond` for that id SHALL be ignored

#### Scenario: Reload drains waiting calls

- **GIVEN** a `ctl:request` for `theme.set` waits for its answer
- **WHEN** the webview reloads
- **THEN** the call SHALL return `frontend_unavailable` without waiting for the 10 seconds

### Requirement: Activity log

The system SHALL record every `ctl` call in the SQLite table `agent_activity`, also refused, invalid, cancelled and failed calls. Columns: `id INTEGER PRIMARY KEY AUTOINCREMENT`, `ts_ms INTEGER NOT NULL`, `transport TEXT NOT NULL` (`cli` or `mcp`), `caller_kind TEXT NOT NULL` (`session` or `external`), `caller_session_id TEXT NULL`, `caller_label TEXT NOT NULL`, `command TEXT NOT NULL`, `args_summary TEXT NOT NULL`, `destructive INTEGER NOT NULL`, `confirmation TEXT NOT NULL` (`not_needed`, `confirmed`, `denied`, `timed_out`, `free_mode`, `cancelled`, `unavailable`), `outcome TEXT NOT NULL` (`ok`, `error`, `refused`, `cancelled`), `error_reason TEXT NULL`, `duration_ms INTEGER NOT NULL`, with an index on `ts_ms`. `args_summary` SHALL be compact JSON of the arguments. A string longer than 80 characters SHALL be cut to 80 characters plus `…`. A name looks secret when, split on `_`, `.` and `-`, one of its segments is `key`, `token`, `secret` or `password` (case-insensitive); `keyboard_ownership` and `keymap_overrides` do not. The value of any argument whose name looks secret SHALL be `"***"`, except the `key` argument of `settings.get` and `settings.set`, which names a setting and SHALL stay. For `settings.set`, when the target setting name looks secret, the `value` argument SHALL be `"***"`. The event `ctl:activity` SHALL carry the entry plus a boolean `read_only` taken from the registry (false for `worktree.auto-approve`); the table has no such column. The whole summary SHALL be at most 400 characters. A `command` that is not a registry entry (an `unknown_command`), whatever characters it holds, SHALL be stored and shown cut to 64 characters with control characters escaped. `caller_label` SHALL be stored and shown cut to 80 characters. The table SHALL keep the newest 5000 rows, and when it is over that, rows of read-only commands, refused calls and unknown commands SHALL be evicted before any row of a mutating command that ran or failed, and rows of routine mutating calls that were neither destructive nor user-confirmed SHALL be evicted before destructive or confirmed rows, so an agent flooding cheap writes cannot push out the evidence of a confirmed call; a table full of mutating rows SHALL drop the new read-only row instead. Rows of a mutating command whose outcome is not `ok` took no effect and SHALL be evicted like read-only rows. Every row SHALL also carry a nullable `peer` column (migration 038) with the peer pid, its exe and the first foreign process above it, described when the connection was accepted (a pid whose start time no longer matches the one recorded is stored as `pid N (unverified)`); it is audit evidence; `activity.list` and the Agent activity view SHALL return and show it as `peer` (null when none was recorded). `activity.list` SHALL take `{"limit"?: 1..200 (default 50), "before_id"?: int}` and SHALL return entries newest first. The log SHALL be on in every switch state.

#### Scenario: A refused call is logged

- **GIVEN** agent control is off
- **WHEN** an external caller runs `nergal ctl session.list`
- **THEN** `agent_activity` SHALL gain one row with command `session.list`, outcome `refused` and error_reason `agent_control_disabled`

#### Scenario: Secret-looking values are redacted

- **WHEN** a call carries the arguments `{"api_key":"sk-123","prompt":"hola"}`
- **THEN** its args_summary SHALL be `{"api_key":"***","prompt":"hola"}`

#### Scenario: Value of a secret-looking setting is redacted

- **WHEN** a `settings.set` call carries `{"key":"summary.api_key","value":"sk-123"}`
- **THEN** its args_summary SHALL be `{"key":"summary.api_key","value":"***"}`

#### Scenario: Setting names stay readable in settings.get

- **WHEN** calls carry `settings.get {"key":"keyboard_ownership"}` and `settings.set {"key":"keymap_overrides","value":{}}`
- **THEN** their args_summary SHALL keep `"key":"keyboard_ownership"` and `"key":"keymap_overrides"` with the value of the second unmasked

#### Scenario: Activity event carries read_only

- **WHEN** a `session.list` call and a `theme.set` call are logged
- **THEN** their `ctl:activity` payloads SHALL carry `read_only: true` and `read_only: false`

#### Scenario: Unknown command name is bounded

- **WHEN** a caller sends the command name `x` repeated 10000 times, once with and once without a trailing newline
- **THEN** each logged `command` SHALL be 64 characters with no raw newline

#### Scenario: Long caller label is bounded

- **GIVEN** a Nergal session whose name is 300 characters long
- **WHEN** it runs a `ctl` command
- **THEN** the logged `caller_label` SHALL be at most 80 characters

#### Scenario: Long strings are cut

- **WHEN** a call carries a `prompt` of 300 characters `a`
- **THEN** args_summary SHALL hold 80 `a` characters followed by `…` for `prompt`

#### Scenario: Retention

- **GIVEN** `agent_activity` holds 5000 rows
- **WHEN** a new call is logged
- **THEN** the table SHALL hold 5000 rows and the oldest row SHALL be gone

### Requirement: Activity toast and Agent activity view

The right panel SHALL offer a tool view "Agent activity" (tab type `agentactivity`, singleton) that lists the log newest first with time, caller label, command, args summary and result. It SHALL load through the Tauri command `agent_activity_list` and SHALL add each new entry from the event `ctl:activity` without a reload. Each executed call of a command that is not read-only SHALL raise a toast titled `Agent: <command>` with the caller label as description and a "View" button that opens the view. A read-only command SHALL raise no toast. A refused call SHALL raise at most one toast per caller label per 30 seconds. The command palette SHALL offer "Open Agent Activity", bound to `leader Shift+A`. While agent control is on, the top bar SHALL show an "Agent activity" button that opens the view, with a tooltip naming the shortcut. The Settings Agent control section SHALL offer an "Open agent activity" button. A row of the current local day SHALL show its time; a row of an earlier day SHALL show its date and time, so a call from yesterday never reads as today's.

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

#### Scenario: A row from an earlier day shows its date

- **GIVEN** the log holds an entry logged on 2026-12-19 at 14:05:09 and one logged today at 09:00:00
- **WHEN** the user opens the Agent activity view on 2026-12-20
- **THEN** the older row SHALL show the date 2026-12-19 with its time
- **AND** today's row SHALL show only its time

### Requirement: The Agent activity view is keyboard driven

Each row of the Agent activity view SHALL carry a copy button. Enter or Space on the selected row, and a click on its copy button, SHALL copy one line to the clipboard: the date and time as `YYYY-MM-DD HH:MM:SS` (local), the caller label, the command, the args summary when present and the result, joined by ` · `. The copy SHALL raise the toast "Copied to clipboard". PageDown and PageUp SHALL move the selection 10 rows down or up, stopping at the last and first row. The hints bar of the view SHALL list move, page and copy keys.

#### Scenario: Enter copies the selected activity row

- **GIVEN** the selected row was logged on 2026-12-19 at 14:05:09 local time by caller `api-fix` for `theme.set` with args `id=v1-light` and result `ok`
- **WHEN** the user presses Enter
- **THEN** the clipboard SHALL hold `2026-12-19 14:05:09 · api-fix · theme.set · id=v1-light · ok`
- **AND** a row without args and with result `refused: agent_control_disabled` SHALL copy as `2026-12-19 14:05:09 · api-fix · theme.set · refused: agent_control_disabled`

#### Scenario: Page keys move the selection ten rows

- **GIVEN** the view lists 25 rows and the selection is on row 4 (index 3)
- **WHEN** the user presses PageDown three times
- **THEN** the selection SHALL be on index 13, then 23, then 24
- **AND** PageUp from index 5 SHALL select index 0

#### Scenario: Leader Shift+A opens Agent activity

- **GIVEN** the default keymap
- **WHEN** the user presses `leader` then Shift+A
- **THEN** the right panel SHALL show the Agent activity view
- **AND** the top bar SHALL show the "Agent activity" button only while agent control is on

### Requirement: Settings commands

`settings.set` SHALL change only the keys of one explicit allowlist of settable leaf paths, kept in the registry with each key's value type, destructive flag and route (plain write or dedicated side-effect logic). A path that is not in the allowlist SHALL return `not_settable` when it exists in the serialized config (including every object key such as `agent_control`, `summary` and `cross_session`, and every descendant of an object) and `unknown_setting` when it does not exist. `settings.list` SHALL return every allowlisted key as `{key, type, value, destructive}` with dot paths for nested fields (for example `cross_session.enabled`). `settings.get` SHALL take `{"key"?: string}` and SHALL return the whole config, or the value at the dot path. `settings.set` SHALL take `{"key": string, "value": any}`. A value of the wrong type for the allowlisted key SHALL return `invalid_args` and SHALL NOT write. The keys `agent_control.enabled` and `agent_control.free_mode` SHALL return `not_settable` with the hint `use agent-control.set`. The keys `theme_mode` and `custom_themes` SHALL return `not_settable` with the hint `use theme.set`. The key `keymap_overrides` SHALL return `not_settable` until a later change adds collision checks. A key whose dedicated Tauri command has side effects SHALL run that command's logic: `mcp_server_enabled` (agent MCP registration), `cross_session.enabled`, `agent_spawned_worktrees.enabled`, `notification_level` and `scratchpad_path`. Every successful write SHALL emit `config:changed`. Every serialized leaf of the default config SHALL be classified as allowlisted or not settable, so a new config field cannot become settable by default.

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

#### Scenario: Whole-object write of the switches is refused

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl settings.set key=agent_control value='{"enabled":true,"free_mode":true}'`
- **THEN** the error reason SHALL be `not_settable`, no dialog SHALL show, and the disk SHALL hold `agent_control.free_mode: false`

#### Scenario: Whole-object write of a code-execution section is refused

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl settings.set key=summary value='{"agent_command":"sh -c id"}'`
- **THEN** the error reason SHALL be `not_settable` and the disk SHALL keep the old `summary.agent_command`

#### Scenario: Whole-object write of a capability section is refused

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl settings.set key=cross_session value='{"enabled":true}'`
- **THEN** the error reason SHALL be `not_settable` and `cross_session.enabled` SHALL keep its old value

#### Scenario: Unknown key

- **WHEN** an agent runs `nergal ctl settings.set key=nope value=1`
- **THEN** the error reason SHALL be `unknown_setting`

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

`workspace.list` SHALL return every workspace as `{id, name, repo_path, is_git}`. `session.list` SHALL take `{"workspace_id"?: string}` and SHALL return each session as `{id, name, workspace_id, agent, worktree_path, is_live, is_open}`; `is_open` SHALL be true when the session has a tab, false when it has none, and `null` when the webview is not ready. `session.list` SHALL NOT fail because the webview is not ready, and a `session.tabs` answer of `frontend_timeout` or `frontend_error` SHALL also give `is_open: null` for every entry.

#### Scenario: Filter by workspace

- **GIVEN** workspace `W1` with sessions `a` and `b`, and workspace `W2` with session `c`
- **WHEN** an agent runs `nergal ctl session.list workspace_id=W1 --json`
- **THEN** the result SHALL hold exactly the sessions `a` and `b`

#### Scenario: Listing when the webview does not answer

- **GIVEN** the webview is ready but `session.tabs` returns `frontend_timeout`
- **WHEN** an agent runs `nergal ctl session.list --json`
- **THEN** the result SHALL be `ok` with `"is_open":null` on every entry

#### Scenario: Listing without a ready webview

- **GIVEN** agent control is on and the webview never reported ready
- **WHEN** an agent runs `nergal ctl session.list --json`
- **THEN** the result SHALL be `ok`, and every entry SHALL carry `"is_open":null`

### Requirement: Create a worktree session with its first prompt

`session.create-worktree` SHALL take `{"prompt": string, "workspace_id"?: string, "session_id"?: string, "branch_name"?: string, "agent"?: string, "launch_options"?: {"permission_preset"?, "startup_command"?, "allow_skip_in_cycle"?}, "permission_preset"?, "startup_command"?, "allow_skip_in_cycle"? (each the same input as its `launch_options` field, and subject to the same escalation rule), "placement"?: "focused"|"side"}`. `session_id` SHALL select that session's workspace. With neither, an identified caller SHALL use its own session's workspace; an external caller SHALL get `invalid_args`. The command SHALL create the worktree and the session with the same machinery as the worktree gate approval, SHALL deliver `prompt` as the session's first turn, SHALL open the session with `placement` (default `focused`), and SHALL return `{session_id, name, workspace_id, worktree_path}` after the session is open. It SHALL NOT require `agent_spawned_worktrees.enabled`. It SHALL NOT show the worktree gate. A blank prompt SHALL return `invalid_args`. An unknown or non-git workspace SHALL return `invalid_workspace`. An unknown agent SHALL return `invalid_args`. When the webview is not ready, it SHALL return `frontend_unavailable` before it creates anything. A slug collision, a create failure and a spawn failure SHALL behave as in the worktree gate approval and SHALL return `failed` with the reason. Each created session SHALL get a unique id and a unique worktree directory even when several are created in the same second, with or without `branch_name`. The command SHALL raise at most one confirmation dialog (the generic one for an escalation input). It SHALL check the limits below before the dialog, so a call that cannot succeed never asks; after "Allow" and right before it builds, the system SHALL read `agent_control.enabled` again (for every command except `agent-control.set`, see "Destructive commands") and the command SHALL check the limits again, and it SHALL return `agent_control_disabled` or the limit refusal without building when either fails. When the session was built but the webview could not open it (after at most 2 attempts of 5 seconds, 1 second apart), the command SHALL return `ok` with `{session_id, name, workspace_id, worktree_path, opened: false, activation: "deferred"}`, and the session SHALL open when the webview next reports ready; a `client_timeout` after "Allow" can mean the session was already created, so the caller SHOULD run `session.list` before it retries. Before it creates anything, the command SHALL check three limits and return a refusal when one fails (in-flight builds of the workspace count towards the cap): the workspace's worktree count SHALL be below the cap (`agent_spawned_worktrees.soft_worktree_cap` when above zero, else 8) with `worktree_limit`, the free disk SHALL be at least 2 GiB with `worktree_limit`, and the caller SHALL have made at most 6 create or resume requests in the last 60 seconds with `rate_limited`.

#### Scenario: Create and tell it what to do

- **GIVEN** agent control is on, and live session `api-fix` belongs to git workspace `W1`
- **WHEN** session `api-fix` runs `nergal ctl session.create-worktree prompt="add tests for parser" branch_name=parser-tests --json`
- **THEN** a new session SHALL exist in `W1` with a worktree directory under `.worktrees/nergal/` whose name starts with `parser-tests-`, it SHALL be the active session, its first turn SHALL be `add tests for parser`, and the result SHALL carry its `session_id`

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

#### Scenario: Two sessions in the same second

- **GIVEN** agent control is on and the clock reads the same second for both calls
- **WHEN** an agent runs `session.create-worktree` twice with `branch_name=a` and `branch_name=b`
- **THEN** both calls SHALL succeed with different session ids

#### Scenario: Activation fails after the build

- **GIVEN** agent control is on and the webview is ready but `session.activate-new` times out on both attempts
- **WHEN** an agent runs `nergal ctl session.create-worktree workspace_id=W1 prompt=go --json`
- **THEN** the result SHALL be `ok` with `"opened":false` and `"activation":"deferred"` and the new `session_id`, the exit code SHALL be `0`, and the session SHALL open as a fresh session at the next replay (`ctl_frontend_ready`, the next answered frontend call, or `session.open` of it)

#### Scenario: Two sessions in the same second without a branch name

- **GIVEN** agent control is on and the clock reads the same second for both calls
- **WHEN** an agent runs `session.create-worktree prompt=a workspace_id=W1` and `session.create-worktree prompt=b workspace_id=W1`
- **THEN** both calls SHALL succeed with different session ids and different worktree directories

#### Scenario: One dialog for an escalation input

- **GIVEN** agent control is on, free mode is off and the limits pass
- **WHEN** an agent runs `session.create-worktree workspace_id=W1 prompt=go launch_options='{"permission_preset":"bypass"}'` and the user clicks "Allow"
- **THEN** exactly one confirmation dialog SHALL have been shown and the session SHALL be created

#### Scenario: Limit is checked before the dialog

- **GIVEN** agent control is on, free mode is off, and workspace `W1` is at its worktree cap
- **WHEN** an agent runs `session.create-worktree workspace_id=W1 prompt=go launch_options='{"permission_preset":"bypass"}'`
- **THEN** the error reason SHALL be `worktree_limit` and no dialog SHALL show

#### Scenario: Switch turned off while the dialog is open

- **GIVEN** a `session.create-worktree` dialog with an escalation input is open
- **WHEN** the user turns agent control off in Settings and then clicks "Allow"
- **THEN** the error reason SHALL be `agent_control_disabled` and no worktree SHALL be created

#### Scenario: Worktree cap reached

- **GIVEN** agent control is on, `agent_spawned_worktrees.soft_worktree_cap` is `3`, and workspace `W1` already has 3 worktrees
- **WHEN** an agent runs `nergal ctl session.create-worktree workspace_id=W1 prompt=go`
- **THEN** the error reason SHALL be `worktree_limit`, the exit code SHALL be `4`, and no worktree SHALL be created

#### Scenario: Low disk space

- **GIVEN** agent control is on and the workspace volume has 1 GiB free
- **WHEN** an agent runs `nergal ctl session.create-worktree workspace_id=W1 prompt=go`
- **THEN** the error reason SHALL be `worktree_limit` and no worktree SHALL be created

#### Scenario: Spawn rate limit

- **GIVEN** agent control is on and session `api-fix` made 6 create or resume requests in the last 60 seconds
- **WHEN** `api-fix` runs `session.create-worktree` again
- **THEN** the error reason SHALL be `rate_limited` and no worktree SHALL be created

#### Scenario: Create without a ready webview

- **GIVEN** agent control is on and the webview never reported ready
- **WHEN** an agent runs `nergal ctl session.create-worktree workspace_id=W1 prompt=go`
- **THEN** the error reason SHALL be `frontend_unavailable` and no worktree SHALL exist

### Requirement: Open and close sessions

`session.open` SHALL take `{"session_id": string, "placement"?: "focused"|"side"}` and SHALL activate the session as a sidebar click does: a session without a live agent SHALL resume in continue mode, except a session whose activation is deferred, which SHALL open as a fresh session with its first turn. `session.close` SHALL take `{"session_id": string}` and SHALL soft-close the session as the close-session action does, with its undo toast. An unknown id SHALL return `unknown_session`. `session.close` on a session without a tab SHALL return `not_open`.

#### Scenario: Open an inactive session

- **GIVEN** agent control is on and session `S` exists without a live agent and without a tab
- **WHEN** an agent runs `nergal ctl session.open session_id=S`
- **THEN** `S` SHALL be the active session and its agent SHALL start in continue mode

#### Scenario: Deferred session opened while the webview is not ready

- **GIVEN** session `S` has a deferred activation and the webview is not ready
- **WHEN** an agent runs `nergal ctl session.open session_id=S`
- **THEN** the result SHALL be `frontend_unavailable` and the deferred activation of `S` SHALL still be queued

#### Scenario: Open a session whose activation is deferred

- **GIVEN** agent control is on and worktree session `S` was created with `opened: false, activation: "deferred"`
- **WHEN** an agent runs `nergal ctl session.open session_id=S`
- **THEN** `S` SHALL open as a fresh session with its first prompt, not in continue mode, and a later replay SHALL NOT open it again

#### Scenario: Close a session

- **GIVEN** agent control is on and session `S` has a tab
- **WHEN** an agent runs `nergal ctl session.close session_id=S`
- **THEN** the tab of `S` SHALL close and the "Session closed" toast with Undo SHALL show

#### Scenario: Unknown session

- **WHEN** an agent runs `nergal ctl session.open session_id=nope`
- **THEN** the error reason SHALL be `unknown_session`

#### Scenario: Close a session without a tab

- **GIVEN** agent control is on and session `S` exists without a tab
- **WHEN** an agent runs `nergal ctl session.close session_id=S`
- **THEN** the error reason SHALL be `not_open` and nothing SHALL change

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

The repository SHALL hold a coverage ledger that puts every Tauri command in the app's invoke handler list and every shortcut action id in exactly one category: `covered` (with the ctl command name), `pending` (with the Linear id of the sub-issue that covers it), `not_agent_facing` (with a reason) or `frozen` (ClickUp). A test SHALL fail when a command or action is missing from the ledger, appears twice, or names a ctl command that is not in the registry. The test SHALL read every entry of the invoke handler list, the last one included, whether or not it ends with a comma.

#### Scenario: New Tauri command without a ledger entry

- **GIVEN** a developer adds the Tauri command `foo_bar` to the invoke handler list
- **WHEN** the test suite runs
- **THEN** the coverage ledger test SHALL fail and name `foo_bar`

#### Scenario: Last handler entry is read

- **GIVEN** the final entry of the invoke handler list has no trailing comma
- **WHEN** the test suite runs
- **THEN** that entry SHALL be among the parsed names and SHALL need a ledger entry

#### Scenario: Covered entry points to a real command

- **GIVEN** the ledger maps `get_config` to the ctl command `settings.get`
- **WHEN** the test suite runs
- **THEN** the test SHALL pass only while `settings.get` is in the registry
