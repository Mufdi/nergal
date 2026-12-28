# agent-control Specification

## Purpose

TBD - created by archiving change agent-control-foundation. Update Purpose after archive.

## Requirements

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

`settings.set` SHALL change only the keys of one explicit allowlist of settable leaf paths, kept in the registry with each key's value type, destructive flag, route (plain write or dedicated side-effect logic), optional range, and optional safe values. A nullable key SHALL leave `value` untyped in the schema and the executor SHALL check it. A path that is not in the allowlist SHALL return `not_settable` when it exists in the serialized config (including every object key such as `agent_control`, `summary` and `cross_session`, and every descendant of an object) and `unknown_setting` when it does not exist. `settings.list` SHALL return every allowlisted key as `{key, type, value, destructive}` with dot paths for nested fields (for example `cross_session.enabled`). `settings.get` SHALL take `{"key"?: string}` and SHALL return the whole config, or the value at the dot path. `settings.set` SHALL take `{"key": string, "value": any}`. A value of the wrong type for the allowlisted key SHALL return `invalid_args` and SHALL NOT write, and so SHALL an integer outside the key's range and an enum value outside its options. These checks SHALL run before the confirmation dialog, so an invalid value shows no dialog and does not use the destructive cooldown, and SHALL run again in the executor. The keys `agent_control.enabled` and `agent_control.free_mode` SHALL return `not_settable` with the hint `use agent-control.set`. The keys `theme_mode` SHALL return `not_settable` with the hint `use theme.set`, and `custom_themes` with the hint `use theme.custom-create, theme.custom-update or theme.custom-delete`. The key `keymap_overrides` SHALL return `not_settable` with the hint `use keymap.set`. The key `agent_overrides` SHALL return `not_settable` with the hint `use agent.override-set`, and `summary.disabled_projects` with the hint `use summary.set-project-disabled`. The ClickUp keys SHALL return `not_settable` with the hint `ClickUp is frozen`. A key whose dedicated Tauri command has side effects SHALL run that command's logic: `mcp_server_enabled` (agent MCP registration), `cross_session.enabled`, `agent_spawned_worktrees.enabled`, `notification_level` and `scratchpad_path`. `default_agent` SHALL return `invalid_args` for an id that no adapter registers, through the existing default-agent check. An enum key SHALL be destructive unless its value is one of the key's safe values (`summary.backend` with `off`). Every successful write SHALL emit `config:changed`. Every serialized leaf of the default config SHALL be classified as allowlisted or not settable, with a reason for each not settable one, so a new config field cannot become settable by default and cannot be left unclassified. A test over `Config::default()` SHALL fail on any leaf that is in neither list, and on any not-settable entry that has no reason.

#### Scenario: Set a plain key

- **GIVEN** agent control is on
- **WHEN** an agent runs `nergal ctl settings.set key=panel_glow value=true --json`
- **THEN** the disk SHALL hold `panel_glow: true`, `config:changed` SHALL be emitted once, and the result SHALL be `{"key":"panel_glow","value":true}`

#### Scenario: Wrong type

- **WHEN** an agent runs `nergal ctl settings.set key=panel_glow value='"yes"'`
- **THEN** the error reason SHALL be `invalid_args` and the disk SHALL keep the old `panel_glow`

#### Scenario: Integer out of range

- **WHEN** an agent runs `nergal ctl settings.set key=cross_session.max_hops value=500`
- **THEN** the error reason SHALL be `invalid_args` and the disk SHALL keep the old `cross_session.max_hops`

#### Scenario: An invalid value shows no dialog

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl settings.set key=cross_session.max_hops value=500`
- **THEN** the error reason SHALL be `invalid_args`, no dialog SHALL show and the next valid destructive call SHALL NOT wait on a cooldown

#### Scenario: Soft worktree cap of zero is valid

- **WHEN** an agent runs `nergal ctl settings.set key=agent_spawned_worktrees.soft_worktree_cap value=0`
- **THEN** the disk SHALL hold `soft_worktree_cap: 0`, which for agent-spawned worktrees means the default hard cap of eight, and 201 SHALL return `invalid_args`

#### Scenario: Request timeout below the clamp is refused

- **WHEN** an agent runs `nergal ctl settings.set key=agent_spawned_worktrees.request_timeout_secs value=5`
- **THEN** the error reason SHALL be `invalid_args`

#### Scenario: Enum outside its options

- **WHEN** an agent runs `nergal ctl settings.set key=keyboard_ownership value='"both"'`
- **THEN** the error reason SHALL be `invalid_args` and the disk SHALL keep the old value

#### Scenario: Side-effect key uses the dedicated logic

- **GIVEN** agent control and free mode are on and `mcp_server_enabled` is `false`
- **WHEN** an agent runs `nergal ctl settings.set key=mcp_server_enabled value=true`
- **THEN** the disk SHALL hold `mcp_server_enabled: true` and the `nergal mcp` entry SHALL be registered in the agent MCP configs, as `mcp_set_enabled(true)` does

#### Scenario: Redirected key

- **WHEN** an agent runs `nergal ctl settings.set key=theme_mode value='"v1-light"'`
- **THEN** the error reason SHALL be `not_settable` and the hint SHALL be `use theme.set`

#### Scenario: Keymap is redirected to its command

- **WHEN** an agent runs `nergal ctl settings.set key=keymap_overrides value='{"open-git":"ctrl+alt+y"}'`
- **THEN** the error reason SHALL be `not_settable`, the hint SHALL be `use keymap.set`, and the config SHALL NOT change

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

#### Scenario: A formerly blocked tuning key is settable

- **GIVEN** agent control is on and free mode is on
- **WHEN** an agent runs `nergal ctl settings.set key=summary.history_window_days value=14`
- **THEN** the disk SHALL hold `summary.history_window_days: 14`

#### Scenario: Raising a spawn limit asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl settings.set key=agent_spawned_worktrees.max_pending_per_session value=20`
- **THEN** a dialog SHALL show before the value is written

#### Scenario: Turning the summary backend off does not ask

- **GIVEN** agent control is on, free mode is off and `summary.backend` is `agent_cli`
- **WHEN** an agent runs `nergal ctl settings.set key=summary.backend value='"off"'`
- **THEN** no dialog SHALL show and the backend SHALL be `off`

#### Scenario: Turning the summary backend on asks

- **GIVEN** agent control is on, free mode is off and `summary.backend` is `off`
- **WHEN** an agent runs `nergal ctl settings.set key=summary.backend value='"api_key"'`
- **THEN** a dialog SHALL show before the value is written

#### Scenario: Unknown agent id

- **WHEN** an agent runs `nergal ctl settings.set key=default_agent value='"nope"'`
- **THEN** the error reason SHALL be `invalid_args` and `default_agent` SHALL NOT change

#### Scenario: Unknown key

- **WHEN** an agent runs `nergal ctl settings.set key=nope value=1`
- **THEN** the error reason SHALL be `unknown_setting`

#### Scenario: Every default leaf is classified

- **WHEN** the test suite flattens `Config::default()` into leaf paths
- **THEN** every leaf, or an ancestor object of it, SHALL be allowlisted or SHALL appear on the not-settable list with a non-empty reason, and no allowlisted key SHALL be absent from the config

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

The repository SHALL hold a coverage ledger that puts every Tauri command in the app's invoke handler list and every shortcut action id in exactly one category: `covered` (with the ctl command name), `not_agent_facing` (with a reason) or `frozen` (ClickUp, Windows, macOS, OpenCode, Pi). A `pending` entry SHALL NOT exist: a test SHALL fail while any entry is `pending`, and SHALL print the names of the entries that are. A test SHALL fail when a command or action is missing from the ledger, appears twice, or names a ctl command that is not in the registry. The test SHALL read every entry of the invoke handler list, the last one included, whether or not it ends with a comma. Every `not_agent_facing` entry SHALL carry a reason of at least ten characters.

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

#### Scenario: No entry is pending

- **GIVEN** a developer adds a ledger entry `Pending("FRI-999")`
- **WHEN** the test suite runs
- **THEN** `ledger_has_no_pending_entries` SHALL fail and name that entry

#### Scenario: The closed ledger passes

- **WHEN** the test suite runs on the integrated branch
- **THEN** every invoke handler and every shortcut action SHALL be `covered`, `not_agent_facing` or `frozen`, and `ledger_has_no_pending_entries` SHALL pass

#### Scenario: A reason is required

- **GIVEN** a `not_agent_facing` entry with the reason `n/a`
- **WHEN** the test suite runs
- **THEN** the ledger test SHALL fail and name that entry

### Requirement: Workspace commands

The system SHALL provide these workspace commands, all gated by agent control like every `ctl` command.

- `workspace.get` (read-only) SHALL take `{"workspace_id": string}` and return the workspace row (`id`, `name`, `repo_path`, `is_git`), its sessions and `env_shell_suggestions`. The OpenSpec and plans directory getters belong to FRI-689 (`openspec.dirs`), so this command does not return them. An unknown id SHALL return `unknown_workspace`.
- `workspace.create` SHALL take `{"path": string}`. The path SHALL be absolute, otherwise `invalid_args` with the reason `path_not_absolute`; the daemon never resolves a path against its own working directory. The system SHALL canonicalize the path (symlinks resolved, trailing separator dropped) before it compares or stores it. A path that is not a directory SHALL return `invalid_args`. A path whose canonical form already is a workspace SHALL return that workspace with `created: false` and SHALL NOT create a second row. Otherwise it SHALL create the workspace with the id and name rules of the Tauri command `create_workspace` and return `{workspace, created: true, shown}`, where `shown` tells whether the open window now lists it. A non-git directory SHALL create a workspace with `is_git: false`. A workspace that is inside its delete grace window SHALL return `pending_delete` and create nothing. The Tauri command `create_workspace` SHALL use the same core and so canonicalize too, and the idempotency lookup SHALL compare the canonical form of every stored `repo_path`, so a row stored before this change in a non-canonical spelling is still found; stored rows are not migrated.
- `workspace.delete` SHALL take `{"workspace_id": string}`, validate it, and schedule the deletion through the same grace window as the sidebar (the workspace leaves the window at once, the PTYs and worktrees go when the window ends, an Undo toast is shown). It SHALL return `{scheduled: true, finalizes_in_ms}` and SHALL NOT wait for the window to end. It SHALL return `frontend_unavailable` and delete nothing when the webview is not ready. Its rule is `always`.
- `workspace.reorder` SHALL take `{"ordered_ids": string[]}`. The list SHALL hold every workspace id exactly once, otherwise `invalid_order` and no change. It SHALL persist the order and update the sidebar.
- `workspace.set-openspec-dir` and `workspace.set-plans-dir` SHALL take `{"workspace_id": string, "dir": string|null}`. `null` or a blank string SHALL clear the override. They are destructive when `dir` is a non-blank string.
- `workspace.set-env-shells` SHALL take `{"workspace_id": string, "suggestions": [{"label", "command", "cwd"?}]}` and store them with the blank-command entries dropped, as the Tauri command does. It is destructive when any stored entry has a non-blank `command`.
- `workspace.init-git` SHALL take `{"workspace_id": string}` and run `git init` in the workspace directory when it is not a repository. It SHALL return `{initialized: bool}`, `false` when the directory already was a repository, and SHALL update `is_git` in the sidebar.

#### Scenario: Create a workspace

- **GIVEN** agent control is on and `/work/api` is a git directory that is not a workspace
- **WHEN** an agent runs `nergal ctl workspace.create path=/work/api --json`
- **THEN** the result SHALL hold `created: true`, `workspace.list` SHALL list one workspace named `api`, and the sidebar SHALL show it

#### Scenario: Create is idempotent

- **GIVEN** `/work/api` already is a workspace
- **WHEN** an agent runs `workspace.create path=/work/api`
- **THEN** the result SHALL hold `created: false` and the same workspace id, and `workspace.list` SHALL still list one workspace for that path

#### Scenario: Create rejects a file

- **WHEN** an agent runs `workspace.create path=/work/api/README.md`
- **THEN** the error reason SHALL be `invalid_args` and no workspace SHALL be created

#### Scenario: Delete asks first and honors the Undo window

- **GIVEN** agent control is on, free mode is off, and workspace `W1` holds two sessions
- **WHEN** an agent runs `workspace.delete workspace_id=W1` and the user clicks "Allow"
- **THEN** the result SHALL hold `scheduled: true`, `W1` SHALL leave the sidebar at once, and the worktrees of its sessions SHALL still exist until the grace window ends

#### Scenario: Delete needs the window

- **GIVEN** the webview is not ready
- **WHEN** an agent runs `workspace.delete workspace_id=W1` in free mode
- **THEN** the error reason SHALL be `frontend_unavailable` and `W1` SHALL still exist

#### Scenario: Reorder rejects a partial list

- **GIVEN** workspaces `A`, `B` and `C`
- **WHEN** an agent runs `workspace.reorder ordered_ids='["A","C"]'`
- **THEN** the error reason SHALL be `invalid_order` and the stored order SHALL NOT change

#### Scenario: Reorder persists

- **WHEN** an agent runs `workspace.reorder ordered_ids='["C","A","B"]'`
- **THEN** `workspace.list` SHALL return `C`, `A`, `B` in that order

#### Scenario: Directory override asks, clearing does not

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `workspace.set-plans-dir workspace_id=W1 dir=/tmp/plans` and then `workspace.set-plans-dir workspace_id=W1 dir=null`
- **THEN** the first call SHALL raise the dialog and the second SHALL run without one

#### Scenario: Env shell command asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `workspace.set-env-shells workspace_id=W1 suggestions='[{"label":"api","command":"pnpm dev"}]'`
- **THEN** the dialog SHALL show the command text, and nothing SHALL be stored before "Allow"

#### Scenario: Init git

- **GIVEN** workspace `W2` points to a directory without `.git`
- **WHEN** an agent runs `workspace.init-git workspace_id=W2` twice
- **THEN** the first result SHALL hold `initialized: true`, the second `initialized: false`, and `workspace.get` SHALL report `is_git: true`

### Requirement: Session commands

The system SHALL provide these session commands.

- `session.create` SHALL take `{"workspace_id": string, "name": string, "agent"?: string, "launch_options"?: {"permission_preset"?, "startup_command"?, "allow_skip_in_cycle"?}, "env_shells"?: [{"label", "command", "cwd"?}], "prompt"?: string, "placement"?: "focused"|"side"}`. It SHALL create the session with the rules of the Tauri command `create_session` (the first session of a workspace uses the repository root, later sessions of a git workspace get a worktree), SHALL queue `prompt` as the session's first turn when it is non-blank, SHALL open the session with `placement` (default `focused`) and SHALL return `{session_id, name, workspace_id, worktree_path, opened, activation}` as `session.create-worktree` does. A blank `name` SHALL return `invalid_args`, an unknown workspace `unknown_workspace`, an unknown agent `invalid_args`. When the agent is omitted, the agent of the project SHALL be resolved through one resolver shared by the precheck, the worktree gate and the executors (`agent_overrides`, then `default_agent`, then Claude Code; an id that is not valid falls through to Claude Code), and the precheck SHALL pin the resolved agent into the arguments; `settings.set default_agent` SHALL accept only a registered agent id or null, and an explicit agent SHALL be checked against the registered agents. The core SHALL take the resolved agent as an input. Every created session SHALL get a unique id and worktree slug even when two creates run in the same second, and a failed database insert SHALL remove the worktree it just built. It SHALL check the spawn limits of `session.create-worktree` before the dialog and again before it builds, and SHALL hold a spawn ticket while it builds. A session that gets no worktree (the first session of a workspace, or any session of a non-git workspace) SHALL take its ticket with the resume kind (rate window and auto budget, no worktree cap, no disk check); a non-git workspace SHALL create a repository-root session and SHALL NOT fail with `failed` for an unavailable worktree count. The ticket rule SHALL be: `try_acquire` when a dialog confirmed the call, `try_acquire_auto` with `register_session` otherwise.
- `session.rename` SHALL take `{"session_id": string, "name": string}`. A blank name or a name over 200 characters SHALL return `invalid_args`. It SHALL rename through the same path as the sidebar (a Codex session also gets its rename delivered) and update the window. Renaming a session other than the caller's own SHALL be destructive (it asks with free mode off), because a renamed session can pass for another in every dialog; renaming the caller's own session SHALL NOT ask. The dialog SHALL show the target's id, name, workspace and branch.
- `session.delete` SHALL take `{"session_id": string}`, validate it, and schedule the deletion through the same grace window as the sidebar. It SHALL return `{scheduled: true, finalizes_in_ms}`. An unknown id SHALL return `unknown_session`. The last repository-root session of a workspace SHALL return `last_root_session`, as the Tauri command refuses it. It SHALL return `frontend_unavailable` and delete nothing when the webview is not ready. Its rule is `always`.
- `session.set-env-shells` SHALL take `{"session_id": string, "env_shells": [{"label", "command", "cwd"?}]}`.
- `session.search-output` (read-only) SHALL take `{"session_id": string, "query": string, "case_sensitive"?: bool, "limit"?: integer}` and search the screen and scrollback of that session's terminal. `limit` SHALL default to 20 and SHALL NOT exceed 100. It SHALL return `{matches: [{row, text}], truncated}` with one entry per terminal row (several hits in one row count once) and `text` set to the whole logical line, cut to 200 characters. `limit` SHALL apply after that row grouping. A blank query SHALL return `invalid_args`, and a query over 256 characters SHALL return `invalid_args` with the reason `query_too_long` instead of an empty list. A session without a terminal SHALL return `not_live`.

#### Scenario: Create a session with a first prompt

- **GIVEN** agent control is on and workspace `W1` is a git repository with one session
- **WHEN** an agent runs `nergal ctl session.create workspace_id=W1 name=docs prompt="update the README" --json`
- **THEN** a new session `docs` SHALL exist in `W1` with its own worktree, it SHALL be the active session, its first turn SHALL be `update the README`, and the result SHALL carry its `session_id`

#### Scenario: First session of a workspace

- **GIVEN** workspace `W3` has no session
- **WHEN** an agent runs `session.create workspace_id=W3 name=main`
- **THEN** the session SHALL use the repository root and its `worktree_path` SHALL be `null`

#### Scenario: Escalation input or env shell asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `session.create workspace_id=W1 name=x env_shells='[{"label":"s","command":"make dev"}]'`
- **THEN** the dialog SHALL show the env shell command and no session SHALL exist before "Allow"

#### Scenario: Plain create does not ask

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `session.create workspace_id=W1 name=docs`
- **THEN** no dialog SHALL appear and the session SHALL be created

#### Scenario: Create obeys the spawn limits

- **GIVEN** workspace `W1` is at the worktree cap
- **WHEN** an agent runs `session.create workspace_id=W1 name=extra`
- **THEN** the error reason SHALL be `worktree_limit` and no session SHALL be created

#### Scenario: Rename

- **WHEN** an agent runs `session.rename session_id=S1 name="parser tests"`
- **THEN** `session.list` SHALL show the new name and the sidebar SHALL show it without a reload

#### Scenario: Delete refuses the last root session

- **GIVEN** `R1` is the only repository-root session of its workspace
- **WHEN** an agent runs `session.delete session_id=R1` in free mode
- **THEN** the error reason SHALL be `last_root_session` and `R1` SHALL still exist

#### Scenario: Delete is soft and asks

- **GIVEN** agent control is on, free mode is off, and `S2` is a worktree session
- **WHEN** an agent runs `session.delete session_id=S2` and the user clicks "Allow"
- **THEN** `S2` SHALL leave the sidebar and the tab bar at once, an Undo toast SHALL be shown, and its worktree SHALL still exist until the grace window ends

#### Scenario: Search the output

- **GIVEN** the terminal of live session `S1` shows the line `error[E0382]: borrow of moved value`
- **WHEN** an agent runs `session.search-output session_id=S1 query=E0382`
- **THEN** the result SHALL hold one match whose `text` contains `E0382`

#### Scenario: Search caps the result

- **GIVEN** the scrollback of `S1` holds 500 matching lines
- **WHEN** an agent runs `session.search-output session_id=S1 query=line limit=500`
- **THEN** the error reason SHALL be `invalid_args`, and with `limit=100` the result SHALL hold at most 100 matches and `truncated: true`

### Requirement: Send a prompt to a live session only when it is ready

`session.send` SHALL take `{"session_id": string, "text": string}`. It SHALL paste `text` into the target's agent terminal and submit it, with the delivery primitive of the cross-session wake, and ONLY when the target is ready by the same rule as the wake: the session has a live agent terminal, its last turn has completed, the terminal is in raw mode in the process group that completed the turn, nothing else reads the terminal, and the input draft is clean. In every other case it SHALL deliver nothing, SHALL queue nothing and SHALL return `not_ready` with a hint to retry after the session goes idle. An unknown session SHALL return `unknown_session`, a session without a live terminal `not_live`, a target equal to the caller's own session `self_send`, a blank text or a text over 16000 characters `invalid_args`. Control characters and paste markers SHALL be stripped from `text` before delivery. A second send to a session whose previous send is still settling SHALL return `not_ready`. The result SHALL be `{delivered: true}` once the submit is confirmed, `delivery_failed` when the paste or the submit fails.

The command SHALL be destructive when the target session escalates: its stored launch options carry a preset that runs without approval (`bypass`; for Claude Code also `auto`; for Codex also `Accept edits`, which launches with approval set to never), `allow_skip_in_cycle`, or a `startup_command`, or the `permission_mode` that its hooks last reported is `bypassPermissions` or `auto`. Nergal SHALL store that field per session from the raw hook payload of the `SessionStart`, `UserPromptSubmit`, `Stop` and `PreToolUse` events; the value stays as old as the last hook, so a Shift+Tab switch is seen at the next hook (accepted). One helper, `session_escalates(agent, options, live_mode)`, builds on the existing `launch_escalates(options)` and decides this for `session.send`, `session.resume` and `session.open`; it does not replace `escalation_inputs` of the auto-approve path (design D6). A Claude Code session launched with the `default` preset (Nergal passes no permission flag, so the CLI starts in the `permissions.defaultMode` of its settings) whose hooks have not reported a mode yet SHALL be judged by that setting: the helper SHALL read the settings layers in the order managed settings, `<cwd>/.claude/settings.local.json`, `<cwd>/.claude/settings.json`, the user's `settings.json` (in `$CLAUDE_CONFIG_DIR` when that variable is set and not empty, else in `~/.claude`), the first layer that sets `defaultMode` decides, and `bypassPermissions` or `auto` escalate; a layer that exists but cannot be read or parsed, or holds a `defaultMode` that is not a string, ahead of the deciding layer SHALL count as escalating until a hook reports the mode. A reported mode and an explicit preset SHALL win over the setting. Every caller of the helper (`session.send`, `session.resume`, `session.open`, `session.create`, `session.create-worktree` and the auto-approval) SHALL apply this, with the session's worktree, else its workspace's repository, as `<cwd>`. A resume request SHALL use the target session's worktree as `<cwd>`. A call that starts a session in a new worktree (`session.create-worktree`, `session.create` of a worktree session, and a create request of the auto-approval) SHALL judge the repository twice, with its `.claude/settings.local.json` and without it, because git does not copy that untracked file into the new worktree; it SHALL escalate when either view escalates. `execute` SHALL learn this in a precheck (after `authorize::decide`, before the dialog); a precheck that marks a call destructive SHALL follow the destructive rule (a dialog unless free mode is on) and SHALL set `destructive` in the activity entry. A target that is not in the database SHALL return `unknown_session` from the same precheck.

#### Scenario: Delivered to an idle agent

- **GIVEN** agent control is on, session `S1` is live and idle in raw mode
- **WHEN** another session runs `nergal ctl session.send session_id=S1 text="run the parser tests"`
- **THEN** the text SHALL be pasted into the terminal of `S1` and submitted, and the result SHALL be `{delivered: true}`

#### Scenario: Busy agent gets nothing

- **GIVEN** session `S1` is live and running a turn
- **WHEN** an agent runs `session.send session_id=S1 text="hi"`
- **THEN** the error reason SHALL be `not_ready`, nothing SHALL be written to the terminal of `S1`, and no message SHALL be queued

#### Scenario: Session without a terminal

- **GIVEN** session `S3` ended and has no terminal
- **WHEN** an agent runs `session.send session_id=S3 text="hi"`
- **THEN** the error reason SHALL be `not_live`

#### Scenario: Self send is refused

- **WHEN** session `S1` runs `session.send session_id=S1 text="hi"`
- **THEN** the error reason SHALL be `self_send`

#### Scenario: Paste markers are stripped

- **GIVEN** session `S1` is idle
- **WHEN** an agent runs `session.send` with a text that holds the bracketed paste end marker
- **THEN** the bytes written to the terminal SHALL hold no paste marker besides the one pair that wraps the text

#### Scenario: Bypassed target asks

- **GIVEN** agent control is on, free mode is off, and session `S4` was launched with `permission_preset: bypass`
- **WHEN** an agent runs `session.send session_id=S4 text="clean the repo"`
- **THEN** the dialog SHALL appear before anything is delivered, and the activity entry SHALL have `destructive: true`

#### Scenario: Ordinary target does not ask

- **GIVEN** agent control is on, free mode is off, session `S1` runs with the default preset, and no Claude settings layer sets `permissions.defaultMode` to `auto` or `bypassPermissions`
- **WHEN** an agent runs `session.send session_id=S1 text="hi"` while `S1` is idle
- **THEN** no dialog SHALL appear

#### Scenario: Settings default mode escalates before the first hook

- **GIVEN** agent control is on, free mode is off, the user's `~/.claude/settings.json` holds `{"permissions":{"defaultMode":"auto"}}`, and Claude Code session `S6` was launched with the default preset and no hook has reported its mode yet
- **WHEN** an agent runs `session.send session_id=S6 text="hi"` while `S6` is idle
- **THEN** the dialog SHALL appear before anything is delivered, and the activity entry SHALL have `destructive: true`

#### Scenario: Unparsable settings layer asks

- **GIVEN** agent control is on, free mode is off, `S6` is as above, and its worktree holds `.claude/settings.local.json` with the text `{ not json`
- **WHEN** an agent runs `session.send session_id=S6 text="hi"`
- **THEN** the dialog SHALL appear

#### Scenario: Reported mode wins over the settings

- **GIVEN** the user's settings hold `defaultMode` `auto` and the last hook of Claude Code session `S6` reported `permission_mode` `default`
- **WHEN** an agent runs `session.send session_id=S6 text="hi"` with free mode off
- **THEN** no dialog SHALL appear

#### Scenario: New worktree session ignores the local layer that git does not copy

- **GIVEN** agent control is on, free mode is off, the user's settings hold `{"permissions":{"defaultMode":"auto"}}`, the repository of workspace `W1` holds `.claude/settings.local.json` with `{"permissions":{"defaultMode":"default"}}`, and the agent picked is Claude Code with the default preset
- **WHEN** an agent runs `session.create-worktree workspace=W1 prompt="hi"`
- **THEN** the dialog SHALL appear before the worktree is created, and the activity entry SHALL have `destructive: true`

#### Scenario: Local layer of the repository still counts for a new worktree

- **GIVEN** agent control is on, free mode is off, no user settings file sets `defaultMode`, and the repository of workspace `W1` holds `.claude/settings.local.json` with `{"permissions":{"defaultMode":"bypassPermissions"}}`
- **WHEN** an agent runs `session.create-worktree workspace=W1 prompt="hi"` for Claude Code with the default preset
- **THEN** the dialog SHALL appear

#### Scenario: Claude config directory holds the user layer

- **GIVEN** `CLAUDE_CONFIG_DIR` is set to directory `D`, `D/settings.json` holds `{"permissions":{"defaultMode":"auto"}}`, `~/.claude/settings.json` holds `{"permissions":{"defaultMode":"default"}}`, and Claude Code session `S6` has the default preset and no reported mode
- **WHEN** an agent runs `session.send session_id=S6 text="hi"` with free mode off
- **THEN** the dialog SHALL appear

#### Scenario: Resume request reads the target worktree

- **GIVEN** inactive Claude Code session `S7` with the default preset lives in worktree `T`, `T/.claude/settings.local.json` holds `{"permissions":{"defaultMode":"auto"}}`, and the repository root has no settings file that sets `defaultMode`
- **WHEN** an agent's resume request for `S7` reaches the auto-approval
- **THEN** the request SHALL wait for the user in the gate instead of being approved without it

### Requirement: Resume an inactive session

`session.resume` SHALL take `{"session_id": string, "message"?: string, "placement"?: "focused"|"side"}`. It SHALL revive an existing session that has no live terminal and no open tab, in its own worktree, with the machinery of the gated `request_session_resume` approval, and SHALL open it. A non-blank `message` SHALL reach the revived session as the relayed, advisory-labeled message that gated resume uses, naming the caller session as the requester. For an agent that takes no launch prompt, a non-blank `message` needs a requester thread: from an external caller, or while cross-session messaging is off, it SHALL return `message_unavailable` and SHALL NOT revive the session. An agent that takes a launch prompt receives the message as launch text and has no such limit. A live session SHALL return `session_live` with a hint to use `session.send`. A session whose tab is still open on a dead terminal SHALL return `tab_open` with a hint to close it first. An unknown session SHALL return `unknown_session`. The command SHALL count towards the per-caller rate limit and, when no dialog confirmed the call, towards the global auto budget (`try_acquire_auto`); a call the user confirmed in a dialog uses `try_acquire`. An auto ticket SHALL register the session it starts (`register_session`), so the cap counts live sessions. It SHALL NOT be subject to the worktree cap or the disk check. Its rule is `depends`: it is destructive when the options the revived session is stored with escalate (the same helper as the gate's resume escalation), because the revived agent then runs without prompts and receives the message as its first turn. A target inside its delete grace window SHALL return `pending_delete`.

#### Scenario: Revive with a message

- **GIVEN** agent control is on and session `S5` ended
- **WHEN** an agent runs `nergal ctl session.resume session_id=S5 message="continue with the failing test"`
- **THEN** `S5` SHALL open and resume its conversation, and its first input SHALL be the advisory-labeled relayed message

#### Scenario: Live session

- **GIVEN** `S1` is live
- **WHEN** an agent runs `session.resume session_id=S1`
- **THEN** the error reason SHALL be `session_live`

#### Scenario: Rate limit counts resume

- **GIVEN** the caller made 6 create or resume requests in the last 60 seconds
- **WHEN** it runs `session.resume session_id=S5`
- **THEN** the error reason SHALL be `rate_limited`

### Requirement: Worktree gate commands

The system SHALL provide `worktree.list`, `worktree.approve` and `worktree.deny` for the requests that wait in the worktree gate.

- `worktree.list` (read-only) SHALL return the pending requests with the same fields the gate shows (`id`, `kind`, `requesting_session`, `workspace_id`, `branch_name`, `prompt`, `agent`, `permission_preset`, `startup_command`, `allow_skip_in_cycle`, `resources`).
- `worktree.approve` SHALL take `{"request_id": string, "prompt"?: string, "branch"?: string, "preset"?: string, "agent"?: string}`. It SHALL approve with the same core as the gate button, with the same edits, SHALL open the resulting session, and SHALL return `{session_id, name, workspace_id, kind}`. A request that is not pending SHALL return `unknown_request`. A request whose requester is the caller's own session SHALL return `self_approval` and SHALL NOT run. This is a consistency check, not a security boundary: an agent can file a request from one session and approve it from another, so the dialog is the control. Before it builds, the command SHALL acquire a spawn ticket for the request's kind before it builds: `try_acquire` when the user confirmed the call in the dialog, and `try_acquire_auto` only in free mode, where no human confirmed. A request can reach the gate because the auto cap refused it, so a confirmed approval must not hit the auto cap again; an auto ticket SHALL register the session it starts. The error reasons SHALL be those of `session.create-worktree`: `worktree_limit` for the cap and for low disk, `rate_limited` for the rate window, the in-flight limit and the auto cap. Its rule is `always`. It SHALL respect `agent_spawned_worktrees.enabled` as the gate does.
- `worktree.deny` SHALL take `{"request_id": string}` and deny with the same core as the gate button. The requester SHALL receive the `denied` outcome, worded as denied through ctl by the caller's label and not as denied by the user. A request that is not pending SHALL return `unknown_request`. Its rule is `never`. When the caller is not the requester, the user SHALL get a toast naming the caller and the request (no dialog); the requester denying its own request SHALL stay silent.

#### Scenario: Approve a waiting request

- **GIVEN** agent control is on, free mode is off, and session `A` has a pending request `R1` with `permission_preset: bypass`
- **WHEN** session `B` runs `nergal ctl worktree.approve request_id=R1` and the user clicks "Allow"
- **THEN** the session SHALL be created and opened, the status of `R1` SHALL be `approved`, and the activity entry SHALL have confirmation `confirmed`

#### Scenario: Self approval

- **GIVEN** session `A` has a pending request `R2`
- **WHEN** session `A` runs `worktree.approve request_id=R2` in free mode
- **THEN** the error reason SHALL be `self_approval`, `R2` SHALL still be pending, and no session SHALL be created

#### Scenario: Deny

- **GIVEN** session `A` has a pending request `R3`
- **WHEN** session `B` runs `worktree.deny request_id=R3`
- **THEN** no dialog SHALL appear, the status of `R3` SHALL be `denied`, and `A` SHALL receive the denied outcome

#### Scenario: Request already resolved

- **GIVEN** request `R4` timed out
- **WHEN** an agent runs `worktree.approve request_id=R4`
- **THEN** the error reason SHALL be `unknown_request`

#### Scenario: Listing

- **GIVEN** two pending requests
- **WHEN** an agent runs `worktree.list`
- **THEN** the result SHALL hold both requests with their `resources` block

### Requirement: Layout state and placement commands

The webview SHALL execute these commands through the bridge of FRI-687, so each one needs `frontend_ready` and returns `frontend_unavailable` otherwise. A handler error SHALL be returned with the reason in its name when it has one, `frontend_error` otherwise.

- `layout.get` (read-only) SHALL return `{active_session_id, session_tabs: string[], panes: [{index, kind: "session"|"shell", id, focused}], focus_zone, sidebar: {collapsed}, right_panel: {view, collapsed, active_tab_id}, quake: {open, shells: [{id, label}], active}, zen_open, fullscreen}`.
- `layout.set` SHALL take `{"sidebar"?: "open"|"collapsed", "right_panel"?: "open"|"collapsed", "fullscreen"?: bool}` and SHALL be idempotent: a call that asks for the state already in effect SHALL change nothing.
- `pane.split` SHALL take `{"session_id"?: string}` and open that session (default: the next open session tab not yet in a pane) in a new pane beside the focused one. With no room it SHALL return `no_room` and change nothing. A session that is not an open tab SHALL return `not_open`.
- `pane.close` SHALL take `{"index"?: integer}` (default: the focused pane) and close a session pane. With one pane it SHALL return `last_pane`. A shell pane SHALL return `shell_pane` with a hint to use `pane.close-shell`.
- `pane.close-shell` SHALL take `{"shell_id": string}` and close that shell pane and dispose its shell. Its rule is `always`.
- `pane.focus` SHALL take exactly one of `{"index": integer}`, `{"direction": "left"|"right"}` or `{"session_id": string}`. An unknown target SHALL return `no_such_pane`.
- `pane.open-shell` SHALL open a new shell pane and return its `shell_id`. With no room it SHALL return `no_room`.
- `panel.open` SHALL take `{"view": "plan"|"file"|"diff"|"spec"|"git"|"browser"|"obsidiannote"|"linear"|"crosssession"}` and open that right-panel view for the active session. It SHALL NOT toggle: opening an open view keeps it open. It SHALL expand a collapsed right panel and SHALL NOT move the keyboard focus of the window. Another value, `agentactivity` included (FRI-687 keeps that view for the human), SHALL return `unknown_view`. It SHALL NOT apply the missing-configuration guards of the matching shortcut (no Linear key, cross-session off): the view shows its own empty state.
- `panel.close` SHALL close the standalone view of the right panel.
- `tab.list` (read-only) SHALL return the right-panel document tabs of the active session (`id`, `type`, `label`, `pinned`, `dirty`, `active`) and the count of reopenable closed tabs.
- `tab.open` SHALL take `{"type": "file"|"diff"|"transcript", "path"?: string, "session_id"?: string}` and open a document tab of the active session. `file` and `diff` SHALL need `path`, `transcript` SHALL need `session_id`, otherwise `invalid_args`. A relative `path` SHALL resolve against the working directory of the target session, never against the daemon.
- `tab.close` SHALL take `{"tab_id"?: string, "discard"?: bool}` (default: the active tab). A dirty tab SHALL return `tab_dirty` unless `discard` is `true`. It is destructive when `discard` is `true`. A pinned Obsidian note SHALL return `tab_pinned` and stay open. The handler SHALL report these outcomes from a dedicated discard action, because the interactive close action returns nothing.
- `tab.reopen` SHALL reopen the most recently closed document tab, or return `nothing_to_reopen`.
- `tab.focus` SHALL take exactly one of `{"tab_id": string}` or `{"direction": "next"|"prev"}`.
- `quake.set` SHALL take `{"open": bool}` for the active session and create the first ad hoc shell when it opens an empty quake terminal. `quake.shell-new` SHALL add a shell and return its id. `quake.shell-focus` SHALL take `{"shell_id"?: string, "direction"?: "next"|"prev"}`. `quake.shell-close` SHALL take `{"shell_id"?: string}` (default: the active shell), kill it and return `no_such_shell` for an unknown id. Its rule is `always`.
- `zen.set` SHALL take `{"open": bool}`. Opening SHALL do what the "Expand active panel to Zen" action does for the active panel and SHALL return `not_available` when the active panel has no Zen target. Closing SHALL close Zen.
- `settings.open` SHALL take `{"section"?: "paths"|"agents"|"editor"|"appearance"|"notifications"|"keymap"|"mcp"|"scratchpad"|"obsidian"|"linear"|"about"|"getting-started"}` and open Settings on that section (default: the section last shown). `settings.close` SHALL close Settings. Another section SHALL return `invalid_args`.
- `palette.set` SHALL take `{"open": bool}`.

Fullscreen and reading mode have no command of their own: `layout.set` carries fullscreen, and the `settings.set` keys `reading_mode_terminal`, `reading_mode_markdown` and `reading_mode_full_width_tables` of FRI-687 carry reading mode.

#### Scenario: Layout snapshot

- **GIVEN** two panes (sessions `A` and `B`, `B` focused), the Git view open and the quake terminal closed
- **WHEN** an agent runs `nergal ctl layout.get --json`
- **THEN** the result SHALL list two panes with `B` focused, `right_panel.view` SHALL be `git`, and `quake.open` SHALL be `false`

#### Scenario: Idempotent layout set

- **GIVEN** the sidebar is collapsed
- **WHEN** an agent runs `layout.set sidebar=collapsed`
- **THEN** the sidebar SHALL stay collapsed

#### Scenario: Sidebar opens

- **GIVEN** the sidebar is collapsed
- **WHEN** an agent runs `layout.set sidebar=open`
- **THEN** the sidebar SHALL be open and `layout.get` SHALL report `sidebar.collapsed: false`

#### Scenario: Split needs room

- **GIVEN** the window fits only one pane
- **WHEN** an agent runs `pane.split session_id=B`
- **THEN** the error reason SHALL be `no_room` and the layout SHALL NOT change

#### Scenario: Close refuses a shell pane

- **GIVEN** the focused pane is a shell pane
- **WHEN** an agent runs `pane.close`
- **THEN** the error reason SHALL be `shell_pane`

#### Scenario: Close a shell pane asks

- **GIVEN** agent control is on, free mode is off, and a shell pane `sh1` is open
- **WHEN** an agent runs `pane.close-shell shell_id=sh1`
- **THEN** the dialog SHALL appear and the shell SHALL keep running until "Allow"

#### Scenario: Focus a pane by direction

- **GIVEN** two panes with the right one focused
- **WHEN** an agent runs `pane.focus direction=left`
- **THEN** the left pane SHALL be focused

#### Scenario: Panel open does not toggle

- **GIVEN** the Git view is open
- **WHEN** an agent runs `panel.open view=git`
- **THEN** the Git view SHALL stay open

#### Scenario: Panel open expands a collapsed panel

- **GIVEN** the right panel is collapsed
- **WHEN** an agent runs `panel.open view=diff`
- **THEN** the right panel SHALL be expanded and show the Diff view

#### Scenario: Unknown view

- **WHEN** an agent runs `panel.open view=clickup`
- **THEN** the error reason SHALL be `unknown_view`

#### Scenario: Dirty tab is protected

- **GIVEN** the active tab is a file tab with unsaved edits
- **WHEN** an agent runs `tab.close` in free mode
- **THEN** the error reason SHALL be `tab_dirty` and the tab SHALL stay open

#### Scenario: Discarding a dirty tab asks

- **GIVEN** agent control is on, free mode is off, and the active file tab is dirty
- **WHEN** an agent runs `tab.close discard=true`
- **THEN** the dialog SHALL appear before the tab closes

#### Scenario: Open and reopen a tab

- **WHEN** an agent runs `tab.open type=file path=docs/design.md`, then `tab.close`, then `tab.reopen`
- **THEN** the tab SHALL be open again after the third call

#### Scenario: Quake shell lifecycle

- **GIVEN** the quake terminal is closed and the session has no shell
- **WHEN** an agent runs `quake.set open=true`
- **THEN** the quake terminal SHALL open with one ad hoc shell, and `layout.get` SHALL list it

#### Scenario: Closing a quake shell asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `quake.shell-close`
- **THEN** the dialog SHALL appear before the shell is killed

#### Scenario: Zen without a target

- **GIVEN** the active panel is the Plan view
- **WHEN** an agent runs `zen.set open=true`
- **THEN** the error reason SHALL be `not_available`

#### Scenario: Settings opens on a section

- **WHEN** an agent runs `settings.open section=mcp`
- **THEN** Settings SHALL be open on the MCP section
- **AND** Settings SHALL open without taking the keyboard (no initial focus), like `ui.action id=open-settings`, while the user's own shortcut keeps the focus

#### Scenario: Settings opens on Getting started

- **WHEN** an agent runs `settings.open section=getting-started`
- **THEN** Settings SHALL be open on `Getting started`, without taking the keyboard

#### Scenario: Unknown Settings section

- **WHEN** an agent runs `settings.open section=clickup`
- **THEN** the error reason SHALL be `invalid_args`

#### Scenario: Palette

- **WHEN** an agent runs `palette.set open=true` and then `palette.set open=false`
- **THEN** the command palette SHALL open and then close

#### Scenario: Window not ready

- **GIVEN** the webview is not ready
- **WHEN** an agent runs `pane.focus direction=left`
- **THEN** the error reason SHALL be `frontend_unavailable`

### Requirement: Run any shortcut action by id

`ui.actions` (read-only) SHALL list every shortcut action id with its label, its class (`view`, `session`, `zone`, `dialog`, `editor` or `excluded`), whether it is destructive (`always`, `never` or `depends` with a reason) and, for an excluded action, the reason and the command that replaces it.

`ui.action` SHALL take `{"id": string, "session_id"?: string, "zone"?: "terminal"|"panel"|"sidebar"}`. It SHALL run the same handler the keyboard runs for that id, in the webview. When `session_id` is set it SHALL equal the active session; otherwise the call SHALL return `not_active` with the hint to run `session.open` first. `ui.action` SHALL never change the active session, because a switch re-runs the focus effects of the workspace and would redirect the keystrokes of the user. When `zone` is set, the system SHALL set the focus zone before the handler runs, so a zone-dependent action (`next-tab`, `prev-tab`, `close-tab`, `reopen-tab`, `toggle-reading-mode`) is deterministic. `next-tab` and `prev-tab` switch the session outside the panel zone, so without `zone=panel` they SHALL return `zone_required` and change nothing. A handler that runs for an agent SHALL skip every step that moves the DOM focus or revives a closed session. An id that is not a shortcut action SHALL return `unknown_action`. An id classified `excluded` SHALL return `not_agent_facing` with the replacing command in the hint, and `open-clickup` SHALL return `frozen`. The handler SHALL run without moving the DOM focus where the action allows it, and SHALL restore the previous focus zone after it runs. The result SHALL be `{id, ran, effect}`: `effect` is `true` when state changed, and `false` with a `reason` when the action had nothing to do (`toggle-ports` with no open port, `close-pane` with one pane).

The classification SHALL live in one table in the backend, with one row per shortcut id. A test SHALL read the shortcut ids from `src/stores/shortcuts.ts` and SHALL fail when an id has no row or a row has no id. The table SHALL mark `close-session`, `close-pane`, `save-file`, `revise-or-resolve`, `ship-session`, `push-session`, `complete-merge` and `clear-completed-tasks` as `always` destructive, and `close-tab` as destructive unless `zone` is `panel`. The actions `leader`, `focus-left`, `focus-right`, `focus-terminal`, `focus-panel`, `nav-up`, `nav-down`, `terminal-find`, `browser-focus-url`, `open-agent-activity` and `command-palette` SHALL be `excluded`, and so SHALL the actions whose purpose is to switch a pane or move the focus, each pointing to its command: `focus-pane-left` and `focus-pane-right` (`pane.focus`), `open-tab-in-pane` (`pane.split`), `open-shell-pane` (`pane.open-shell`), `toggle-quake` (`quake.set`) and `project-1` to `project-9` (focus moves to the sidebar). `open-clickup` is frozen and SHALL NOT be runnable. Every other action SHALL be `never` destructive.

`ship-session` only opens the Ship dialog in the window; it is classified destructive because the human flow it starts ships a branch.

#### Scenario: Open the Git view by id

- **GIVEN** agent control is on
- **WHEN** an agent runs `nergal ctl ui.action id=open-git`
- **THEN** the Git view SHALL open, and the result SHALL be `{id: "open-git", ran: true}`

#### Scenario: Ship asks with free mode off

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `ui.action id=ship-session`
- **THEN** the dialog SHALL appear and the Ship dialog SHALL NOT open before "Allow"

#### Scenario: Ship in free mode

- **GIVEN** agent control is on and free mode is on
- **WHEN** an agent runs `ui.action id=ship-session` while a session is active
- **THEN** no dialog SHALL appear and the Ship flow SHALL start for the active session

#### Scenario: Target the active session

- **GIVEN** session `A` is active
- **WHEN** an agent runs `ui.action id=open-diff session_id=A`
- **THEN** the Diff view of `A` SHALL open

#### Scenario: Zone makes a tab action deterministic

- **GIVEN** the focus zone is `terminal` and the right panel holds two tabs
- **WHEN** an agent runs `ui.action id=next-tab zone=panel`
- **THEN** the next right-panel tab SHALL become active

#### Scenario: Closing a session tab asks unless the zone is the panel

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `ui.action id=close-tab` and then `ui.action id=close-tab zone=panel`
- **THEN** the first call SHALL raise the dialog and the second SHALL NOT

#### Scenario: A tab cycle outside the panel is refused

- **WHEN** an agent runs `ui.action id=next-tab` without `zone=panel`
- **THEN** the error reason SHALL be `zone_required` and the active session SHALL NOT change

#### Scenario: Excluded action

- **WHEN** an agent runs `ui.action id=nav-down`
- **THEN** the error reason SHALL be `not_agent_facing`

#### Scenario: Palette action points to its command

- **WHEN** an agent runs `ui.action id=command-palette`
- **THEN** the error reason SHALL be `not_agent_facing` and the hint SHALL name `palette.set`

#### Scenario: Unknown id

- **WHEN** an agent runs `ui.action id=teleport`
- **THEN** the error reason SHALL be `unknown_action`

#### Scenario: Classification table is complete

- **GIVEN** the shortcut ids of `src/stores/shortcuts.ts`
- **WHEN** the test suite runs
- **THEN** every id SHALL have exactly one row in the classification table and the table SHALL hold no other id

#### Scenario: Listing

- **WHEN** an agent runs `ui.actions`
- **THEN** the result SHALL hold one entry per shortcut id, and the entry of `push-session` SHALL say `always`

### Requirement: Destructive rules of the session and layout commands

In addition to the rules of the first command set, the rules of these commands SHALL be: `always` for `workspace.init-git` (it turns any directory into a repository), `workspace.delete`, `session.delete`, `worktree.approve`, `pane.close-shell` and `quake.shell-close`; `depends` for `workspace.set-openspec-dir` and `workspace.set-plans-dir` (a non-blank `dir`), `workspace.set-env-shells` and `session.set-env-shells` (an entry with a non-blank `command`), `session.create` (an escalation input as in `session.create-worktree`, an env shell entry with a non-blank `command`, or a preset that escalates for the agent that will run the session, as `session.send` decides it, in a precheck), `session.send` (the target escalates, decided in a precheck), `session.resume` (the stored options escalate, same helper), `tab.close` (`discard` is `true`) and `ui.action` (the table of "Run any shortcut action by id"); `never` for every other new command. A flat `permission_preset`, `startup_command` or `allow_skip_in_cycle` argument SHALL count as the same input in `launch_options`. A new command SHALL declare its rule in the registry in the change that adds it.

#### Scenario: Flat spelling of an escalation input

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `session.create workspace_id=W1 name=x permission_preset=bypass`
- **THEN** the dialog SHALL appear

#### Scenario: Never rule does not ask

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `session.rename session_id=S1 name=docs`
- **THEN** no dialog SHALL appear

#### Scenario: Free mode skips the dialogs of the new commands

- **GIVEN** agent control is on and free mode is on
- **WHEN** an agent runs `workspace.delete workspace_id=W1`
- **THEN** no dialog SHALL appear and the activity entry SHALL have confirmation `free_mode`

### Requirement: Prompts and commands are cut in the activity log

The activity log SHALL cut the arguments `text`, `message` and `prompt` to 80 characters, SHALL show each `env_shells` and `suggestions` entry as its label and the first 40 characters of its command, and SHALL show `ordered_ids` as a count. It SHALL NOT store the full text of a prompt sent to a session.

#### Scenario: Long prompt is cut

- **WHEN** an agent runs `session.send session_id=S1 text=<a 500 character text>`
- **THEN** the `args_summary` of the entry SHALL hold at most 80 characters of the text

#### Scenario: Env shell command is cut

- **WHEN** an agent runs `session.create` with an env shell whose command has 200 characters
- **THEN** the `args_summary` SHALL hold the label and at most 40 characters of the command

### Requirement: Skill for agents

Nergal SHALL keep one skill file for agents in the repository (`src-tauri/resources/agent-skill/nergal/SKILL.md`) and compile it into the binary. The skill SHALL tell an agent to prefer the MCP tools `ctl` and `ctl_help` when the `nergal` MCP server is present and to use `nergal ctl` from the shell otherwise. It SHALL say that inside Codex's sandbox the shell CLI cannot reach Nergal, so Codex uses the MCP tool, and that Claude Code's optional sandbox may block unix sockets too, in which case the MCP tool applies. The skill SHALL also tell an agent when to use agent control, to read `nergal ctl help --json` as the source of truth, the two switches, the exit codes, how identity works, the confirmation behavior (a dialog closes after 90 seconds; `--timeout` only sets how long the CLI waits for an answer) and `--timeout`, and SHALL carry examples for "create a worktree session and tell it to do Y", "change the theme", "send a prompt to a session", "open a view" and "approve a worktree request". It SHALL NOT copy the command list.

When agent control turns on, by any path, Nergal SHALL write the same skill into both user skills directories, the one of Claude Code and the one of Codex (`.agents/skills` under the home directory), and when it turns off SHALL remove it from both. Each directory SHALL be handled on its own: a failure in one SHALL NOT stop the other. The Claude Code directory SHALL follow the `CLAUDE_CONFIG_DIR` override that Nergal already honors when it reads Claude Code state, and removal SHALL also remove the empty `nergal` folder it leaves behind. The written file SHALL begin with YAML frontmatter that states `name` and `description` (both agents require them) and SHALL carry a marker comment on the line after the frontmatter that says Nergal manages it. Removal SHALL delete only a file that carries the marker and SHALL leave any other file in that directory alone. A write SHALL be idempotent and atomic. At startup Nergal SHALL reconcile: install when agent control is on and the file is absent or differs, remove when it is off and a marked file exists. A failure SHALL be logged and SHALL NOT fail the switch change; the `agent-control.set` result SHALL carry `skill` with the values `installed`, `removed`, `unchanged` or `failed` for each agent (`claude` and `codex`). A file without the marker SHALL NOT be overwritten and SHALL return `skill: "failed"` with a note.

#### Scenario: Install on enable

- **GIVEN** agent control is off and neither skills directory has a `nergal` skill
- **WHEN** the user turns agent control on in Settings
- **THEN** the skill file SHALL exist in both directories, begin with frontmatter holding `name` and `description`, and carry the marker comment

#### Scenario: Codex gets the skill too

- **GIVEN** agent control is off
- **WHEN** the user turns agent control on
- **THEN** a Codex session launched afterwards SHALL find the `nergal` skill in Codex's user skills directory, and Claude Code SHALL find it in its own

#### Scenario: One directory fails

- **GIVEN** Codex's skills directory cannot be created and Claude Code's can
- **WHEN** agent control turns on
- **THEN** `skill.claude` SHALL be `installed` and `skill.codex` SHALL be `failed`

#### Scenario: Install on enable through ctl

- **GIVEN** agent control is off
- **WHEN** an agent runs `agent-control.set enabled=true` and the user clicks "Allow"
- **THEN** the result SHALL hold `skill.claude` and `skill.codex` as `installed`

#### Scenario: Remove on disable

- **GIVEN** agent control is on and the skill is installed
- **WHEN** the user turns agent control off
- **THEN** the skill file SHALL be gone from both directories

#### Scenario: A file the user wrote is kept

- **GIVEN** the skills directory holds a `nergal` skill file without the marker
- **WHEN** agent control turns off, and again when it turns on
- **THEN** the file SHALL be unchanged both times

#### Scenario: Startup reconcile

- **GIVEN** the skill file is missing and agent control is on in the config
- **WHEN** the app starts
- **THEN** the skill file SHALL be written

#### Scenario: Startup removes a stale skill

- **GIVEN** a marked skill file exists and agent control is off in the config
- **WHEN** the app starts
- **THEN** the file SHALL be removed

#### Scenario: Config dir override

- **GIVEN** `CLAUDE_CONFIG_DIR` points to another directory
- **WHEN** agent control turns on
- **THEN** the skill SHALL be written under that directory, and removing it SHALL leave no empty `nergal` folder

#### Scenario: Unwritable directory

- **GIVEN** the skills directory cannot be created
- **WHEN** agent control turns on
- **THEN** the switch SHALL turn on, a warning SHALL be logged, and the result of `agent-control.set` SHALL hold `failed` for that directory while the other directory is still written

#### Scenario: Skill text is current

- **WHEN** the test suite runs
- **THEN** the embedded text SHALL name `nergal ctl help --json`, SHALL name exit codes 0 to 4, SHALL name the MCP tools `ctl` and `ctl_help`, SHALL state that the shell CLI cannot reach Nergal inside Codex's sandbox, and SHALL hold no absolute home path

### Requirement: Dialogs show what the call approves

A destructive call SHALL show the user what it acts on in readable words, not only the raw arguments. A precheck SHALL return `details`, a list of labeled lines that the confirmation dialog shows before the arguments (the `ConfirmPrompt`, the `ctl:confirm` payload and `confirmBody` of the frontend SHALL carry and render them). Every detail value comes from the database or from another agent, so the system SHALL escape control and bidi characters in it (the same escaping as `confirm_args`) and cut it, so a session named with a line break cannot forge another line, with free text cut and the escalation fields first (the direction of the FRI-687 review fixes). A call marked destructive by a precheck SHALL show that precheck's reason in the dialog sentence. The details SHALL be: for `worktree.approve`, the requester label, the kind, the preset, the agent, the branch, the `startup_command`, `allow_skip_in_cycle` and the prompt, each showing the value the approval will use and, beside an override of the approver, the value that was requested; for `session.delete` and `workspace.delete`, the name, branch, worktree path, whether the terminal is live and, for a workspace, the session count; for `session.send`, the target name, whether it escalates and the whole text; for `session.resume`, the target name, its stored preset and the whole message; for `session.create`, the name, the agent, the escalation inputs, the whole prompt and every env shell command; for a destructive `ui.action`, the session it acts on. Text an agent sends, and every value that runs as code (`startup_command`, env shell commands, the request prompt), SHALL be shown whole, escaped with the strict escape, in a scrollable block, and never cut; a value that runs as code and is longer than 300 characters is refused before the dialog, and a text longer than 16000 characters is refused with `invalid_args`.

#### Scenario: Approve shows the override

- **GIVEN** request `R1` asks for preset `default`
- **WHEN** an agent runs `worktree.approve request_id=R1 preset=bypass`
- **THEN** the dialog SHALL list the preset as `bypass (requested: default)`

#### Scenario: Approve shows the escalation

- **GIVEN** free mode is off and request `R1` asks for preset `bypass` with a `startup_command`
- **WHEN** an agent runs `worktree.approve request_id=R1`
- **THEN** the dialog SHALL list the requester, the preset `bypass` and the `startup_command` before any JSON argument

#### Scenario: Delete shows names, not ids

- **WHEN** an agent runs `session.delete session_id=S2`
- **THEN** the dialog SHALL show the session name, its branch and whether its terminal is live

#### Scenario: A forged name cannot fake a line

- **GIVEN** a session is named `x` followed by a line break and `Preset: default`
- **WHEN** an agent runs `session.delete` on it
- **THEN** the dialog SHALL show the name with the line break escaped, on one line

#### Scenario: Forced destructive call shows the precheck reason

- **GIVEN** `session.send` targets a session launched with preset `bypass`
- **WHEN** the call asks for confirmation
- **THEN** the dialog sentence SHALL say the target runs without approval prompts

#### Scenario: A command-like text asks even for an ordinary target

- **GIVEN** free mode is off and the target runs with preset `default`
- **WHEN** an agent runs `session.send` with `text="!rm -rf build"`, `session.resume` with a `message` starting with `/`, or `session.create` with a `prompt` starting with `#`
- **THEN** the call SHALL be destructive and the dialog sentence SHALL say the text runs as a command in the target agent; with free mode on there SHALL be no dialog

#### Scenario: The dialog shows the whole text

- **WHEN** a destructive `session.send`, `session.resume` or `session.create` carries a text of 5000 characters
- **THEN** the dialog SHALL list the whole text, escaped, in a scrollable block (`block: true` on the detail line) and SHALL NOT cut it; the text SHALL be at most 16000 characters (`invalid_args` above)

#### Scenario: Session lines carry the id

- **WHEN** a dialog shows a session
- **THEN** its `Session` line SHALL read `<name> (<id>)`

#### Scenario: Control bytes cannot hide the command prefix

- **GIVEN** free mode is off and the target runs with preset `default`
- **WHEN** an agent runs `session.send` with a text whose first printable character after sanitizing is `!`, behind control bytes that the sanitizer removes
- **THEN** the call SHALL be destructive, because the prefix is judged on the text as it is pasted

#### Scenario: Code that runs is never cut

- **WHEN** an agent runs `workspace.set-env-shells` with a command of 280 characters
- **THEN** the dialog arguments SHALL show all 280 characters, and a command of 301 characters SHALL return `invalid_args` before any dialog

#### Scenario: A destructive shortcut is pinned to the session the dialog named

- **WHEN** an agent runs `ui.action id=push-session` without `session_id`
- **THEN** the dialog SHALL name the active session at call time by name and id, and the window SHALL run the action only while that session is still the active one, else return `not_active`

#### Scenario: A busy target is refused before the dialog

- **WHEN** an agent runs `session.send` to a target that is not ready
- **THEN** the call SHALL return `not_ready` and no dialog SHALL open

### Requirement: An agent cannot hand the next keystroke of the user to an approval surface

`focus-worktree-gate` SHALL be `excluded` (replaced by `worktree.list` and `worktree.approve`). `palette.set open=true` SHALL open the command palette unarmed: its input SHALL NOT take focus, `Enter` SHALL NOT run an action, and the palette shortcut or a click on the input SHALL arm it and move the keyboard focus to its input. While unarmed, the arrow keys and `Enter` typed where the focus is SHALL NOT move or run anything in the palette, and `Escape` SHALL close the palette without reaching the terminal. A new worktree request SHALL show and highlight the gate without moving the keyboard focus; the user enters it with the `focus-worktree-gate` shortcut or a click. When the queue empties, focus SHALL return to the terminal only if the gate held it.

#### Scenario: Focus shortcut of the gate is not agent-facing

- **WHEN** an agent runs `ui.action id=focus-worktree-gate`
- **THEN** the call SHALL return `not_agent_facing` and the window SHALL not be called

#### Scenario: Palette opened by an agent ignores Enter

- **WHEN** an agent runs `palette.set open=true` and the user presses `Enter`
- **THEN** no action SHALL run and the palette SHALL stay open until the user arms or closes it

#### Scenario: Escape closes an unarmed palette without reaching the agent

- **GIVEN** an agent ran `palette.set open=true` while the keyboard focus is in a session terminal
- **WHEN** the user presses `Escape`
- **THEN** the palette SHALL close and the terminal SHALL receive no input

#### Scenario: Arming the palette moves the focus to its input

- **GIVEN** an agent ran `palette.set open=true` while the keyboard focus is in a session terminal
- **WHEN** the user presses the palette shortcut and then types `the`
- **THEN** the palette input SHALL read `the` and the terminal SHALL receive no input

#### Scenario: A new request does not take the keyboard

- **GIVEN** the user is typing in the terminal
- **WHEN** a worktree request arrives
- **THEN** the gate SHALL appear with an attention border and the keyboard focus SHALL stay in the terminal

### Requirement: Creating commands share one escalation rule

`session.create-worktree`, the auto-approval of `create_worktree_session` and `request_session_resume`, and the relaunch of a revived session SHALL decide with `session_escalates` on the resolved agent (the agent of the request, else the project default): `codex` with `accept-edits` and `claude-code` with `auto` escalate like `bypass`. A prompt that starts with `!`, `/` or `#` after sanitizing SHALL force a dialog (`session.create-worktree`) or the gate (auto-approval), shown whole, at most 16000 characters.

#### Scenario: Codex accept-edits asks in session.create-worktree

- **WHEN** an agent runs `session.create-worktree agent=codex permission_preset=accept-edits prompt="go"` with free mode off
- **THEN** a dialog SHALL open; with `agent` omitted the project default decides

#### Scenario: Auto-approval skips escalating requests

- **WHEN** `create_worktree_session` asks for `codex` with `accept-edits`, or for a prompt `/clear`, with agent control on and free mode off
- **THEN** the request SHALL wait in the gate and SHALL NOT be approved without the user

### Requirement: Switches are read again after the precheck

`execute` SHALL read `agent_control` again after the precheck and SHALL recompute whether the call is destructive and needs a dialog, so a user who turns free mode off while the precheck waits on the window is still asked. The permission mode a session reported SHALL be recorded only from top-level hook events, not from subagent events. The activity log SHALL keep `session.send`, `session.create`, `session.create-worktree`, `session.resume` and `worktree.auto-approve` at the evidence rank, so cheap writes cannot prune them.

#### Scenario: Free mode turned off during the precheck

- **GIVEN** free mode is on when a destructive call arrives and the user turns it off while the precheck runs
- **WHEN** the precheck ends
- **THEN** the dialog SHALL open

### Requirement: A delivered prompt holds the target until its turn starts

After a wake paste, the system SHALL record a hold on the live terminal: the owner and the `turns_started` value at the time of the paste, plus a 5 second deadline. The hold SHALL be set before the submit and by a method of `SessionDelivery` that every wake caller uses through one shared helper (`session.send`, the cross-session idle drain, the rename delivery and the outcome notes), so a fake delivery in a test exercises it. `ready_for_wake` SHALL return not-ready while a hold is set, the turn count has not passed the recorded value and the deadline has not passed. `begin_turn` (the `UserPromptSubmit` path), an owner change and the end of the terminal (`release_notes`) SHALL clear it. This changes the behavior of the existing drain: a second wake between the paste and the turn start now waits. The drain SHALL keep reserving its turn for note clearing as before.

#### Scenario: Two sends in a row

- **GIVEN** an idle agent and a first `session.send` that returned `delivered`
- **WHEN** a second `session.send` arrives before the agent reports the turn start
- **THEN** the second SHALL return `not_ready` with the reason `in_flight`

#### Scenario: The hold ends with the turn

- **GIVEN** a hold is set and the agent then reports the start of its turn and goes idle
- **WHEN** a second `session.send` arrives
- **THEN** it SHALL be delivered

#### Scenario: The hold expires

- **GIVEN** a hold is set and the agent never reports a turn start
- **WHEN** 5 seconds pass and a `session.send` arrives
- **THEN** it SHALL be delivered

#### Scenario: Drain waits for the hold

- **GIVEN** a cross-session note is queued and a `session.send` was just delivered
- **WHEN** the idle drain runs before the turn starts
- **THEN** it SHALL deliver nothing until the hold ends

### Requirement: Sessions inside a delete grace window are not targets

While a session or a workspace is inside its delete grace window, the backend SHALL ask the webview which ids are pending and SHALL return `pending_delete` for `session.send`, `session.open`, `session.resume`, `ui.action` with that `session_id`, `pane.split` with a `session_id` and `workspace.create` of that path. A workspace inside its grace window SHALL make every one of its sessions pending too (`ui.pending-deletes` lists them), and a workspace sent to the window by the backend (`ui.workspace-upsert`) SHALL carry the same runtime fields as `get_workspaces` and SHALL NOT show a workspace or a session that is inside its grace window. Without a ready webview there is no window and so no grace window; the check SHALL pass and the command SHALL continue (the commands that need the window, such as `session.delete`, still return `frontend_unavailable`). The delete handlers SHALL verify that the id is present in the window and SHALL return `pending_delete` when the id is already in the grace window, and `not_in_window` (with the hint to reload the window) when the id exists in the database but the window does not list it (a session created with `shown: false`); neither answers `scheduled: true`.

#### Scenario: Send to a session being deleted

- **GIVEN** `session.delete` scheduled `S2` and its Undo window is open
- **WHEN** an agent runs `session.send session_id=S2`
- **THEN** the error reason SHALL be `pending_delete` and nothing SHALL be pasted

#### Scenario: Other targets of a session being deleted

- **GIVEN** session `S2` is inside its delete grace window
- **WHEN** an agent runs `session.open session_id=S2`, `pane.split session_id=S2` or `ui.action id=open-git session_id=S2`
- **THEN** each error reason SHALL be `pending_delete` and the window SHALL NOT be called

#### Scenario: A workspace in its window takes its sessions with it

- **GIVEN** workspace `W1` is inside its delete grace window and `S2` belongs to it
- **WHEN** an agent runs `session.send session_id=S2 text=hi`
- **THEN** the error reason SHALL be `pending_delete` and nothing SHALL be pasted

#### Scenario: Double delete

- **GIVEN** `S2` is already inside its grace window
- **WHEN** an agent runs `session.delete session_id=S2` again
- **THEN** the result SHALL be `pending_delete` and no second window SHALL start

#### Scenario: Session not listed by the window

- **GIVEN** session `S9` exists in the database and the window does not list it
- **WHEN** an agent runs `session.delete session_id=S9`
- **THEN** the error reason SHALL be `not_in_window` and nothing SHALL be scheduled

### Requirement: Layout state is exact after a call

`layout.set` SHALL drive the real panel controls and not the size mirrors. `Workspace` SHALL apply a `sidebar` or `right_panel` request by calling `collapse()` or `expand()` on the panel reference, after checking `isCollapsed()`, through one helper that does not touch the focus (it SHALL NOT call `handleToggleRight`, which moves focus to the panel or the terminal). Applying a sidebar request SHALL clear the automatic preset collapse flag, as the sidebar toggle does. The collapsed flags SHALL stay derived from the panel size (`onResize`), `layout.get` SHALL read them, and `layout.set` SHALL answer after the flag shows the requested state or after 500 milliseconds, with `applied: false` in that case. A `fullscreen` request SHALL write the existing fullscreen atom, which is the control itself. Two calls in the same tick SHALL be idempotent because each checks `isCollapsed()` before it acts. A handler that opens a view for an agent SHALL NOT move the DOM focus, and `ui.action` with `zone` SHALL restore the previous focus zone after the handler ends.

#### Scenario: Two layout calls in a row

- **WHEN** an agent runs `layout.set sidebar=collapsed` twice without waiting
- **THEN** the sidebar SHALL be collapsed and `layout.get` SHALL report `collapsed`

#### Scenario: Focus zone is restored

- **GIVEN** the user types in the terminal zone
- **WHEN** an agent runs `ui.action id=next-tab zone=panel`
- **THEN** after the action the focus zone SHALL be `terminal` again, and Ctrl+W of the user SHALL act on the terminal zone

#### Scenario: Other session is refused

- **GIVEN** session `A` is active
- **WHEN** an agent runs `ui.action id=open-diff session_id=B`
- **THEN** the error reason SHALL be `not_active`, the hint SHALL name `session.open`, and `A` SHALL stay active

#### Scenario: Panel request uses the real control

- **GIVEN** the right panel is open
- **WHEN** an agent runs `layout.set right_panel=collapsed`
- **THEN** the panel SHALL collapse through the panel reference without moving the focus, and `layout.get` SHALL report `collapsed`

### Requirement: Unique ids for sessions created in a burst

`session.create` SHALL build its ids and worktree slug from a stamp that is unique within the process (the build stamp of the worktree gate), and SHALL remove the worktree it built when the database insert fails.

#### Scenario: Two creates in the same second

- **WHEN** two `session.create` calls for one workspace run within one second
- **THEN** two sessions SHALL exist with different ids and different worktree paths

#### Scenario: Insert failure leaves no worktree

- **GIVEN** the database insert of a new session fails
- **WHEN** `session.create` ends
- **THEN** the worktree it built SHALL be removed

#### Scenario: Approve obeys the spawn guard

- **GIVEN** the worktree cap is reached and request `R1` waits at the gate
- **WHEN** an agent runs `worktree.approve request_id=R1` and the user clicks "Allow"
- **THEN** the error reason SHALL be `worktree_limit` and no worktree SHALL be built

#### Scenario: Resume of an escalating session asks

- **GIVEN** free mode is off and the stored options of session `S5` hold preset `bypass`
- **WHEN** an agent runs `session.resume session_id=S5` with no message
- **THEN** the dialog SHALL appear and show the stored preset

#### Scenario: Message needs a session requester

- **WHEN** an external caller runs `session.resume session_id=S5 message="go"`
- **THEN** the error reason SHALL be `message_unavailable` and the session SHALL stay dormant

#### Scenario: Codex preset target asks

- **GIVEN** free mode is off and the target session runs under a Codex preset launched with approval set to never
- **WHEN** an agent runs `session.send` to it
- **THEN** the dialog SHALL appear

#### Scenario: Relative workspace path

- **WHEN** an agent runs `workspace.create path=.`
- **THEN** the error reason SHALL be `path_not_absolute` and no workspace SHALL be created

#### Scenario: Stored path was not canonical

- **GIVEN** a workspace stored before this change as `/work/api/`
- **WHEN** an agent runs `workspace.create path=/work/api`
- **THEN** the result SHALL be that workspace with `created: false`

#### Scenario: Equivalent paths are one workspace

- **GIVEN** workspace `W1` exists for `/work/api`
- **WHEN** an agent runs `workspace.create` with `/work/api/` or with a symlink to it
- **THEN** the result SHALL be `W1` with `created: false`

#### Scenario: Search over the length limit

- **WHEN** an agent runs `session.search-output` with a query of 300 characters
- **THEN** the error reason SHALL be `query_too_long`

#### Scenario: Search groups by row

- **GIVEN** a terminal row holds the word `error` three times
- **WHEN** an agent searches `error`
- **THEN** the result SHALL hold one match for that row, with the whole line as `text`

#### Scenario: Discard is reported

- **GIVEN** a dirty tab and a pinned note tab
- **WHEN** an agent runs `tab.close` on each without `discard`
- **THEN** the results SHALL be `tab_dirty` and `tab_pinned`, and with `discard=true` the dirty tab SHALL close

#### Scenario: Action with no effect

- **GIVEN** no port is open
- **WHEN** an agent runs `ui.action id=toggle-ports`
- **THEN** the result SHALL hold `ran: true` and `effect: false` with a reason

#### Scenario: Frozen action

- **WHEN** an agent runs `ui.action id=open-clickup`
- **THEN** the error reason SHALL be `frozen`

#### Scenario: Default agent is a registered agent

- **WHEN** an agent runs `settings.set key=default_agent value=Claude-Code`
- **THEN** the call SHALL return `invalid_args` and the stored value SHALL NOT change

#### Scenario: The agent the dialog named is the agent that launches

- **GIVEN** `default_agent` is `codex` and an agent runs `session.create-worktree permission_preset=accept-edits` without `agent`
- **WHEN** the user allows the dialog
- **THEN** the dialog SHALL name `codex` and the request SHALL carry `agent=codex`, whatever `default_agent` becomes meanwhile

#### Scenario: A destructive ui.action does not close a shell pane

- **WHEN** a shell pane is focused and an agent runs `ui.action id=close-session`, `close-pane` or `close-tab` (outside the panel zone)
- **THEN** the call SHALL return `shell_pane` and nothing SHALL close

#### Scenario: Deny names the caller

- **WHEN** an agent runs `worktree.deny` on a request filed by session `A`
- **THEN** `A` SHALL read that ctl denied it, naming the caller, and not that the user denied it

### Requirement: Opening a dormant session asks when it relaunches escalated

`session.open` of a session without a live terminal relaunches it with its stored launch options. The command SHALL be destructive when `session_escalates` is true for those options, for every agent (a Codex `Accept edits` or a Claude Code `auto` session included), through the same precheck as `session.resume`. The inline check that FRI-687 added to `run_call` for bypass options SHALL move into that precheck.

#### Scenario: Open a dormant auto session

- **GIVEN** free mode is off and session `S6` is dormant and stored with the Claude Code `auto` preset
- **WHEN** an agent runs `session.open session_id=S6`
- **THEN** the dialog SHALL appear before the session relaunches

### Requirement: Creating commands share one ticket rule

`session.create`, `session.create-worktree`, `session.resume` and `worktree.approve` SHALL take their spawn ticket with `try_acquire` when a dialog confirmed the call and with `try_acquire_auto` otherwise, and an auto ticket SHALL register the session it starts.

#### Scenario: Plain create counts towards the auto cap

- **GIVEN** ten sessions started without a dialog are live
- **WHEN** an agent runs `session.create` with no escalation input
- **THEN** the error reason SHALL be `rate_limited`

#### Scenario: Session in a non-git workspace

- **GIVEN** workspace `W2` is not a git repository
- **WHEN** an agent runs `session.create workspace_id=W2 name=x`
- **THEN** a repository-root session SHALL be created and the call SHALL NOT fail for an unavailable worktree count

### Requirement: Coverage of sessions, workspaces and layout

Every Tauri command and shortcut action that the ledger tagged `pending` for FRI-688 SHALL be `covered` (with its ctl command), `not_agent_facing` (with a reason) or re-tagged to the sub-issue of its domain. No `pending` entry SHALL name FRI-688. The ledger SHALL cover the shortcut actions of the sub-issues FRI-689 and FRI-690 with `ui.action` where this change makes them runnable, and SHALL keep `open-clickup` frozen. A shortcut that `ui.action` runs SHALL be `Covered("ui.action")`; one that `ui.action` excludes SHALL point to its dedicated command, or be `not_agent_facing` when none replaces it. A test SHALL compare the ledger with the `ui.action` table and fail with a `Fix:` message when they disagree. The Tauri commands `set_workspace_openspec_dir`, `set_workspace_plans_dir` and `init_git_repo` SHALL be `covered` by the workspace commands (FRI-689 expects them here). `get_workspace_openspec_dir` and `get_workspace_plans_dir` belong to FRI-689 (`openspec.dirs`) and the `search` row to FRI-689, and the nine `cross_session_*` rows to FRI-690; this change SHALL NOT cover them.

#### Scenario: No pending entry for this sub-issue

- **WHEN** the test suite runs
- **THEN** no ledger entry SHALL be `pending` with `FRI-688`

#### Scenario: Session and workspace commands are covered

- **WHEN** the test suite runs
- **THEN** the ledger SHALL map `create_workspace` to `workspace.create`, `delete_session` to `session.delete`, `rename_session` to `session.rename`, `deliver_prompt_to_session` to `session.send`, `terminal_search` to `session.search-output`, `create_session` to `session.create` and `approve_worktree_request` to `worktree.approve`

#### Scenario: Shortcut actions are covered

- **WHEN** the test suite runs
- **THEN** every shortcut id SHALL be `covered` by `ui.action` or by a named command, `not_agent_facing` with a reason, or `frozen`, and none SHALL be `pending` with `FRI-688`

#### Scenario: Re-tag keeps a reason

- **WHEN** the test suite runs
- **THEN** every `pending` entry SHALL name a sub-issue other than FRI-688

### Requirement: A session with browser control is a target that escalates

A session whose browser permission is on SHALL count as a target that escalates, like a session that runs without approval prompts, because a prompt sent to it would run with the browser authority the user gave to that session alone. `session.send`, `session.resume` and the MCP tool `request_session_resume` (its auto-approval) SHALL therefore ask the user once while free mode is off, through the same escalation seam as a bypassed target. The dialog of `session.send` and `session.resume` SHALL carry the line `Browser control: on`. Free mode SHALL still run these without a dialog. A session without the permission SHALL NOT be affected. The worktree gate that a resume request waits in SHALL NOT show a browser line: a target whose agent is dead has already lost the permission, so the gate only differs from the dialog in a case that does not occur in normal use.

#### Scenario: Sending a prompt to a session with browser control asks the user

- **GIVEN** agent control is on, free mode is off and session `S4` is live with its browser permission on
- **WHEN** an agent in session `S1` runs `session.send session_id=S4 text=...`
- **THEN** the user SHALL be asked once, the dialog SHALL carry the line `Browser control: on`, and nothing SHALL be pasted when the user denies

#### Scenario: Sending a prompt to a session without browser control does not ask

- **GIVEN** session `S4` is live and only another session has the browser permission
- **WHEN** an agent runs `session.send session_id=S4 text=hi`
- **THEN** no dialog SHALL be shown and the text SHALL be delivered

#### Scenario: Free mode sends to a session with browser control without a dialog

- **GIVEN** free mode is on and session `S4` has its browser permission on
- **WHEN** an agent runs `session.send session_id=S4 text=hi`
- **THEN** no dialog SHALL be shown and the text SHALL be delivered

#### Scenario: Resuming a session with browser control asks the user

- **GIVEN** agent control is on, free mode is off and session `S5` has its browser permission on
- **WHEN** an agent runs `session.resume session_id=S5`
- **THEN** the user SHALL be asked once with the line `Browser control: on`, and the session SHALL NOT be resumed when the user denies

#### Scenario: A resume of a session with browser control waits in the gate

- **GIVEN** agent control is on, free mode is off, `auto_approve` is available and session `T` has its browser permission on
- **WHEN** a session requests `request_session_resume` for `T`
- **THEN** the request SHALL be pending in the gate with `auto_approve` false and no session SHALL be spawned

#### Scenario: A resume of a session without browser control is still approved at once

- **GIVEN** the same setup with the browser permission of `T` off
- **WHEN** a session requests `request_session_resume` for `T`
- **THEN** the request SHALL be auto-approved and the resume SHALL start

#### Scenario: Free mode approves a resume of a session with browser control at once

- **GIVEN** free mode is on and session `T` has its browser permission on
- **WHEN** a session requests `request_session_resume` for `T`
- **THEN** the request SHALL be auto-approved

### Requirement: Session-scoped commands resolve their session

Every command that takes a `session_id` SHALL accept it as optional. When it is missing, the command SHALL use the caller's own session, and SHALL fail with `session_required` when the caller is external or its session cannot be resolved. A `session_id` that is not in the database SHALL fail with `unknown_session` before any subprocess starts. The result of every session-scoped command SHALL echo the `session_id` it used. The working directory of a session SHALL be its worktree path, or the workspace repo path when it has no worktree, as the Tauri commands resolve it today. Resolution, selector checks (exactly one of two arguments), ref-name checks and path confinement SHALL happen in a precheck before the confirmation dialog, so a call that cannot succeed never opens a dialog. For a destructive command the dialog SHALL show the resolved target (session name, branch, plan file or confined file path) before the JSON arguments, and an argument that carries file content SHALL be masked in the activity log summary as `***(N bytes)`.

#### Scenario: A call that cannot succeed does not ask

- **GIVEN** free mode is off
- **WHEN** an agent runs `file.write path=.git/hooks/pre-commit content=x`, or `plan.approve` for a session with no pending review, or `git.stage` with both `path` and `all`
- **THEN** the error reason SHALL be `path_denied`, `no_pending_review` and `invalid_args` respectively, and no dialog SHALL open

#### Scenario: The dialog names the target

- **GIVEN** free mode is off and the caller omits `session_id`
- **WHEN** an agent runs `git.push`
- **THEN** the dialog details SHALL show the resolved session name and branch before the JSON arguments

#### Scenario: File content is not logged

- **WHEN** an agent runs `file.write path=.env content="TOKEN=abc123"` and the user answers Allow
- **THEN** the activity row `args_summary` SHALL contain `***(12 bytes)` and SHALL NOT contain `TOKEN`

#### Scenario: Default to the caller's own session

- **GIVEN** an agent runs inside session `S1` with a worktree at `W1` holding one staged file
- **WHEN** it runs `nergal ctl git.status --json`
- **THEN** the result SHALL list that file under `staged` and SHALL hold `"session_id":"S1"`

#### Scenario: External caller without a session id

- **GIVEN** a terminal outside Nergal runs `nergal ctl git.status --json`
- **THEN** the error reason SHALL be `session_required`, and no `git` process SHALL start

#### Scenario: Unknown session

- **WHEN** a caller runs `nergal ctl git.status session_id=nope --json`
- **THEN** the error reason SHALL be `unknown_session`, and no `git` process SHALL start

#### Scenario: Act on another session

- **GIVEN** sessions `S1` (caller) and `S2` with worktrees `W1` and `W2`
- **WHEN** the caller runs `nergal ctl git.stage session_id=S2 path=a.txt`
- **THEN** `a.txt` SHALL be staged in `W2` and `W1` SHALL be unchanged

### Requirement: Git panel commands

The registry SHALL hold these git commands, each running the same git operation as the Tauri command it replaces: `git.status` (staged, unstaged, untracked), `git.info` (branch, dirty, ahead, lines added and removed), `git.changed-files`, `git.diff` (`file_path`, confined to the session worktree for reading: a path outside it or inside a protected root fails with `path_denied`), `git.stage` (`path` or `all: true`), `git.unstage` (`path` or `all: true`), `git.commit` (`message`, returns the commit hash), `git.rename-branch` (`new_name`), `git.commits` (`count`, 1 to 200), `git.commit-files` and `git.commit-diff` (a `scope` of `{session_id}` or `{workspace_id}` plus a commit `hash`), `git.branches` (`workspace_id`, branch names of the repository), `git.pull-target` (`target`), `git.push`, `git.pending-merge` and `git.complete-merge`. `git.stage` and `git.unstage` SHALL fail with `invalid_args` when both or neither of `path` and `all` are given. `git.push` and `git.complete-merge` SHALL be destructive. All other git commands in this requirement SHALL NOT be destructive. `git.status`, `git.info`, `git.changed-files`, `git.diff`, `git.commits`, `git.commit-files`, `git.commit-diff`, `git.branches` and `git.pending-merge` SHALL be read-only. A commit message that is empty after trimming SHALL fail with `invalid_args`. A failed git operation SHALL return `failed` with the git message.

#### Scenario: Diff of a file outside the worktree

- **WHEN** an agent runs `git.diff file_path=<an absolute path to a file outside the worktree>`
- **THEN** the error reason SHALL be `path_denied` and no `git diff --no-index` SHALL run

#### Scenario: Stage and commit

- **GIVEN** agent control is on, session `S1` has an untracked file `a.txt`
- **WHEN** an agent runs `git.stage path=a.txt` and then `git.commit message="add a"`
- **THEN** the second result SHALL hold a 7 to 40 character `hash`, `git log -1 --format=%s` in the worktree SHALL print `add a`, and neither call SHALL raise a dialog

#### Scenario: Stage everything

- **GIVEN** the worktree has two modified files and one untracked file
- **WHEN** an agent runs `git.stage all=true`
- **THEN** `git.status` SHALL list all three under `staged` and none under `unstaged` or `untracked`

#### Scenario: Stage with both selectors

- **WHEN** an agent runs `git.stage path=a.txt all=true`
- **THEN** the error reason SHALL be `invalid_args` and nothing SHALL be staged

#### Scenario: Empty commit message

- **WHEN** an agent runs `git.commit message="   "`
- **THEN** the error reason SHALL be `invalid_args` and no commit SHALL be created

#### Scenario: Commit with nothing staged

- **GIVEN** nothing is staged
- **WHEN** an agent runs `git.commit message="x"`
- **THEN** the error reason SHALL be `failed`, the message SHALL hold the git output, and HEAD SHALL be unchanged

#### Scenario: Rename the branch keeps the session record

- **GIVEN** session `S1` has a worktree branch `nergal/old-1`
- **WHEN** an agent runs `git.rename-branch new_name=nergal/new-1`
- **THEN** `git.info` SHALL report the branch `nergal/new-1`, and the session record SHALL hold `nergal/new-1` as its worktree branch

#### Scenario: Push asks while free mode is off

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `git.push`
- **THEN** the confirmation dialog SHALL open with the command name `git.push`, and `git push` SHALL NOT run before the user answers Allow

#### Scenario: Push in free mode

- **GIVEN** agent control and free mode are on
- **WHEN** an agent runs `git.push`
- **THEN** `git push -u origin <branch>` SHALL run with no dialog, and the result SHALL hold `pushed` as `true` when new commits were sent and `false` when the remote was up to date

#### Scenario: Pull the target into the session

- **GIVEN** session `S1` is behind `main` by one commit
- **WHEN** an agent runs `git.pull-target target=main`
- **THEN** the result SHALL list the conflicted paths (empty here) and the worktree SHALL contain the `main` commit

#### Scenario: Complete a pending merge asks

- **GIVEN** a pending merge in the worktree and free mode off
- **WHEN** an agent runs `git.complete-merge`
- **THEN** the dialog SHALL open, and Allow SHALL create the merge commit and return its message

### Requirement: Stash commands

The registry SHALL hold `git.stash.list`, `git.stash.create` (`message`), `git.stash.apply` (`index`), `git.stash.pop` (`index`), `git.stash.drop` (`index`), `git.stash.show` (`index`) and `git.stash.branch` (`index`, `branch_name`). `index` SHALL be an integer of 0 or more. `git.stash.drop` SHALL be destructive. `git.stash.list` and `git.stash.show` SHALL be read-only. `git.stash.apply` and `git.stash.pop` SHALL return the same outcome as the panel (applied, or conflicted with the conflicted paths).

#### Scenario: Create, list, show

- **GIVEN** the worktree has one modified file `a.txt`
- **WHEN** an agent runs `git.stash.create message="wip"`, then `git.stash.list`, then `git.stash.show index=0`
- **THEN** the list SHALL hold one entry with the message `wip`, the show result SHALL name `a.txt`, and `git.status` SHALL list no changes

#### Scenario: Drop asks and keeps the stash on Deny

- **GIVEN** one stash exists and free mode is off
- **WHEN** an agent runs `git.stash.drop index=0` and the user answers Deny
- **THEN** the error reason SHALL be `confirmation_denied` and `git.stash.list` SHALL still hold the entry

#### Scenario: Drop after Allow

- **GIVEN** one stash exists and free mode is off
- **WHEN** an agent runs `git.stash.drop index=0` and the user answers Allow
- **THEN** `git.stash.list` SHALL be empty

#### Scenario: Pop with a conflict keeps the stash

- **GIVEN** a stash whose change conflicts with the working tree
- **WHEN** an agent runs `git.stash.pop index=0`
- **THEN** the result SHALL name the conflicted paths and `git.stash.list` SHALL still hold the entry

#### Scenario: Negative index

- **WHEN** an agent runs `git.stash.apply index=-1`
- **THEN** the error reason SHALL be `invalid_args`

### Requirement: Local branch commands

The registry SHALL hold `branch.list` (`workspace_id`, the Nergal branches with pending work, as the Branches chip shows them), `branch.commits` (`workspace_id`, `branch`), `branch.open-session` (`workspace_id`, `branch`, optional `placement` `focused` or `side`) and `branch.delete` (`workspace_id`, `branch`, `expected_sha`, all required). `branch.delete` SHALL be destructive and SHALL run the same guarded delete as the panel: the SHA check, the in-use checks, the restore record and the per-repository lock. `branch.open-session` SHALL create a session on the branch with a unique session id, SHALL be refused by the spawn guard of `agent-control` (worktree cap, free disk, rate) with the same reasons as `session.create-worktree`, SHALL need the Nergal window ready, and SHALL return the new `session_id` once the session is open in a pane. A branch name that is not a Nergal branch name SHALL fail with `invalid_args`.

#### Scenario: List then delete with the listed SHA

- **GIVEN** branch `nergal/a-1` has no session and points to commit `S`
- **WHEN** an agent runs `branch.list workspace_id=W`, reads `S` from the row and runs `branch.delete workspace_id=W branch=nergal/a-1 expected_sha=S` and the user answers Allow
- **THEN** `refs/heads/nergal/a-1` SHALL not exist and the restore record SHALL end with a line holding `nergal/a-1` and `S`

#### Scenario: Delete without expected_sha

- **WHEN** an agent runs `branch.delete workspace_id=W branch=nergal/a-1`
- **THEN** the error reason SHALL be `invalid_args` and no dialog SHALL open

#### Scenario: The branch moved since the list

- **GIVEN** the agent read SHA `S` and the branch now points to `T`
- **WHEN** it runs `branch.delete` with `expected_sha=S` and the user answers Allow
- **THEN** the branch SHALL remain at `T` and the result SHALL be kept with the reason that the branch changed

#### Scenario: Open a session on a branch

- **GIVEN** branch `nergal/a-1` has no session, the window is ready and the spawn guard passes
- **WHEN** an agent runs `branch.open-session workspace_id=W branch=nergal/a-1`
- **THEN** a session SHALL exist on that branch, its tab SHALL be open, and the result SHALL hold its `session_id`

#### Scenario: Two opens in one second get distinct sessions

- **GIVEN** two branches without sessions
- **WHEN** an agent opens a session on each within the same second
- **THEN** the two session ids SHALL differ and both calls SHALL succeed

#### Scenario: Window not ready

- **GIVEN** the webview is not ready
- **WHEN** an agent runs `branch.open-session workspace_id=W branch=nergal/a-1`
- **THEN** the error reason SHALL be `frontend_unavailable`, no dialog SHALL open and no session SHALL be created

#### Scenario: Not a Nergal branch

- **WHEN** an agent runs `branch.commits workspace_id=W branch=main`
- **THEN** the error reason SHALL be `invalid_args`

### Requirement: Ship and PR commands

The registry SHALL hold `ship.run` (`message?`, `pr_title`, `pr_body`, `auto_merge?`, `target_branch?`), `ship.preview`, `pr.create` (`title`, `body`), `pr.status` (the PR of the session branch and whether `gh` is available), `pr.list` (`workspace_id`), `pr.diff` (`workspace_id`, `pr_number`), `pr.checks` (`session_id`, or `workspace_id` with `pr_number`), `pr.merge` (`workspace_id`, `pr_number`, `strategy?` of `squash`, `merge` or `rebase`, default `squash`), `pr.auto-merge` (`pr_number`, only for the pull request of the session branch from the same repository; an unknown session branch or a pull request from a fork SHALL fail with `invalid_args` before any dialog) and `git.merge` (`target_branch`, a local squash merge of the session branch into the target). `ship.run`, `pr.create`, `pr.merge`, `pr.auto-merge` and `git.merge` SHALL be destructive (`pr.create` publishes agent-written text to an external service, like a push). A command that needs `gh`, except `pr.status`, SHALL answer `gh_unavailable` before any dialog when the `gh` program does not resolve; the check SHALL NOT run `gh auth status` and SHALL NOT start a process. `target`, `target_branch` and `branch_name` values SHALL be valid branch names that do not start with `-`, checked before any dialog. `ship.preview`, `pr.status`, `pr.list`, `pr.diff` and `pr.checks` SHALL be read-only. `ship.run` SHALL run commit, push and PR in the order of the ship flow, SHALL emit `ship:progress` for each stage, and SHALL return the PR info. `pr.create` SHALL return the PR URL. A merge that is blocked by a conflict SHALL fail with `failed` and a message that holds `mergeable=false`. When `gh` is not installed, a command that needs it SHALL fail with `gh_unavailable`. `git.merge` SHALL return `{success, conflict, message}`, SHALL report a conflict as `ok` with `conflict: true`, as the dialog does, and SHALL report any other failure (`success: false` and `conflict: false`) as `failed` with the message.

#### Scenario: Create a PR and get the URL

- **GIVEN** session `S1` has pushed commits and `gh` is available
- **WHEN** an agent runs `pr.create title="Add a" body="Why"`
- **THEN** a PR SHALL exist for the session branch against `main` and the result SHALL hold its `url` and `number`

#### Scenario: Create a PR asks while free mode is off

- **GIVEN** free mode is off
- **WHEN** an agent runs `pr.create title="t" body="b"` and the user answers Deny
- **THEN** the error reason SHALL be `confirmation_denied` and `gh pr create` SHALL not run

#### Scenario: A hostile ref name is refused before any dialog

- **WHEN** an agent runs `git.pull-target target="--allow-unrelated-histories"`
- **THEN** the error reason SHALL be `invalid_args`, no dialog SHALL open and no git process SHALL start

#### Scenario: A failed local merge is not ok

- **GIVEN** the worktree add of the merge fails without a conflict
- **WHEN** an agent runs `git.merge target_branch=main` and the user answers Allow
- **THEN** the error reason SHALL be `failed` and the activity row outcome SHALL be `error`

#### Scenario: Create a PR without a worktree branch

- **GIVEN** the session has no worktree branch
- **WHEN** an agent runs `pr.create title="t" body="b"`
- **THEN** the error reason SHALL be `failed` with the message `session has no worktree branch`

#### Scenario: Ship in free mode emits the stages

- **GIVEN** agent control and free mode are on, one file is staged
- **WHEN** an agent runs `ship.run message="add a" pr_title="Add a" pr_body="Why"`
- **THEN** `ship:progress` SHALL be emitted for `commit`, `push` and `pr` in that order with `ok: true`, and the result SHALL hold the PR info

#### Scenario: Ship asks while free mode is off

- **GIVEN** free mode is off
- **WHEN** an agent runs `ship.run pr_title="t" pr_body="b"` and the user answers Deny
- **THEN** the error reason SHALL be `confirmation_denied`, and no commit, push or PR SHALL be made

#### Scenario: Merge with an unknown strategy

- **WHEN** an agent runs `pr.merge workspace_id=W pr_number=7 strategy=fast`
- **THEN** the error reason SHALL be `invalid_args`

#### Scenario: Merge blocked by a conflict

- **GIVEN** `gh pr merge` reports that the PR is not mergeable
- **WHEN** an agent runs `pr.merge workspace_id=W pr_number=7` and the user answers Allow
- **THEN** the error reason SHALL be `failed` and the message SHALL hold `mergeable=false`

#### Scenario: Auto-merge asks

- **GIVEN** free mode is off
- **WHEN** an agent runs `pr.auto-merge pr_number=7`
- **THEN** the dialog SHALL open before `gh pr merge --auto` runs

#### Scenario: gh missing

- **GIVEN** `gh` is not in the PATH
- **WHEN** an agent runs `pr.list workspace_id=W`
- **THEN** the error reason SHALL be `gh_unavailable` and `pr.status` SHALL still return with `gh_available: false`

#### Scenario: Local squash merge reports a conflict

- **GIVEN** the session branch conflicts with `main`
- **WHEN** an agent runs `git.merge target_branch=main` and the user answers Allow
- **THEN** the result SHALL be `{"success":false,"conflict":true,...}` and the envelope SHALL be `"ok":true`

### Requirement: Cleanup of a merged session

`session.cleanup-merged` SHALL be destructive and SHALL require an explicit `session_id` that is not the caller's own session (`self_target`). Its dialog SHALL show the branch, the number of commits not in the merge target and whether the worktree has uncommitted changes, because the command deletes the worktree and branch whatever their merge state. It SHALL archive the session plans, remove the worktree and its branch, and delete the session row, as `cleanup_merged_session` does. It SHALL refuse the last root session of a workspace with the same error as the Tauri command. It SHALL need the Nergal window ready, checked before any dialog. After the backend cleanup it SHALL ask the window to run the same session-removed transition as the Git panel (close the tab, pick the next session). It SHALL return `{deleted, warnings, archived_plans_path}`.

#### Scenario: Cleanup after Allow

- **GIVEN** a merged session `S2` with a worktree and free mode off
- **WHEN** an agent runs `session.cleanup-merged session_id=S2` and the user answers Allow
- **THEN** the worktree directory SHALL not exist, the session row SHALL be gone, the tab of `S2` SHALL be closed, and the result SHALL hold `"deleted":true`

#### Scenario: Cleanup of the caller's own session

- **GIVEN** the caller runs inside session `S1`
- **WHEN** the agent runs `session.cleanup-merged session_id=S1` or omits `session_id`
- **THEN** the error reason SHALL be `self_target` or `invalid_args`, no dialog SHALL open and the worktree SHALL still exist

#### Scenario: The dialog shows what is lost

- **GIVEN** session `S2` has 3 commits not in `main` and uncommitted changes
- **WHEN** an agent runs `session.cleanup-merged session_id=S2` with free mode off
- **THEN** the dialog details SHALL include "3 commits not in main" and "uncommitted changes: yes"

#### Scenario: Last root session is refused

- **GIVEN** `S0` is the only root session of its workspace
- **WHEN** an agent runs `session.cleanup-merged session_id=S0` in free mode
- **THEN** the error reason SHALL be `failed`, the message SHALL be the one `refuse_last_root_session` returns, and nothing SHALL be deleted

#### Scenario: Window not ready

- **GIVEN** the webview is not ready
- **WHEN** an agent runs `session.cleanup-merged session_id=S2`
- **THEN** the error reason SHALL be `frontend_unavailable`, no dialog SHALL open and the worktree SHALL still exist

#### Scenario: Worktree removal fails

- **GIVEN** the worktree reclaim fails
- **WHEN** an agent runs `session.cleanup-merged session_id=S2` in free mode
- **THEN** the error reason SHALL be `failed` and the session row SHALL still exist

### Requirement: Conflict commands

The registry SHALL hold `conflict.list`, `conflict.versions` (`path`), `conflict.resolve` (`path`, `merged`) and `conflict.prompt` (`path`, `ours`, `theirs`, `original_merged`, `intent?`, returns the resolve prompt text). `conflict.list` and `conflict.versions` and `conflict.prompt` SHALL be read-only. `conflict.resolve` SHALL be destructive, SHALL confine `path` to the session worktree as a file write, SHALL write the merged content, stage that same path and return the conflicted paths that remain.

#### Scenario: Resolve one conflicted file

- **GIVEN** a pending merge with conflicts in `a.txt` and `b.txt`, and free mode on
- **WHEN** an agent runs `conflict.resolve path=a.txt merged="ok\n"`
- **THEN** `a.txt` SHALL hold `ok`, SHALL be staged, and the result SHALL be `["b.txt"]`

#### Scenario: Resolve asks while free mode is off

- **GIVEN** free mode is off
- **WHEN** an agent runs `conflict.resolve path=a.txt merged="x"` and the user answers Deny
- **THEN** `a.txt` SHALL keep its conflict markers

#### Scenario: Path escape is refused

- **WHEN** an agent runs `conflict.resolve path=../outside.txt merged="x"` in free mode
- **THEN** the error reason SHALL be `path_denied` and no file SHALL be written

#### Scenario: Versions of a conflicted file

- **GIVEN** `a.txt` is conflicted
- **WHEN** an agent runs `conflict.versions path=a.txt`
- **THEN** the result SHALL hold the `ours`, `theirs` and `merged` texts

### Requirement: Plan commands

The registry SHALL hold `plan.get` (the current plan of the session: path, content, whether it has edits, whether a review is pending), `plan.list` (the plans of the session and the plan capability), `plan.load` (`path`, a plan file inside the plans directory the session resolves), `plan.save` (`content`), `plan.diff`, `plan.approve` and `plan.reject` (`feedback`, required, non-empty after trimming). `plan.get`, `plan.list` and `plan.diff` SHALL be read-only. `plan.load` changes the session browse slot, so it SHALL NOT be read-only (and SHALL NOT be destructive). `plan.save` and `plan.approve` SHALL be destructive. `plan.reject` SHALL NOT be destructive. The plan manager entry of a review SHALL be keyed by the Nergal session id, the same key as the FIFO registration and the `plan:ready` payload, so `plan.get`, `plan.save` and `plan.diff` with a Nergal id see the plan the hook stored. The plan under review SHALL live in its own slot that only the hook writes: `plan.load` and the panel plan list SHALL NOT replace it, and while a review is pending `plan.get`, `plan.save`, `plan.diff` and the decision SHALL use it. The `plan.approve` dialog SHALL show the plan file name, its first heading and a content fingerprint, and the call SHALL release exactly the review and content the dialog showed: when the registration or the plan content changed after the precheck, the call SHALL fail with `plan_changed` and SHALL NOT touch the new FIFO. `plan.approve` SHALL fail with `plan_unknown` before any dialog when the hook resolved no plan. `plan.reject` SHALL prefix the feedback by the kind of the caller: `Feedback from agent session <label> via nergal ctl:` for a session caller, `Feedback from external terminal <label> via nergal ctl:` for an external terminal and `Feedback from an unattributed caller via nergal ctl:` otherwise (for an external terminal `<label>` is the caller label without its leading `external: `, for example `zsh (pid 4242)`, so the kind is not named twice), and the prefix SHALL NOT claim who the person is. The plan under review SHALL live in a slot that is stored before the FIFO is registered and is cleared when the review is released, replaced or claimed. `plan.save` SHALL show the slot and the plan file name in its dialog, SHALL fail with `no_plan` when neither slot holds a plan, and SHALL fail with `target_changed` when the target slot or file changed after the precheck. Annotations the user drew in the panel and has not sent SHALL NOT be read or cleared by a ctl decision. `plan.approve` and `plan.reject` SHALL resolve the pending plan review of the session through the plan-review FIFO the hook registered, with the same decision payloads the panel sends, SHALL save a dirty edited plan first, SHALL claim the registration only after that save succeeds, and SHALL send no decision (and leave the registration in place) when the save fails. They SHALL claim the FIFO atomically, so a panel decision and a ctl decision for one review cannot both be written. When no review is pending for the session they SHALL fail with `no_pending_review`. After a decision they SHALL emit `plan:decided` with `{session_id, approved}`. `plan.load` SHALL fail with `path_denied` for a path outside the plans directory.

#### Scenario: Approve a pending review

- **GIVEN** session `S1` waits on a plan review with FIFO `F` and free mode is off
- **WHEN** an agent runs `plan.approve session_id=S1` and the user answers Allow
- **THEN** the bytes `{"approved":true}` SHALL be written to `F`, the registration SHALL be gone, and `plan:decided` SHALL be emitted with `approved: true`

#### Scenario: The plan is stored under the Nergal session id

- **GIVEN** a plan review arrives through the hook handler with Nergal session id `N1` and Claude Code session id `C1`
- **WHEN** an agent runs `plan.get session_id=N1`, then `plan.save session_id=N1 content="# X"`, then `plan.approve session_id=N1`
- **THEN** `plan.get` SHALL return the plan content, the save SHALL change that plan, and the FIFO SHALL receive the approval

#### Scenario: Browsing a plan does not replace the plan under review

- **GIVEN** the hook registered a review of plan A for `N1`
- **WHEN** the plan list loads plan B for `N1` (or an agent runs `plan.load`) and then `plan.get session_id=N1` runs
- **THEN** `plan.get` SHALL return plan A with `pending_review: true`, and `plan.save` SHALL write plan A

#### Scenario: A second review registered while the dialog is open

- **GIVEN** the `plan.approve` dialog for review R1 (plan A) is open and the user answers R1 elsewhere, then review R2 (plan B) registers
- **WHEN** the user clicks Allow on the old dialog
- **THEN** the error reason SHALL be `plan_changed`, the FIFO of R2 SHALL receive nothing and its registration SHALL remain

#### Scenario: No plan was resolved

- **GIVEN** the hook registered a FIFO but resolved no plan
- **WHEN** an agent runs `plan.approve`
- **THEN** the error reason SHALL be `plan_unknown` and no dialog SHALL open

#### Scenario: Save names its target and keeps it

- **GIVEN** the user runs `plan.load` of plan B for `N1` and a review of plan A registers before the dialog is answered
- **WHEN** an agent runs `plan.save session_id=N1 content="# X"` and the user clicks Allow on the dialog that named plan B
- **THEN** the dialog details SHALL have named the slot and plan B, and the call SHALL fail with `target_changed` and write neither plan

#### Scenario: Reviewed slot lifecycle

- **GIVEN** the hook stored plan A for review and registered its FIFO
- **WHEN** the decision is claimed, or the session is released
- **THEN** the review slot SHALL be empty, the browse slot SHALL still hold the plan the agent works on, and `plan.get` SHALL fall back to it; and a `plan.approve` precheck run between the hook's store and its register SHALL never see `plan_unknown` for a plan the hook did resolve

#### Scenario: Agent feedback is labeled

- **WHEN** an agent runs `plan.reject session_id=S1 feedback="split step 2"`
- **THEN** the message written to the FIFO SHALL contain `Feedback from agent session <label> via nergal ctl:` before `split step 2`, and the same call from an external terminal SHALL contain `Feedback from external terminal <label> via nergal ctl:` and no claim that the text is not the user's

#### Scenario: Approve asks because it releases the human review

- **GIVEN** free mode is off
- **WHEN** an agent runs `plan.approve session_id=S1`
- **THEN** the dialog SHALL open and nothing SHALL be written to `F` before Allow

#### Scenario: Reject with feedback

- **GIVEN** session `S1` waits on a plan review
- **WHEN** an agent runs `plan.reject session_id=S1 feedback="split step 2"`
- **THEN** `F` SHALL receive `{"approved":false,"message":...}` whose message starts with `YOUR PLAN WAS NOT APPROVED.` and ends with `split step 2`, and no dialog SHALL open

#### Scenario: Reject without feedback

- **WHEN** an agent runs `plan.reject session_id=S1 feedback="  "`
- **THEN** the error reason SHALL be `invalid_args` and `F` SHALL receive nothing

#### Scenario: No review pending

- **GIVEN** session `S1` has no registered plan-review FIFO
- **WHEN** an agent runs `plan.reject session_id=S1 feedback="x"`
- **THEN** the error reason SHALL be `no_pending_review`

#### Scenario: Panel and ctl race for one review

- **GIVEN** one pending review
- **WHEN** the panel and `plan.reject` submit at the same time
- **THEN** exactly one decision SHALL be written, and the other caller SHALL get the no-pending-review error

#### Scenario: Edited plan that cannot be saved blocks the decision

- **GIVEN** the in-memory plan has edits and the plans directory is read-only
- **WHEN** an agent runs `plan.approve` and the user answers Allow
- **THEN** the error reason SHALL be `failed` and `F` SHALL receive nothing

#### Scenario: Save a plan

- **GIVEN** the session has a current plan and free mode is on
- **WHEN** an agent runs `plan.save content="# New\n"`
- **THEN** the plan file SHALL hold `# New` and the result SHALL name the path

#### Scenario: Load a plan from outside the plans directory

- **WHEN** an agent runs `plan.load path=/etc/hostname`
- **THEN** the error reason SHALL be `path_denied`

#### Scenario: Codex session has no plan review

- **GIVEN** the session runs an agent whose plan capability is not applicable
- **WHEN** an agent runs `plan.list`
- **THEN** the result SHALL hold `"capability":"NotApplicable"` and an empty plan list

### Requirement: Annotation commands

The registry SHALL hold `annotation.list` (`session_id`), `annotation.add` (`type` of `comment`, `replace`, `delete` or `insert`; `target`; `content`), `annotation.delete` (`id`), `annotation.clear` (`session_id`), `spec-annotation.list` (`spec_key`), `spec-annotation.add` (`spec_key`, `type`, `target`, `content`), `spec-annotation.delete` (`id`), `spec-annotation.clear` (`spec_key`) and `spec-annotation.counts` (`prefix`). `annotation.clear` and `spec-annotation.clear` SHALL be destructive. `annotation.delete` and `spec-annotation.delete` SHALL be destructive when the note was not added through ctl (a note the user wrote in the panel, whose metadata has no `origin`): the precheck SHALL force the dialog while free mode is off, SHALL name the note (target and the first 80 characters of its content), and free mode SHALL run it without a dialog. Deleting a note that a ctl caller added SHALL open no dialog. `annotation.list`, `spec-annotation.list` and `spec-annotation.counts` SHALL be read-only. Annotations added through ctl SHALL be global comments of the plan or spec: the command SHALL generate the `id` and SHALL store empty position metadata, as the panel does for a global comment. A `spec_key` SHALL have the form `<change>/<artifact path>`. An annotation `target` and `content` SHALL be at most 8192 bytes each (`invalid_args` before any dialog), and a session plan or a spec key SHALL hold at most 200 annotations (`too_large`). A write SHALL emit `ctl:domain-changed` with the domain `annotations`; the webview SHALL merge the fetched rows by id into the in-memory annotation store of that session or spec key without dropping an annotation the user just added and not yet saved, and a clear SHALL empty that in-memory list, so the next Revise does not re-send annotations the agent cleared.

#### Scenario: Add and list a plan annotation

- **WHEN** an agent runs `annotation.add session_id=S1 type=comment target="[global]" content="tighten step 3"` and then `annotation.list session_id=S1`
- **THEN** the list SHALL hold one row with that content, and `ctl:domain-changed` SHALL have been emitted with `{"domain":"annotations","session_id":"S1"}`

#### Scenario: A cleared annotation does not come back in Revise

- **GIVEN** the plan panel of `S1` holds three annotations in memory
- **WHEN** an agent runs `annotation.clear session_id=S1` and the user answers Allow
- **THEN** the in-memory list of `S1` SHALL be empty and the next Revise SHALL serialize no annotation

#### Scenario: An added annotation appears in the open panel

- **GIVEN** the plan panel of `S1` is open and already loaded its annotations
- **WHEN** an agent runs `annotation.add type=comment target="" content="note"`
- **THEN** the in-memory list of `S1` SHALL hold the new annotation without a user action

#### Scenario: Unknown annotation type

- **WHEN** an agent runs `annotation.add session_id=S1 type=shout target=x content=y`
- **THEN** the error reason SHALL be `invalid_args`

#### Scenario: Clear asks

- **GIVEN** `S1` has 3 annotations and free mode is off
- **WHEN** an agent runs `annotation.clear session_id=S1` and the user answers Deny
- **THEN** the 3 annotations SHALL remain

#### Scenario: Spec annotation counts by prefix

- **GIVEN** two annotations on `my-change/proposal.md` and one on `other/design.md`
- **WHEN** an agent runs `spec-annotation.counts prefix="my-change/"`
- **THEN** the result SHALL be `[["my-change/proposal.md",2]]`

#### Scenario: Delete one annotation

- **GIVEN** a spec annotation with id `A` that an agent added through ctl
- **WHEN** an agent runs `spec-annotation.delete id=A`
- **THEN** `spec-annotation.list` for its key SHALL not hold `A`, and no dialog SHALL open

#### Scenario: Deleting a human note asks

- **GIVEN** free mode is off and the plan of `S1` holds a note `H` the user wrote in the panel (target `step 3`)
- **WHEN** an agent runs `annotation.delete id=H` (or `spec-annotation.delete` for a human spec note)
- **THEN** the dialog details SHALL show the note target and the start of its content, and on Deny the note SHALL remain; with free mode on, the note SHALL be deleted with no dialog

### Requirement: Task commands

The registry SHALL hold `task.list`, `task.clear-completed`, `task.delete` (`task_id`) and `task.delete-all`. `task.list` SHALL be read-only and SHALL return the visible tasks of the session. The three delete commands SHALL be destructive and SHALL tombstone tasks as the panel does, so a later task hydration does not bring them back. A write SHALL emit `ctl:domain-changed` with the domain `tasks`.

#### Scenario: Clear completed tasks

- **GIVEN** `S1` has 2 completed and 1 pending task, and free mode is on
- **WHEN** an agent runs `task.clear-completed`
- **THEN** `task.list` SHALL hold only the pending task

#### Scenario: Delete one task asks

- **GIVEN** free mode is off
- **WHEN** an agent runs `task.delete task_id=T1` and the user answers Allow
- **THEN** `task.list` SHALL not hold `T1`

#### Scenario: Cleared tasks do not return

- **GIVEN** `task.clear-completed` ran
- **WHEN** the hook pipeline hydrates the task store from the visible tasks
- **THEN** the cleared tasks SHALL stay deleted

### Requirement: OpenSpec commands

The registry SHALL hold `openspec.list` (the active, archived and master-spec entries of the session's OpenSpec directory), `openspec.read` (`change`, `path`), `openspec.write` (`change`, `path`, `content`) and `openspec.dirs` (`workspace_id`, the configured OpenSpec and plans directory overrides and their defaults). `openspec.list`, `openspec.read` and `openspec.dirs` SHALL be read-only. `openspec.write` SHALL be destructive. It SHALL refuse the change name `_master` and archived changes with the errors the Tauri command returns, SHALL create missing parent directories inside the change directory, and SHALL confine the target as defined for file commands, including when the OpenSpec directory override points outside the repository.

#### Scenario: Write a new spec file

- **GIVEN** an active change `x` and free mode on
- **WHEN** an agent runs `openspec.write change=x path=specs/cap/spec.md content="## ADDED Requirements\n"`
- **THEN** the file SHALL exist with that content under the change directory

#### Scenario: Write asks while free mode is off

- **GIVEN** free mode is off
- **WHEN** an agent runs `openspec.write change=x path=proposal.md content="y"` and the user answers Deny
- **THEN** `proposal.md` SHALL be unchanged

#### Scenario: Master specs are read-only

- **WHEN** an agent runs `openspec.write change=_master path=specs/a/spec.md content=x` in free mode
- **THEN** the error reason SHALL be `failed` with the message `master specs are read-only`

#### Scenario: Archived change is refused

- **GIVEN** change `old` exists only under `changes/archive/`
- **WHEN** an agent runs `openspec.write change=old path=proposal.md content=x` in free mode
- **THEN** the error reason SHALL be `failed` with the message `change not found or is archived`

#### Scenario: Traversal in the change name

- **WHEN** an agent runs `openspec.read change=../../.. path=x`
- **THEN** the error reason SHALL be `path_denied` and nothing SHALL be read

#### Scenario: Override directory points into Nergal's config

- **GIVEN** the workspace OpenSpec directory override is the Nergal config directory
- **WHEN** an agent runs `openspec.write change=x path=config.json content="{}"` in free mode
- **THEN** the error reason SHALL be `path_denied` and the config file SHALL be unchanged

#### Scenario: List the changes

- **GIVEN** one active change `a`, one archived change `b` and one master spec `s`
- **WHEN** an agent runs `openspec.list`
- **THEN** the result SHALL hold `a` with status `active`, `b` with status `archived` and a `_master` entry listing `s`

### Requirement: File commands

The registry SHALL hold `file.list` (`path`), `file.search` (`query`), `file.read` (`path`, `offset?`, `limit?`), `file.write` (`path`, `content`), `file.editors` and `file.open-in-editor` (`editor_id`, `path?`). `file.list`, `file.search`, `file.read` and `file.editors` SHALL be read-only. `file.write` SHALL be destructive. `file.list` SHALL skip dot entries, `file.search` SHALL match file names with the same skip list and result cap (500) as the file picker, and both SHALL return paths relative to the session root. `file.read` SHALL return at most 1 MiB of text per call with `truncated` and `next_offset`, and SHALL fail with `not_text` for a file that is not valid UTF-8. `file.write` SHALL fail with `too_large` above 2 MiB and SHALL create missing parent directories inside the root. `file.open-in-editor` SHALL accept only an editor id from `file.editors`, SHALL fail with `unknown_editor` otherwise and SHALL open the session root or the confined `path` in that editor. All path arguments SHALL pass the confinement requirement.

#### Scenario: Read inside the worktree

- **GIVEN** `src/main.rs` holds `fn main() {}`
- **WHEN** an agent runs `file.read path=src/main.rs`
- **THEN** the result SHALL hold the text, `"truncated":false`

#### Scenario: Read a large file in pages

- **GIVEN** a text file of 1.5 MiB
- **WHEN** an agent runs `file.read path=big.txt`, then `file.read path=big.txt offset=<next_offset>`
- **THEN** the first result SHALL hold 1 MiB with `"truncated":true`, and the second SHALL hold the rest with `"truncated":false`

#### Scenario: Binary file

- **WHEN** an agent runs `file.read path=logo.png`
- **THEN** the error reason SHALL be `not_text`

#### Scenario: Write asks while free mode is off

- **GIVEN** free mode is off
- **WHEN** an agent runs `file.write path=notes/new.md content="x"` and the user answers Allow
- **THEN** `notes/new.md` SHALL exist with `x`, and the parent directory SHALL have been created

#### Scenario: Write too large

- **WHEN** an agent runs `file.write path=a.txt content=<3 MiB>` in free mode
- **THEN** the error reason SHALL be `too_large` and `a.txt` SHALL be unchanged

#### Scenario: Search

- **GIVEN** files `src/Button.tsx` and `docs/button.md`, and `node_modules/x/button.js`
- **WHEN** an agent runs `file.search query=button`
- **THEN** the result SHALL hold the first two paths and not the third

#### Scenario: Open in an unknown editor

- **WHEN** an agent runs `file.open-in-editor editor_id=rm`
- **THEN** the error reason SHALL be `unknown_editor`, and no process SHALL start

#### Scenario: Open a file in an available editor

- **GIVEN** `file.editors` lists `code` as available
- **WHEN** an agent runs `file.open-in-editor editor_id=code path=src/main.rs`
- **THEN** the editor SHALL start with the session root and the absolute confined file path, and the result SHALL be `{"opened":true}`

### Requirement: Confinement of agent file access

Every `ctl` command that reads or writes a path given by the caller (`file.*`, `conflict.resolve`, `openspec.*`, `plan.load`) SHALL resolve it through the session path guard, so it SHALL reject a `..` component, SHALL canonicalize the target (or its nearest existing ancestor), and SHALL accept it only inside the canonical session root (for OpenSpec commands, the canonical OpenSpec directory; for `plan.load`, the plans directory the session resolves, for which only the `~/.claude` protected root is waived, so a plans directory under `~/.claude/plans` loads while `~/.claude/settings.json` stays denied; a plans directory that the repository settings name counts only when it lies inside the session worktree or is exactly `~/.claude/plans`, and the waiver covers that one directory and nothing else in `~/.claude`). `plan.load` SHALL read at most 1 MiB and only a regular file, and `plan.save` SHALL write through the same confined path with no symlink followed, so a plan path outside those directories fails with `path_denied`. On top of that, the command SHALL reject with `path_denied` a target whose canonical path is inside a protected root: the Nergal config directory, the Nergal data directory (database, plans archive, deleted-branches record), the per-user IPC directory, `~/.claude`, `~/.codex`, `~/.config`, `~/.ssh` and `~/.gnupg`, and the sentinel `~/.nergal-active`. The agent-instruction files refused for writes (`AGENTS.md`, `AGENTS.override.md`, `CLAUDE.md`, `CLAUDE.local.md`, `.mcp.json` and the `.claude`, `.codex` and `.agents` directories except `.claude/plans`) SHALL be matched at any depth and SHALL follow what Claude Code and Codex load on their own; the list SHALL be reviewed at each Claude Code release check. A write SHALL also be rejected with `path_denied` when any component of the canonical target below the canonical confinement root is `.git` (so a symlink in the root that points at `.git/hooks` is rejected) (a repository directory, or the `.git` file of a worktree) or when the target resolves to a symlink whose canonical target breaks these rules. When the confinement root is the user's home directory or an ancestor of it, a write whose canonical target lies under the home directory and whose first component below it is a dot-entry (`.bashrc`, `.zshrc`, `.profile`, `.local/bin`, `.agents/skills`, `.cargo/bin`) SHALL be rejected with `path_denied`. The `.git` rule does not cover a repository whose `core.hooksPath` points at a tracked in-tree directory. The protected roots and their resolution SHALL be computable from explicit directories, so tests do not read or change the process environment. These rules SHALL apply to the canonical path, so a symlink inside the session root that points to a protected root SHALL be rejected on read and on write. The rules SHALL NOT change the behavior of the Tauri commands used by the webview.

#### Scenario: Symlink to the Nergal config directory

- **GIVEN** `proj/cfg` is a symlink to the Nergal config directory
- **WHEN** an agent runs `file.read path=cfg/config.json`
- **THEN** the error reason SHALL be `path_denied` and nothing SHALL be read

#### Scenario: Workspace is the home directory

- **GIVEN** the session root is the user's home directory
- **WHEN** an agent runs `file.write path=.ssh/authorized_keys content=x` in free mode
- **THEN** the error reason SHALL be `path_denied` and the file SHALL be unchanged

#### Scenario: Write inside .git is refused

- **WHEN** an agent runs `file.write path=.git/hooks/pre-commit content="#!/bin/sh"` in free mode
- **THEN** the error reason SHALL be `path_denied` and no hook file SHALL be created

#### Scenario: Home-rooted workspace cannot plant a shell or skill file

- **GIVEN** the session root is the user's home directory
- **WHEN** an agent runs `file.write` for `.bashrc`, `.local/bin/git` or `.agents/skills/x/SKILL.md` in free mode
- **THEN** each error reason SHALL be `path_denied`, and `file.write path=notes/a.md` SHALL succeed

#### Scenario: Project-local agent config is refused for writes

- **GIVEN** an ordinary repository root
- **WHEN** an agent runs `file.write` for `.claude/settings.json`, `.claude/settings.local.json`, `.mcp.json`, `.codex/config.toml`, `.agents/skills/x/SKILL.md`, `AGENTS.md`, `AGENTS.override.md`, `CLAUDE.md`, `CLAUDE.local.md` or `docs/CLAUDE.local.md` in free mode
- **THEN** each error reason SHALL be `path_denied`, `file.write path=.claude/plans/p.md` SHALL succeed, and `file.read path=CLAUDE.md` SHALL succeed

#### Scenario: A home-global plans directory loads

- **GIVEN** the session resolves its plans directory to a directory standing in for `~/.claude/plans`
- **WHEN** an agent runs `plan.load path=<a plan file in it>` and then `plan.load path=<the sibling settings file in the parent>`
- **THEN** the first SHALL succeed and the second SHALL fail with `path_denied`

#### Scenario: A symlink into .git is a .git write

- **GIVEN** a session without a worktree whose root holds a symlink `hooks` to `.git/hooks`
- **WHEN** an agent runs `file.write path=hooks/pre-commit content=x` in free mode
- **THEN** the error reason SHALL be `path_denied`

#### Scenario: A root above the home directory is covered

- **GIVEN** the session root is the parent of the user's home directory
- **WHEN** an agent runs `file.write` for `<user>/.bashrc` in free mode
- **THEN** the error reason SHALL be `path_denied`

#### Scenario: A dot-directory workspace is not blocked

- **GIVEN** the session root is `<home>/.dotfiles/repo`
- **WHEN** an agent runs `file.write path=a.txt content=x` in free mode
- **THEN** the write SHALL succeed

#### Scenario: Reading a file next to .git is allowed

- **WHEN** an agent runs `file.read path=.gitignore`
- **THEN** the read SHALL succeed

#### Scenario: Absolute path inside the root

- **GIVEN** the session root is `R`
- **WHEN** an agent runs `file.read path=R/src/main.rs` (the absolute form)
- **THEN** the read SHALL succeed, as the file picker's absolute tab paths do

#### Scenario: Absolute path outside the root

- **WHEN** an agent runs `file.read path=/etc/passwd`
- **THEN** the error reason SHALL be `path_denied`

#### Scenario: Webview commands keep their behavior

- **GIVEN** the webview editor opens an absolute path inside the session root that is a dotfile
- **WHEN** it calls `write_file_content`
- **THEN** the write SHALL succeed as before

### Requirement: Global search and transcript read

The registry SHALL hold `search.global` and `session.transcript`. `search.global` SHALL take `{text, scopes?, case_sensitive?, titles_only?, max_results?, active_workspace_id?, vault_subdir?, days_back?, all_projects?}`, SHALL reject a `vault_subdir` that is absolute, starts with `~`, or has a `..` component with `invalid_args`, SHALL keep the canonical scoped directory inside the vault root, SHALL drop an OpenSpec scope directory that lies inside a protected root, and SHALL use the search engine and scope resolution of the global search command for every scope except transcripts, with `scopes` defaulting to `[{"kind":"all"}]` and `max_results` limited to 1 to 200. It SHALL be read-only. `session.transcript` SHALL take `{session_id, tail?}` where `session_id` is the Nergal session id (as `session.list` reports it) and SHALL be resolved to the agent's conversation id through the session record; a session whose agent is not Claude Code SHALL fail with `not_applicable`, and one with no recorded conversation id with `no_transcript`. It SHALL read the JSONL transcript the same way the transcript viewer does (entries typed `assistant`, `user` or `human`), SHALL return the last `tail` entries (default 50, at most 500) with each entry's content cut to 8000 characters, and SHALL be read-only. A `session_id` with a path separator SHALL fail with `invalid_args` and SHALL read nothing.

#### Scenario: Vault subdirectory outside the vault

- **WHEN** an agent runs `search.global text=a vault_subdir=/etc/ssh` or `vault_subdir=../x`
- **THEN** the error reason SHALL be `invalid_args` and no file outside the vault SHALL be read

#### Scenario: Transcript by Nergal id

- **GIVEN** session `N1` has `agent_internal_session_id` `C1` and a transcript file named after `C1`
- **WHEN** an agent runs `session.transcript session_id=N1`
- **THEN** the result SHALL hold the entries of that file, including those typed `user`

#### Scenario: Transcript of a Codex session

- **GIVEN** session `N2` runs Codex
- **WHEN** an agent runs `session.transcript session_id=N2`
- **THEN** the error reason SHALL be `not_applicable`

#### Scenario: Search the workspace files

- **GIVEN** a workspace `W` with a file `README.md` that holds the word `deploy`
- **WHEN** an agent runs `search.global text=deploy scopes='[{"kind":"workspaceFiles","workspaceId":"W"}]'`
- **THEN** the result SHALL hold a hit for `README.md`

#### Scenario: Search is capped

- **WHEN** an agent runs `search.global text=a max_results=500`
- **THEN** the error reason SHALL be `invalid_args`

#### Scenario: Transcript tail

- **GIVEN** a transcript with 120 entries
- **WHEN** an agent runs `session.transcript session_id=abc tail=10`
- **THEN** the result SHALL hold the last 10 entries in order

#### Scenario: Transcript id with a separator

- **WHEN** an agent runs `session.transcript session_id=../x`
- **THEN** the error reason SHALL be `invalid_args` and no file SHALL be opened

### Requirement: Blocking work and result size

Every command of this change that runs `git`, `gh` or filesystem work SHALL run it off the async runtime on a blocking thread. Read-only commands SHALL time out after 60 seconds with `command_timeout`. Local reads (git, files, tasks, annotations, plans) SHALL share a pool of 8 concurrent permits and reads that call `gh` SHALL use a separate pool of 4, so a hung `gh` call cannot block a local read; a read that finds its pool full SHALL wait for a permit within the same 60 seconds. Every `gh` call of one read SHALL share one deadline of at most 55 seconds from the start of the read, and the `gh` process group SHALL be killed when it expires, so a read that chains calls cannot outlive its 60 second limit. Inside a ctl call, `git` SHALL run with `GIT_TERMINAL_PROMPT=0`, detached from the controlling terminal, and with `ssh -o BatchMode=yes` only when neither the process environment (`GIT_SSH_COMMAND`, `GIT_SSH`) nor the repository or user git config (`core.sshCommand`) names an SSH command; `gh` SHALL run with `GH_PROMPT_DISABLED=1` and the same detach; the Tauri UI path SHALL NOT change. Precheck work that touches the disk or a process SHALL run through the same pools, never on the connection task. A `gh` call of a read that the deadline cuts SHALL fail the read with `command_timeout`; it SHALL NOT read as no pull request, as null checks or as `gh_available: false`, and a cut auth probe SHALL NOT be cached. A `gh` read SHALL drain stdout and stderr while it waits, so output larger than a pipe buffer completes. A command that changes state SHALL be awaited until the operation ends, SHALL NOT be abandoned at a timeout, and SHALL be logged when it ends, whether or not the CLI has stopped waiting. A CLI that stopped waiting (`client_timeout`) SHALL be told in the help text that the operation may have completed. A text field in a result SHALL be cut at 1 MiB with a `truncated: true` flag on the result. `file.read` SHALL read at most the requested page from disk and SHALL NOT load the whole file.

#### Scenario: Read times out without blocking the daemon

- **GIVEN** a read closure that blocks past the limit
- **WHEN** the read runs
- **THEN** the error reason SHALL be `command_timeout`, and another call SHALL still answer

#### Scenario: A read waits when its pool is full

- **GIVEN** every permit of the local pool is held
- **WHEN** another local read starts
- **THEN** it SHALL start only after a permit is released, and SHALL time out as `command_timeout` if none is released within the limit

#### Scenario: A hung gh read does not block local reads

- **GIVEN** the 4 permits of the network pool are held by hung `gh` reads
- **WHEN** an agent runs `git.status`
- **THEN** it SHALL answer without waiting, and the hung `gh` reads SHALL be killed at their deadline

#### Scenario: Every effect command has an execution allowance

- **WHEN** the registry test runs
- **THEN** every command of this change that is not read-only SHALL have an execution allowance in the foundation's allowance list, so over MCP an Allow that arrives too late returns `confirmation_expired` and an effect that outlives the client budget returns `still_running` and finishes in the background

#### Scenario: Chained gh calls share one deadline

- **GIVEN** a read that runs two `gh` calls and a stub where each sleeps for most of the read's deadline
- **WHEN** the read runs
- **THEN** the second call SHALL be killed at the shared deadline and the read SHALL end within its limit, not after twice the per-call time

#### Scenario: Large gh output completes

- **GIVEN** a `gh` stub that prints 1 MiB to stdout and exits at once
- **WHEN** a ctl read with a 55 s deadline runs it
- **THEN** it SHALL return the whole output without timing out

#### Scenario: Large file is paged without loading it

- **GIVEN** a sparse file of 3 GiB inside the root
- **WHEN** an agent runs `file.read path=big.bin` (or a text file of that size)
- **THEN** the call SHALL read at most 1 MiB and answer `not_text` or the first page without allocating the file size

#### Scenario: Mutating command survives the client timeout

- **GIVEN** `git.push` takes 5 seconds and the CLI runs with `--timeout 1`
- **WHEN** one second passes
- **THEN** the CLI SHALL exit with `client_timeout`, the push SHALL still finish, and one activity row for `git.push` SHALL be recorded with outcome `ok` when it ends

#### Scenario: No credential prompt

- **GIVEN** an HTTP remote that answers 401 and no credential helper
- **WHEN** an agent runs `git.push`
- **THEN** the command SHALL fail with `failed` within seconds and SHALL NOT wait for input

#### Scenario: No SSH prompt, and a user setting is kept

- **WHEN** a ctl git call runs
- **THEN** its environment SHALL carry `GIT_SSH_COMMAND` with `BatchMode=yes` unless `GIT_SSH_COMMAND`, `GIT_SSH` or a repository-local or global `core.sshCommand` is set, and a UI git call SHALL carry neither variable

#### Scenario: Large diff is cut

- **GIVEN** a file diff of 3 MiB
- **WHEN** an agent runs `git.diff file_path=big.txt`
- **THEN** the `diff_text` SHALL be 1 MiB long and the result SHALL hold `"truncated":true`

### Requirement: Open panels refresh after a ctl change

After a ctl command changes git, task, annotation or plan state, the backend SHALL emit `ctl:domain-changed` with `{domain, session_id?, workspace_id?}` where `domain` is `git`, `tasks`, `annotations`, `plans` or `branches`. The webview SHALL refresh the matching open panel for that session or workspace through the refresh path the panel already uses. After a plan decision the webview SHALL set the plan review state of the session to `idle` for an approval and to `submitted` for a rejection, as the panel does. A command that fails SHALL NOT emit the event.

#### Scenario: Git panel follows a ctl commit

- **GIVEN** the Git panel of `S1` is open with 1 staged file
- **WHEN** an agent runs `git.commit message="x"`
- **THEN** `ctl:domain-changed` SHALL be emitted with `{"domain":"git","session_id":"S1"}` and the panel SHALL show no staged file without a user action

#### Scenario: Failed command emits nothing

- **WHEN** `git.commit` fails because nothing is staged
- **THEN** no `ctl:domain-changed` SHALL be emitted

#### Scenario: Plan panel follows a ctl approval

- **GIVEN** the plan panel of `S1` shows `pending_review`
- **WHEN** an agent runs `plan.approve` and the user answers Allow
- **THEN** the plan review state of `S1` SHALL become `idle`

#### Scenario: Plan panel follows a ctl rejection

- **GIVEN** the plan panel of `S1` shows `pending_review`
- **WHEN** an agent runs `plan.reject feedback="x"`
- **THEN** the plan review state of `S1` SHALL become `submitted`

### Requirement: Coverage ledger rows of git, ship, plans, tasks and files

Every Tauri command and shortcut action that the coverage ledger listed as pending for FRI-689 SHALL be `covered` by a command of this change, `not_agent_facing` with a reason, or pending for FRI-688 when it only opens a view that `ui.action` covers. The global search command SHALL move from pending FRI-690 to covered by `search.global`. The legacy commands `approve_plan` and `reject_plan` have no frontend caller and write no decision, so they SHALL be `not_agent_facing` with that reason. `submit_plan_decision` SHALL be covered by `plan.approve`, and `get_plan`, `save_plan` and `diff_plan` by `plan.get`, `plan.save` and `plan.diff`. `enqueue_conflict_context`, `set_pending_annotations` and `watch_openspec_for_session` SHALL be `not_agent_facing` with a reason. `get_workspace_openspec_dir` and `get_workspace_plans_dir` SHALL be covered by `openspec.dirs`. `init_git_repo`, `set_workspace_openspec_dir` and `set_workspace_plans_dir` belong to FRI-688, and this change SHALL leave those rows to it. No entry SHALL name FRI-689 when this change is complete.

#### Scenario: No entry keeps FRI-689

- **WHEN** the test suite runs after this change
- **THEN** the ledger test SHALL fail if any entry is `pending` with the id `FRI-689`

#### Scenario: Covered names exist

- **WHEN** the test suite runs
- **THEN** every `covered` entry that names a command of this change SHALL be found in the registry

#### Scenario: Every command of this change backs a ledger row

- **WHEN** the test suite runs
- **THEN** every command of this change SHALL be named by at least one `covered` ledger row, so a registry entry without a Tauri or shortcut counterpart fails the test

#### Scenario: Legacy plan commands stay classified

- **WHEN** the test suite runs
- **THEN** `submit_plan_decision` SHALL be covered by `plan.approve`, `get_plan` by `plan.get`, `save_plan` by `plan.save` and `diff_plan` by `plan.diff`, and `approve_plan` and `reject_plan` SHALL be `not_agent_facing`

### Requirement: A destructive command runs on the target its dialog showed

Every destructive command that names a target through state that can move while the dialog is open SHALL show that target in the dialog and SHALL refuse with `target_changed` when the state differs at execution: `git.push`, `git.merge`, `git.complete-merge`, `ship.run` and `pr.create` pin the HEAD commit, the current branch, `MERGE_HEAD` and, for a merge, the tip of the target branch; `git.stash.drop` pins the stash commit at the index; `file.write`, `conflict.resolve` and `openspec.write` pin the path as resolved through symlinks; `session.cleanup-merged` also pins the branch; `annotation.clear`, `spec-annotation.clear`, `task.clear-completed` and `task.delete-all` pin the set of ids they remove. The pin SHALL be taken by the precheck that builds the dialog, and the comparison SHALL run in the executor before any effect.

#### Scenario: A commit made while the push dialog is open

- **WHEN** an agent runs `git.push`, another call commits to the session branch while the dialog is open, and the user allows
- **THEN** the call SHALL fail with `target_changed` and nothing SHALL be pushed

#### Scenario: A root session changes branch while the dialog is open

- **WHEN** a session without a worktree runs `git.push` and the repository switches branch before the user allows
- **THEN** the call SHALL fail with `target_changed`

#### Scenario: Another stash arrives while the drop dialog is open

- **WHEN** an agent runs `git.stash.drop index=0` and another session stashes before the user allows
- **THEN** the dialog SHALL have shown the stash commit and message, and the call SHALL fail with `target_changed` and drop nothing

#### Scenario: A note is added while the clear dialog is open

- **WHEN** an agent runs `annotation.clear`, a note is added while the dialog is open, and the user allows
- **THEN** the dialog SHALL have shown the note count, and the call SHALL fail with `target_changed` and delete no note

#### Scenario: A symlink is repointed while the write dialog is open

- **WHEN** an agent runs `file.write` on a path that is a symlink and the link is repointed before the user allows
- **THEN** the call SHALL fail with `target_changed` and write nothing

### Requirement: Linear workspace, key and sync commands

With agent control on, the registry SHALL hold `linear.status`, `linear.validate-key`, `linear.workspaces`, `linear.add-workspace`, `linear.remove-workspace`, `linear.set-active-workspace`, `linear.sync`, `linear.teams` and `linear.select-teams`. The legacy single-key commands `linear_set_key` and `linear_clear_key` SHALL NOT be exposed: the poller reads the legacy key only when no workspace is active, and clearing it leaves the active workspace's key in place. `linear.status` SHALL return the sync state, the active workspace id, the selected team ids and `key_on_disk` of the active workspace, and SHALL NOT return a key. `key_on_disk` being `true` SHALL mean the key sits in the plaintext fallback file instead of the keyring, and the result SHALL then carry a `warning` that says so. `linear.validate-key` SHALL check the active workspace's key and return the viewer `id` and `name`, and SHALL NOT return the viewer email. `linear.add-workspace` SHALL take the key as `api_key`, and `linear.add-workspace` and `linear.remove-workspace` SHALL be destructive. `linear.add-workspace` SHALL validate the key, store it, then record the workspace, as the Tauri command does. `linear.add-workspace` is a call whose dialog cannot name the organization, because Linear identifies it only after the key is sent: the dialog SHALL say so in a `Workspace` line, and the result and the activity-log row (`args_summary`) SHALL name the organization that was added. `nergal ctl` SHALL accept `--args -` to read the JSON object from stdin, and the help of `linear.add-workspace` SHALL recommend it, so the key stays out of argv and the shell history; when stdin is a terminal it SHALL refuse with a usage error that says to pipe the JSON object, and SHALL NOT wait for input. `linear.select-teams` SHALL return `invalid_args` naming the first id that is not a team of `linear.teams`, SHALL store nothing in that case, and SHALL collapse a repeated id, so the list never holds more ids than there are teams. Every result of this change SHALL use snake_case field names, whatever the Tauri command serializes: each command SHALL return its own output type with snake_case fields (a DTO for each view that has a multi-word field), and a view whose fields are all one word (`linear.teams`, `linear.projects`, `linear.cycles`) MAY be serialized as it is; no generic key transform runs, so keys inside user content or config values are never rewritten. A call that needs a key and finds none for the active workspace SHALL return `no_linear_key`, and a comment or close-out SHALL return it before any write, so a close-out with no key neither unbinds the session nor marks the issue closed out. A comment or close-out that carries a comment or a state SHALL load the Linear client before any write, so a key that cannot be read (a locked keyring) and a state that is no longer valid for the issue SHALL return an error and write nothing: no comment, no unbind and no closed-out marker.

#### Scenario: Add a workspace

- **GIVEN** agent control is on, free mode is off and no workspace exists
- **WHEN** an agent runs `nergal ctl linear.add-workspace api_key=lin_api_example` and the user clicks "Allow"
- **THEN** the key SHALL be validated against the API, stored under the organization's entry, the workspace SHALL be recorded and become active, and the result SHALL hold the workspace row and `key_on_disk`

#### Scenario: A plaintext fallback is reported

- **GIVEN** the keyring is unavailable so the key lands in the fallback file
- **WHEN** an agent runs `nergal ctl linear.add-workspace api_key=lin_api_example`
- **THEN** the result SHALL hold `"key_on_disk":true` and a `warning` naming the fallback file

#### Scenario: The key is not in the dialog, the log or the result

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl linear.add-workspace api_key=lin_api_example`
- **THEN** the confirmation payload SHALL show `"api_key": "***"`, the activity entry `args_summary` SHALL show `"api_key":"***"`, and neither the result nor the output of `activity.list` SHALL contain `lin_api_example`

#### Scenario: The legacy key commands are not commands

- **WHEN** an agent runs `nergal ctl linear.set-key api_key=x`
- **THEN** the error reason SHALL be `unknown_command`

#### Scenario: Validate with no key

- **GIVEN** no workspace is active
- **WHEN** an agent runs `nergal ctl linear.validate-key`
- **THEN** the error reason SHALL be `no_linear_key`

#### Scenario: Validate returns no email

- **GIVEN** a valid key whose viewer has the email `ana@example.com`
- **WHEN** an agent runs `nergal ctl linear.validate-key --json`
- **THEN** the result SHALL hold `id` and `name` and SHALL NOT contain `ana@example.com`

#### Scenario: Removing a workspace asks

- **GIVEN** agent control is on, free mode is off and a workspace is stored
- **WHEN** an agent runs `nergal ctl linear.remove-workspace org_id=o1`
- **THEN** the dialog SHALL name `linear.remove-workspace` and the keyring SHALL keep the key until the user clicks "Allow"

#### Scenario: Every read result is snake_case

- **WHEN** the test suite runs each read command of this change against a fixture
- **THEN** no key of any result SHALL contain an uppercase letter

#### Scenario: Results are snake_case

- **WHEN** an agent runs `nergal ctl linear.status --json`
- **THEN** the result SHALL hold `key_on_disk` and SHALL NOT hold `keyOnDisk`

#### Scenario: Select teams validates the ids

- **GIVEN** the mirror holds team `t1` and no team `nope`
- **WHEN** an agent runs `nergal ctl linear.select-teams team_ids='["t1","nope"]'`
- **THEN** the error reason SHALL be `invalid_args`, its message SHALL name `nope`, and the stored selection SHALL not change

#### Scenario: A key from stdin

- **WHEN** a user runs `nergal ctl linear.add-workspace --args -` with `{"api_key":"lin_api_example"}` on stdin
- **THEN** the call SHALL carry that `api_key` and the key SHALL appear in no argument of the process

#### Scenario: The dialog names the organization only after Allow

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl linear.add-workspace` and the user clicks "Allow"
- **THEN** the dialog SHALL hold a `Workspace` line that says the organization is known only after Allow, and the activity entry SHALL name the added organization

#### Scenario: Sync does not ask

- **GIVEN** agent control is on, free mode is off and a workspace is active
- **WHEN** an agent runs `nergal ctl linear.sync`
- **THEN** no dialog SHALL show and the sync state SHALL become `syncing`

### Requirement: Linear read commands

The registry SHALL hold the read commands `linear.issues`, `linear.issue`, `linear.projects`, `linear.states`, `linear.cycles` and `linear.closed-out`. A command that names an issue SHALL take it as `issue`, which SHALL accept the Linear identifier (for example `FRI-690`, case-insensitive) or the internal id, and SHALL return `unknown_issue` when the mirror holds neither. The vault commands are the exception: their `issue` is the identifier of a vault note, validated by the vault note reader, and the mirror is not consulted. `linear.issues` SHALL take `{team?, state?, assignee?, query?, include_stale?, limit?}` and SHALL return at most `limit` rows (default 50, maximum 200). `linear.issue` SHALL return the same detail the issue tab shows, with comments cut as the MCP `get_tracker_task` cuts them. Every read command SHALL be non-destructive.

#### Scenario: Read by identifier

- **GIVEN** the mirror holds issue `FRI-690` with the internal id `abc-1`
- **WHEN** an agent runs `nergal ctl linear.issue issue=fri-690 --json`
- **THEN** the result SHALL hold `"id":"abc-1"` and `"identifier":"FRI-690"`

#### Scenario: Unknown issue

- **WHEN** an agent runs `nergal ctl linear.issue issue=FRI-999999`
- **THEN** the error reason SHALL be `unknown_issue`

#### Scenario: List is bounded

- **GIVEN** the mirror holds 300 issues
- **WHEN** an agent runs `nergal ctl linear.issues limit=500`
- **THEN** the error reason SHALL be `invalid_args`, and with `limit=200` the result SHALL hold 200 rows

### Requirement: Linear session binding and prompt commands

The registry SHALL hold `linear.bind`, `linear.unbind`, `linear.pin`, `linear.unpin`, `linear.compose-prompt`, `linear.send-issue`, `linear.reinject` and `linear.spawn-worktree`. `linear.bind`, `linear.unbind`, `linear.pin` and `linear.unpin` take `session_id` and `issue` and SHALL change the session's issue binding or pin list as the Tauri commands do. `linear.compose-prompt` SHALL return the composed block that the UI shows before a send. `linear.send-issue` SHALL deliver that block to a live session and submit it, only when the agent is ready (the rule of `session.send`), and SHALL be destructive when the target runs with bypassed permissions. `linear.reinject` SHALL paste the block without submitting and SHALL be non-destructive; into a session other than the caller's it SHALL apply the readiness rules of `session.send` (`not_ready` when the agent is busy or the user has a draft in its input). `linear.spawn-worktree` SHALL create a worktree session whose first prompt is the composed issue block and SHALL bind the issue to it; it SHALL follow the rules, limits and destructive predicate of `session.create-worktree`. Every composed block SHALL pass through the PTY sanitizer before delivery. The precheck of `linear.send-issue` and `linear.spawn-worktree` SHALL return the resolved issue id and the composed block as the pin, and the executor SHALL deliver that block without resolving or composing again, so the text delivered is the text the dialog showed even when a sync or a teammate changes the issue after the click. A block longer than 16 000 characters SHALL return `invalid_args` with a hint of the command's own, never an error that names `prompt`. Both commands SHALL refresh the open Linear panel on success.

#### Scenario: Send an issue to a ready session

- **GIVEN** session `S1` is live and its agent is ready, and the mirror holds `FRI-690`
- **WHEN** an agent runs `nergal ctl linear.send-issue session_id=S1 issue=FRI-690`
- **THEN** the sanitized block SHALL be pasted into `S1` and submitted once, and the result SHALL hold `"delivered":true`

#### Scenario: Target is busy

- **GIVEN** session `S1` is live and its agent is mid-turn
- **WHEN** an agent runs `nergal ctl linear.send-issue session_id=S1 issue=FRI-690`
- **THEN** the error reason SHALL be `not_ready` and nothing SHALL be pasted

#### Scenario: Send into a bypassed session asks

- **GIVEN** agent control is on, free mode is off and `S1` runs with the `bypass` preset
- **WHEN** an agent runs `nergal ctl linear.send-issue session_id=S1 issue=FRI-690`
- **THEN** a dialog SHALL show before anything is pasted

#### Scenario: The delivered text is the text the dialog showed

- **GIVEN** agent control is on, free mode is off and `S1` runs with the `bypass` preset
- **WHEN** an agent runs `nergal ctl linear.send-issue session_id=S1 issue=FRI-690` and the description of `FRI-690` changes in the mirror before the user clicks "Allow"
- **THEN** the block pasted into `S1` SHALL hold the description the dialog showed, and the same SHALL hold for the first prompt of `linear.spawn-worktree`

#### Scenario: Reinject into a busy session waits

- **GIVEN** session `S2` is live and its agent is mid-turn
- **WHEN** an agent in session `S1` runs `nergal ctl linear.reinject session_id=S2 issue=FRI-690`
- **THEN** the error reason SHALL be `not_ready` and nothing SHALL be pasted

#### Scenario: Reinject does not submit

- **GIVEN** session `S1` is live
- **WHEN** an agent runs `nergal ctl linear.reinject session_id=S1 issue=FRI-690`
- **THEN** the block SHALL be pasted into `S1` without an Enter, and no dialog SHALL show

#### Scenario: Spawn a worktree with an issue

- **GIVEN** agent control is on, workspace `W1` is a git repository and the mirror holds `FRI-690`
- **WHEN** an agent runs `nergal ctl linear.spawn-worktree workspace_id=W1 issue=FRI-690`
- **THEN** a worktree session SHALL start in `W1` with the composed block as its first prompt, `FRI-690` SHALL be bound to it, and the result SHALL hold its `session_id`

#### Scenario: Spawn with an escalation input asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl linear.spawn-worktree workspace_id=W1 issue=FRI-690 permission_preset=bypass`
- **THEN** a dialog SHALL show before the worktree is created

### Requirement: Linear field writes

The registry SHALL hold `linear.set-state`, `linear.mark-duplicate`, `linear.set-assignee`, `linear.set-cycle`, `linear.mark-closed-out` and `linear.unmark-closed-out`. `linear.set-state` SHALL take `{issue, state}` where `state` is a workflow state name of the issue's team (case-insensitive) or its id, and SHALL return `unknown_state` when the team has no such non-synthetic state. `linear.set-assignee` SHALL take `{issue, assignee}` where `assignee` is a user id, the word `me`, or `null` to unassign; `me` SHALL resolve to the viewer id and SHALL return `viewer_unknown` when the mirror has none, never unassigning. `linear.set-cycle` SHALL take `{issue, cycle}` with `null` removing the issue from its cycle. `linear.mark-duplicate` SHALL take `{issue, canonical, state}`. These writes SHALL run through the same registry-guarded path as the UI (provisional record before the API call, cleared on failure) and SHALL be non-destructive.

#### Scenario: Set the state by name

- **GIVEN** agent control is on, free mode is off and team `RR` has the state `In Progress`
- **WHEN** an agent runs `nergal ctl linear.set-state issue=FRI-1 state="In Progress"`
- **THEN** no dialog SHALL show and the issue SHALL move to that state through `issueUpdate`

#### Scenario: Unknown state

- **WHEN** an agent runs `nergal ctl linear.set-state issue=FRI-1 state="Nope"`
- **THEN** the error reason SHALL be `unknown_state` and no API call SHALL start

#### Scenario: Assign to me without a viewer

- **GIVEN** the mirror has no viewer id
- **WHEN** an agent runs `nergal ctl linear.set-assignee issue=FRI-1 assignee=me`
- **THEN** the error reason SHALL be `viewer_unknown` and the assignee SHALL NOT change

#### Scenario: Failed write clears the provisional record

- **GIVEN** the Linear API rejects the update
- **WHEN** an agent runs `nergal ctl linear.set-state issue=FRI-1 state="Done"`
- **THEN** the error reason SHALL be `failed` and the registry entry for that issue field SHALL be cleared

### Requirement: Comments and close-out replace the closure token under agent control

`linear.comment` SHALL take `{issue, text}` and `linear.close-out` SHALL take `{session_id?, issue, state?, comment?}`. Both SHALL be destructive with rule `always`, and the confirmation dialog SHALL show the whole text (see "Confirmation shows the whole text"). `session_id` of `linear.close-out` SHALL default to the caller's own session; the command SHALL return `session_required` when there is none, and `session_not_bound` when that session is not bound to the issue, before any dialog. Each SHALL request and spend the closure token inside the one call, with the same validation, sanitizing, write order (state, then comment, then local close-out) and result shape as `linear_request_comment_token`, `linear_request_closure_token` and `linear_execute_gated_write`. No token SHALL appear in the arguments, the result, the log or the dialog. The dialog of both SHALL name the active workspace in a `Workspace` line, and the precheck SHALL return the resolved issue id, the active workspace and, for `linear.close-out`, the resolved state id as the pin: the executor SHALL use that pin and SHALL return `changed` and write nothing when the active workspace is no longer the pinned one. With free mode off the one-click confirmation SHALL replace the human token step: the call SHALL NOT run before the user clicks "Allow". With free mode on the call SHALL run with no dialog. For `linear.comment`, a text that is blank or longer than 10 000 characters SHALL return `invalid_args` before any dialog. For `linear.close-out`, a blank `comment` SHALL mean no comment, as in the human flow (`linear_request_closure_token`), and one longer than 10 000 characters SHALL return `invalid_args`. The Tauri commands and the MCP path SHALL keep requiring a token from the human flow, unchanged. The result SHALL carry the outcome of each half in the serialized shape of `linear_execute_gated_write` (`{"status":"posted","id":...}`, `{"status":"uncertain"}`, `{"status":"failed"}`), and a comment outcome of `uncertain` SHALL be followed by `linear.verify-comment`. The result SHALL include `posted_at`, the exact timestamp the core used when it posted (`verify_comment_landed` matches within 5 seconds), and `comment_sent`, the sanitized text that was actually posted (the sanitizer inserts a zero-width space after `@word`), and `linear.verify-comment` SHALL take that `posted_at` and SHALL compare against the sanitized form of the body it receives, so a comment with a mention is never reported as missing.

#### Scenario: A workspace switch after the dialog is refused

- **GIVEN** agent control is on, free mode is off and workspace `o1` is active
- **WHEN** an agent runs `nergal ctl linear.comment issue=ENG-12 text=ok` and the active workspace becomes `o2` before the user clicks "Allow"
- **THEN** the error reason SHALL be `changed` and nothing SHALL be posted

#### Scenario: A close-out with no key writes nothing

- **GIVEN** no key is usable for the active workspace and the session is bound to `FRI-1`
- **WHEN** an agent runs `nergal ctl linear.close-out issue=FRI-1 comment=done`
- **THEN** the error reason SHALL be `no_linear_key`, the session SHALL stay bound and `FRI-1` SHALL not be marked closed out

#### Scenario: Comment asks with free mode off

- **GIVEN** agent control is on, free mode is off and the mirror holds `FRI-1`
- **WHEN** an agent runs `nergal ctl linear.comment issue=FRI-1 text=<a 9 000-character comment>`
- **THEN** the `ctl:confirm` payload SHALL hold the command, the issue and all 9 000 characters of the text, and no comment SHALL be posted before the user clicks "Allow"

#### Scenario: Allow posts once

- **GIVEN** the dialog of the previous scenario is open
- **WHEN** the user clicks "Allow"
- **THEN** exactly one comment SHALL be posted, the result SHALL hold `"comment":{"status":"posted"}` and no `token` field, and the activity entry SHALL have confirmation `confirmed`

#### Scenario: Deny posts nothing

- **GIVEN** the dialog is open
- **WHEN** the user clicks "Deny"
- **THEN** the error reason SHALL be `confirmation_denied` and no comment SHALL be posted

#### Scenario: Free mode runs without a dialog

- **GIVEN** agent control and free mode are on
- **WHEN** an agent runs `nergal ctl linear.comment issue=FRI-1 text="ok"`
- **THEN** no dialog SHALL show, one comment SHALL be posted, and the activity entry SHALL have confirmation `free_mode`

#### Scenario: Close out unbinds and marks

- **GIVEN** session `S1` is bound to `FRI-1`, agent control and free mode are on
- **WHEN** an agent runs `nergal ctl linear.close-out session_id=S1 issue=FRI-1 state=Done comment="Done"`
- **THEN** the state SHALL be written first, the comment second, `S1` SHALL be unbound from `FRI-1`, the pin SHALL be dropped, and `closed_out` SHALL be `true`

#### Scenario: Blank comment never opens a dialog

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl linear.comment issue=FRI-1 text="   "`
- **THEN** the error reason SHALL be `invalid_args` and no dialog SHALL show

#### Scenario: The human path still needs a token

- **WHEN** the frontend calls `linear_execute_gated_write` with a token that no request command issued
- **THEN** the call SHALL fail and write nothing, as before this change

#### Scenario: Uncertain comment can be verified

- **GIVEN** the comment API call timed out and the result holds `"comment":{"status":"uncertain"}`
- **WHEN** an agent runs `nergal ctl linear.verify-comment issue=FRI-1 body="ok" posted_at=<the posted_at of the result>`
- **THEN** the result SHALL hold `landed` as `true` or `false` from a fresh read of the issue comments, and a comment that was posted SHALL verify as `true` with the `posted_at` the post returned

#### Scenario: A mention does not defeat the verify

- **GIVEN** a posted comment `thanks @ana` is stored with a zero-width space after the `@`
- **WHEN** an agent runs `nergal ctl linear.verify-comment issue=FRI-1 body="thanks @ana" posted_at=1765000000`
- **THEN** the result SHALL hold `"landed":true`

#### Scenario: Close-out without a bound session

- **GIVEN** session `S1` is not bound to `FRI-1`
- **WHEN** an agent runs `nergal ctl linear.close-out session_id=S1 issue=FRI-1`
- **THEN** the error reason SHALL be `session_not_bound`, no dialog SHALL show and nothing SHALL be written

#### Scenario: External caller without a session

- **GIVEN** a terminal outside Nergal runs the command
- **WHEN** it runs `nergal ctl linear.close-out issue=FRI-1`
- **THEN** the error reason SHALL be `session_required`

### Requirement: Linear vault notes

The registry SHALL hold `linear.vault-list`, `linear.vault-read` and `linear.vault-write`. `linear.vault-list` SHALL take `{workspace_id}` and return the exported issue notes with, for each, `id`, `project_dir` and `hash`. `linear.vault-read` SHALL take `{workspace_id, project_dir, issue}` and return the note body, `editable` and the current `hash`. `linear.vault-write` SHALL take `{workspace_id, project_dir, issue, body, expected_hash}`, SHALL be destructive with rule `always`, and SHALL replace only the body of the note of a vault issue (not of a live mirror issue). It SHALL return `note_changed` and write nothing when `expected_hash` is not the current hash, and the dialog SHALL show the whole body (see "Confirmation shows the whole text"). Every note path (list, read and write) SHALL pass "Vault file access rules" (`vault::resolve`, in `Read` mode for list and read and in `Write` mode for write) before it is read or written, so a `Projects` folder or a project folder that is a link out of the vault, a protected folder and an agent configuration folder are refused with `path_denied`. `linear.vault-write` SHALL run on the effect thread and SHALL write without following a link in any component of the path (a temporary file in the folder of the note, then `renameat`), so a folder swapped for a link after the check returns `path_denied` and leaves the target untouched; a vault folder behind a link the user chose keeps working because the walk starts at the canonical root. `linear.vault-read` and `linear.vault-list` SHALL open each note through the same no-follow walk, so a folder swapped for a link after the check is refused with `path_denied` (read) or skipped (list).

#### Scenario: Write the body of a vault note

- **GIVEN** agent control is on, free mode is off, the vault holds a note for `FRI-300` that the mirror no longer lists, and `linear.vault-read` returned its hash `h1`
- **WHEN** an agent runs `nergal ctl linear.vault-write workspace_id=W1 project_dir=Alpha issue=FRI-300 body="new text" expected_hash=h1` and the user clicks "Allow"
- **THEN** the note body SHALL hold `new text` and its frontmatter SHALL be unchanged

#### Scenario: A concurrent edit is not overwritten

- **GIVEN** the note changed in Obsidian after the read returned `h1`
- **WHEN** an agent runs the write with `expected_hash=h1`
- **THEN** the error reason SHALL be `note_changed` and the file SHALL keep the Obsidian edit

#### Scenario: Live issues are not writable through the vault

- **GIVEN** the mirror lists `FRI-1` as a live issue
- **WHEN** an agent runs `nergal ctl linear.vault-write workspace_id=W1 project_dir=Alpha issue=FRI-1 body="x" expected_hash=h`
- **THEN** the error reason SHALL be `failed` and no file SHALL change

#### Scenario: A Projects folder that is a link out of the vault

- **GIVEN** `<vault>/Projects` is a link to a folder outside the vault that holds `X/Linear/FRI-9.md`
- **WHEN** an agent runs `linear.vault-list`, `linear.vault-read project_dir=X issue=FRI-9` or `linear.vault-write` on it
- **THEN** each error reason SHALL be `path_denied` and the file SHALL not change

#### Scenario: A folder swapped for a link after the check

- **GIVEN** the check of `linear.vault-write` passed for `Projects/Alpha/Linear/FRI-9.md`
- **WHEN** `Projects/Alpha/Linear` becomes a link to another folder before the write
- **THEN** the error reason SHALL be `path_denied` and no file in the other folder SHALL change

#### Scenario: A project directory that escapes the vault

- **WHEN** an agent runs `nergal ctl linear.vault-read workspace_id=W1 project_dir=../../etc issue=FRI-300`
- **THEN** the error reason SHALL be `path_denied`

### Requirement: Vault file access rules

Every ctl command that reads or writes a vault file (`obsidian.read-note`, `obsidian.pin`, `obsidian.reinject-note`, `obsidian.create-project-note`, `obsidian.quick-capture`, `linear.vault-read`, `linear.vault-write`) SHALL resolve the target to its canonical path and SHALL require that path to be inside the canonical vault root of the workspace or session. It SHALL require the file extension `.md`, SHALL refuse any path with a `.obsidian` or `.git` component, and SHALL refuse a target, or a vault root, that is inside a protected root of agent file access (the Nergal config and data directories, the IPC directory, and the agent, SSH and config directories of the user), SHALL refuse a canonical root or target whose first component below the user's home directory is a dot-entry (for example `~/.agents`, `~/.codex` or `~/.local`), whatever the root is, and SHALL refuse a vault root that contains a protected root (a vault root of the home directory or `/` is refused for every ctl vault command). The check SHALL be the one of `resolve_confined`, with the `.md` (note files only), `.obsidian` and `.git` rules added, and with FRI-689's refusal of project-local agent config below the vault root (`.claude/`, `.codex/`, `.agents/`, `AGENTS.md`, `CLAUDE.md`, `.mcp.json`). A refusal SHALL return `path_denied` with no read and no write. A symlink inside the vault that points outside SHALL be refused.

#### Scenario: Traversal is refused

- **GIVEN** the vault root is `/srv/vault`
- **WHEN** an agent runs `nergal ctl obsidian.read-note workspace_id=W1 path=/srv/vault/../etc/passwd`
- **THEN** the error reason SHALL be `path_denied`

#### Scenario: Plugin settings are not notes

- **GIVEN** the vault holds `.obsidian/plugins/x/data.json`
- **WHEN** an agent runs `nergal ctl obsidian.read-note workspace_id=W1 path=/srv/vault/.obsidian/plugins/x/data.json`
- **THEN** the error reason SHALL be `path_denied`

#### Scenario: Symlink out of the vault

- **GIVEN** `/srv/vault/Link.md` is a symlink to a file outside the vault
- **WHEN** an agent runs `nergal ctl obsidian.read-note workspace_id=W1 path=/srv/vault/Link.md`
- **THEN** the error reason SHALL be `path_denied`

#### Scenario: A dot-directory vault root is refused

- **GIVEN** the vault root of `W1` is `HOMEDIR/.agents`
- **WHEN** an agent runs `nergal ctl obsidian.quick-capture workspace_id=W1 text=x` and `obsidian.config-set` with that root
- **THEN** the error reason SHALL be `path_denied` and no file SHALL be written

#### Scenario: Vault root that contains a protected root

- **GIVEN** the vault root of `W1` is the user's home directory and the home directory holds `.claude/x.md`
- **WHEN** an agent runs `nergal ctl obsidian.read-note workspace_id=W1 path=<home>/.claude/x.md`
- **THEN** the error reason SHALL be `path_denied`

#### Scenario: Vault root inside a protected root

- **GIVEN** the vault root of `W1` is the user's SSH directory
- **WHEN** an agent runs `nergal ctl obsidian.read-note workspace_id=W1` with any note path
- **THEN** the error reason SHALL be `path_denied`

#### Scenario: Plain note is readable

- **GIVEN** `/srv/vault/Projects/Alpha.md` exists inside the vault
- **WHEN** an agent runs `nergal ctl obsidian.read-note workspace_id=W1 path=/srv/vault/Projects/Alpha.md`
- **THEN** the result SHALL hold the note body

### Requirement: Scratchpad commands

The registry SHALL hold `scratchpad.path`, `scratchpad.tabs`, `scratchpad.read`, `scratchpad.write`, `scratchpad.create`, `scratchpad.close`, `scratchpad.restore`, `scratchpad.geometry` and `scratchpad.set-geometry`, and one internal frontend row `scratchpad.editors` (`public: false`, not listed by `help`) that returns the tab ids that have a mounted editor. `scratchpad.read` SHALL return the content and its `hash`. `scratchpad.write` SHALL take `{tab_id, content, mode?, expected_hash?}` with `mode` of `append` (default) or `replace`; `replace` SHALL be destructive and `append` SHALL NOT. A call with `expected_hash` that is not the current hash SHALL return `tab_changed` and write nothing. An open editor keeps its own buffer and autosaves it, so a write to a note that has a mounted editor would be overwritten: `scratchpad.write` SHALL ask `scratchpad.editors` first, which returns the tab ids with a mounted editor and the tab ids with unsaved edits. It SHALL return `note_open` for a mounted tab, with the hint to switch to another scratchpad tab or close the scratchpad panel and retry, and `note_dirty` for a tab with unsaved edits, with the hint that the user has unsaved work in it; no hint SHALL suggest closing a tab. Only the answer `frontend_unavailable` makes the check pass, because no editor exists; `frontend_timeout` or any other failure SHALL refuse with `note_open`, because the window is alive and may have the editor mounted. A ctl write SHALL NOT record itself as the editor's own write, so the watcher emits `scratchpad:tab-changed` and `stores/scratchpad.ts` refreshes the clean cached buffer even while the panel is closed; a reopened panel therefore shows the agent's text and the 300 ms autosave never writes the old buffer back. An append whose result would exceed 1 MiB (the limit that hides a note from the panel and from `scratchpad.read`) SHALL return `invalid_args` and write nothing, and so SHALL a replace over that size. `scratchpad.close` SHALL be non-destructive because `scratchpad.restore` undoes it, and SHALL ask `scratchpad.editors` like `scratchpad.write` and return `note_open` (or `note_dirty`) for a note an editor holds, because the editor would autosave the note back. `scratchpad.set-geometry` SHALL accept only the panel ids that have a saved geometry (`scratchpad`, `quick-capture`, `browser-v4`, `linear-issue-detail`, `linear-vault-detail`, `clickup-task-detail`) and SHALL store an opacity of at least 0.3. `scratchpad.cleanup` SHALL NOT be a command: `scratchpad_cleanup_tmps` removes the temporary files of atomic writes and runs at startup, and running it at any time could delete the temporary file of a write in flight; its ledger row is `not_agent_facing`. A `tab_id` that is not a scratchpad tab SHALL return `unknown_tab`. The scratchpad path SHALL stay settable only through `settings.set`. `scratchpad.create`, `scratchpad.close`, `scratchpad.restore` and `scratchpad.set-geometry` SHALL refresh the open panel (see "Mutations refresh the open UI"). The `replace` dialog SHALL show the whole new content (see "Confirmation shows the whole text").

#### Scenario: Append does not ask

- **GIVEN** agent control is on, free mode is off and tab `t1` holds `a`
- **WHEN** an agent runs `nergal ctl scratchpad.write tab_id=t1 content=b`
- **THEN** no dialog SHALL show and the tab SHALL hold `ab`

#### Scenario: Replace asks

- **GIVEN** agent control is on, free mode is off and tab `t1` holds `a`
- **WHEN** an agent runs `nergal ctl scratchpad.write tab_id=t1 content=b mode=replace`
- **THEN** a dialog SHALL show and the tab SHALL keep `a` until the user clicks "Allow"

#### Scenario: A write to an open note is refused

- **GIVEN** tab `t1` has a mounted editor
- **WHEN** an agent runs `nergal ctl scratchpad.write tab_id=t1 content=b`
- **THEN** the error reason SHALL be `note_open`, the hint SHALL NOT name `tab.close` or `scratchpad.close`, and the file SHALL be unchanged

#### Scenario: A dirty tab is refused

- **GIVEN** tab `t1` has unsaved edits
- **WHEN** an agent runs `nergal ctl scratchpad.write tab_id=t1 content=b`
- **THEN** the error reason SHALL be `note_dirty` and the file SHALL be unchanged

#### Scenario: Closing a note that an editor shows is refused

- **GIVEN** tab `t1` has a mounted editor
- **WHEN** an agent runs `nergal ctl scratchpad.close tab_id=t1`
- **THEN** the error reason SHALL be `note_open` and the note SHALL stay where it is

#### Scenario: Set-geometry refuses an unknown panel

- **WHEN** an agent runs `nergal ctl scratchpad.set-geometry panel_id=made-up geometry_json={} opacity=0.9`
- **THEN** the error reason SHALL be `invalid_args` and nothing SHALL be stored

#### Scenario: Set-geometry never stores an invisible opacity

- **WHEN** an agent sets `opacity` to `0` for `scratchpad`
- **THEN** the stored and returned opacity SHALL be `0.3`

#### Scenario: A frontend timeout refuses

- **GIVEN** the editors query times out
- **WHEN** an agent runs `nergal ctl scratchpad.write tab_id=t1 content=b`
- **THEN** the error reason SHALL be `note_open`

#### Scenario: A write to a cached closed tab shows after reopening

- **GIVEN** tab `t1` was opened earlier so its text is cached, and the scratchpad panel is closed
- **WHEN** an agent writes `b` through `scratchpad.write` and the user reopens the panel
- **THEN** the editor SHALL show the new text and no autosave SHALL restore the old text

#### Scenario: A write to a closed note works

- **GIVEN** tab `t1` has no mounted editor and holds `a`
- **WHEN** an agent runs `nergal ctl scratchpad.write tab_id=t1 content=b`
- **THEN** the tab SHALL hold `ab`

#### Scenario: An append over the size limit is refused

- **GIVEN** tab `t1` holds 1 048 000 bytes
- **WHEN** an agent appends 1 000 bytes
- **THEN** the error reason SHALL be `invalid_args` and the tab SHALL keep its content

#### Scenario: A stale hash is refused

- **GIVEN** `scratchpad.read tab_id=t1` returned hash `h1` and the tab changed since
- **WHEN** an agent runs `nergal ctl scratchpad.write tab_id=t1 content=b mode=replace expected_hash=h1`
- **THEN** the error reason SHALL be `tab_changed` and the tab SHALL keep its content

#### Scenario: Close and restore

- **GIVEN** tab `t1` exists
- **WHEN** an agent runs `scratchpad.close tab_id=t1` and then `scratchpad.restore tab_id=t1`
- **THEN** no dialog SHALL show and the tab SHALL be listed again with its content

#### Scenario: Unknown tab

- **WHEN** an agent runs `nergal ctl scratchpad.read tab_id=missing`
- **THEN** the error reason SHALL be `unknown_tab`

### Requirement: AI summary commands and API key secrecy

The registry SHALL hold `summary.get`, `summary.set`, `summary.set-project-disabled`, `summary.set-api-key` and `summary.clear-api-key`. `summary.get` SHALL return the backend, command, base URL, model, `has_api_key` and the disabled projects, and SHALL NOT return the key. `summary.set` SHALL take `{backend, agent_command?, api_base_url?, api_model?}`, SHALL merge (a field that is absent keeps its value, so `backend=off` keeps `agent_command`, `api_base_url` and `api_model`), and SHALL be destructive when `backend` is not `off` or when `agent_command` or `api_base_url` is a non-null value, because the call can run a command or send transcripts to an endpoint. `summary.set-project-disabled` SHALL have rule `depends`: it SHALL be destructive when `disabled` is `false`, because that opts a project back in to sending transcripts. `summary.set-api-key` SHALL take `api_key`, SHALL be destructive with rule `always`, and SHALL store the key in the keyring only. `summary.clear-api-key` SHALL be non-destructive. The key SHALL never be written to the config file, the activity log, a dialog, a result, or `settings.get`. A value of the wrong type in `summary.set` or `summary.set-project-disabled` (a number for `agent_command`, `api_base_url` or `api_model`, a text for `disabled`) SHALL return `invalid_args` before any dialog.

#### Scenario: The key never leaves the keyring

- **GIVEN** agent control and free mode are on
- **WHEN** an agent runs `nergal ctl summary.set-api-key api_key=sk-example-123` and then `nergal ctl settings.get --json` and `nergal ctl activity.list --json`
- **THEN** none of the outputs SHALL contain `sk-example-123`, and the config file SHALL NOT contain it

#### Scenario: Get reports only presence

- **GIVEN** a key is stored
- **WHEN** an agent runs `nergal ctl summary.get --json`
- **THEN** the result SHALL hold `"has_api_key":true` and no key field

#### Scenario: Turning summaries on asks

- **GIVEN** agent control is on, free mode is off and the backend is `off`
- **WHEN** an agent runs `nergal ctl summary.set backend=agent_cli`
- **THEN** a dialog SHALL show before the backend changes

#### Scenario: Turning summaries off does not ask

- **GIVEN** the backend is `agent_cli`
- **WHEN** an agent runs `nergal ctl summary.set backend=off`
- **THEN** no dialog SHALL show and the backend SHALL be `off`

#### Scenario: Turning summaries off keeps the rest

- **GIVEN** the backend is `agent_cli` with `agent_command` `sumcmd`
- **WHEN** an agent runs `nergal ctl summary.set backend=off`
- **THEN** `summary.agent_command` SHALL still be `sumcmd`

#### Scenario: Opting a project back in asks

- **GIVEN** agent control is on, free mode is off and `/work/app` is disabled
- **WHEN** an agent runs `nergal ctl summary.set-project-disabled project_path=/work/app disabled=false`
- **THEN** a dialog SHALL show and the project SHALL stay disabled until the user clicks "Allow"

#### Scenario: Project opt-out canonicalizes the path

- **GIVEN** the project `/work/app` has a symlink `/work/link` to it
- **WHEN** an agent runs `nergal ctl summary.set-project-disabled project_path=/work/link disabled=true`
- **THEN** `disabled_projects` SHALL hold the canonical path `/work/app`

### Requirement: Agent commands

The registry SHALL hold `agent.list`, `agent.rescan`, `agent.resolve`, `agent.overrides` and `agent.override-set`. `agent.list` SHALL return the registered agents with detection status, capabilities and permission presets. `agent.resolve` SHALL take `{project_path}` and return the agent id by the priority `agent_overrides[project] > default_agent > claude-code`, through the resolver the session launcher uses, so it never reports an id that cannot start (a stale or malformed `default_agent` falls through to `claude-code`). `agent.override-set` SHALL take `{project_path, agent}` with `agent` of `null` to remove the override, SHALL return `path_not_absolute` for a relative `project_path` before it changes anything, and SHALL return `unknown_agent` for an id that no adapter registers. `agent.rescan` SHALL run the same rescan as the Settings button. The key `default_agent` SHALL reject an unregistered id with `invalid_args`, through the existing default-agent check of `settings.set`. These commands SHALL be non-destructive.

#### Scenario: Override a project

- **GIVEN** agent control is on and `codex` is a registered agent
- **WHEN** an agent runs `nergal ctl agent.override-set project_path=/work/app agent=codex` and then `nergal ctl agent.resolve project_path=/work/app`
- **THEN** the second result SHALL hold `"agent":"codex"`

#### Scenario: Unknown agent

- **WHEN** an agent runs `nergal ctl agent.override-set project_path=/work/app agent=nope`
- **THEN** the error reason SHALL be `unknown_agent` and `agent_overrides` SHALL NOT change

#### Scenario: A malformed default agent resolves to the launcher's agent

- **GIVEN** `default_agent` holds `Claude-Code`, which is not a valid agent id
- **WHEN** an agent runs `nergal ctl agent.resolve project_path=/work/app`
- **THEN** the result SHALL hold `"agent":"claude-code"`

#### Scenario: A relative project path is refused

- **WHEN** an agent runs `nergal ctl agent.override-set project_path=app agent=codex`
- **THEN** the error reason SHALL be `path_not_absolute` and `agent_overrides` SHALL NOT change

#### Scenario: Default agent is validated

- **WHEN** an agent runs `nergal ctl settings.set key=default_agent value='"nope"'`
- **THEN** the error reason SHALL be `invalid_args` and `default_agent` SHALL NOT change

#### Scenario: Remove an override

- **GIVEN** `/work/app` has an override
- **WHEN** an agent runs `nergal ctl agent.override-set project_path=/work/app agent=null`
- **THEN** `agent.overrides` SHALL no longer list `/work/app`

### Requirement: Hook setup commands

The registry SHALL hold `hooks.status`, `hooks.setup` and `hooks.setup-codex`. `hooks.status` SHALL return the Claude Code and Codex hook status and SHALL be non-destructive. `hooks.setup` and `hooks.setup-codex` SHALL be destructive with rule `always`, because they rewrite the settings file of another program with commands that run on every event. Each SHALL run the logic of `setup_hooks` and `setup_codex_hooks`.

#### Scenario: Setup asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl hooks.setup`
- **THEN** a dialog SHALL show and the Claude Code settings file SHALL stay unchanged until the user clicks "Allow"

#### Scenario: Status does not ask

- **WHEN** an agent runs `nergal ctl hooks.status --json`
- **THEN** no dialog SHALL show and the result SHALL hold the keys `claude` and `codex`

### Requirement: Updater, diagnostics and provider status commands

The registry SHALL hold `updater.check`, `updater.release-notes`, `updater.download`, `updater.downloaded`, `system.health`, `system.diagnostics` and `provider.status`. `updater.download` SHALL take `{asset}`, the name of an asset from the last `updater.check` result, SHALL NOT accept a URL, SHALL be destructive with rule `always`, SHALL return `unknown_asset` for a name that result does not hold, and SHALL pin the `{name, url, size}` of the asset the dialog showed and return `target_changed` without downloading when a later `updater.check` replaced it before the executor ran. `updater.check`, `updater.release-notes`, `updater.downloaded`, `system.health`, `system.diagnostics` and `provider.status` SHALL be non-destructive reads. `system.diagnostics` SHALL return the same bundle as the Settings button with the user's home directory replaced by `~` and secrets masked in every shape: `name=value`, `name: value`, a name without separator (`apikey=`, `accesstoken=`), JSON `"name":"value"` with plain or escaped quotes, a quoted value with spaces masked whole, `Authorization` headers quoted or not with the scheme word kept and the credential masked (`Bearer`, `Basic`, `token`), a bare `bearer <token>`, and bare `lin_api_`, `sk-`, `ghp_` and `github_pat_` tokens. It SHALL read only the last 262144 bytes of the log, so a very large log cannot exhaust memory. `provider.status` SHALL take `{provider}` of `claude` or `openai`, and SHALL return `unknown_provider` for another value. Installing an update, revealing a download and opening the log file SHALL stay human-only.

#### Scenario: Download needs a checked asset

- **GIVEN** no `updater.check` ran in this app session
- **WHEN** an agent runs `nergal ctl updater.download asset=Nergal_0.6.0_amd64.deb`
- **THEN** the error reason SHALL be `unknown_asset` and nothing SHALL download

#### Scenario: Download asks

- **GIVEN** agent control is on, free mode is off and `updater.check` listed `Nergal_0.6.0_amd64.deb`
- **WHEN** an agent runs `nergal ctl updater.download asset=Nergal_0.6.0_amd64.deb`
- **THEN** a dialog SHALL show before any byte downloads

#### Scenario: Download over MCP reaches the dialog

- **GIVEN** the MCP call budget is 120 seconds, free mode is off, `updater.check` listed the asset and the scripted download takes longer than the budget left after Allow
- **WHEN** an agent calls `updater.download` through the MCP `ctl` tool
- **THEN** the dialog SHALL open, and after Allow the answer SHALL be `still_running` while the download finishes in the background; with a download that ends inside the budget the answer SHALL be the result

#### Scenario: Diagnostics hide the home directory

- **GIVEN** the log tail holds the line `opened HOMEDIR/work`
- **WHEN** an agent runs `nergal ctl system.diagnostics`
- **THEN** the result SHALL contain `~/work` and SHALL NOT contain the home directory path

#### Scenario: Diagnostics mask secrets

- **GIVEN** the log tail holds the line `auth token=abc123 ok`
- **WHEN** an agent runs `nergal ctl system.diagnostics`
- **THEN** the result SHALL contain `token=***` and SHALL NOT contain `abc123`

#### Scenario: Diagnostics mask the other shapes

- **GIVEN** the log tail holds `token: abc123`, `{"api_key":"abc123"}`, `Authorization: Bearer abc123` and a bare `ghp_abc123def`
- **WHEN** an agent runs `nergal ctl system.diagnostics`
- **THEN** the result SHALL NOT contain `abc123` or `ghp_abc123def`

#### Scenario: Diagnostics mask quoted and scheme forms

- **GIVEN** the log tail holds `{"Authorization":"Bearer abc123"}`, `Authorization: token abc123`, `password: "two words"` and `\"api_key\":\"abc123\"`
- **WHEN** an agent runs `nergal ctl system.diagnostics`
- **THEN** the result SHALL NOT contain `abc123`, `two` or `words`, and SHALL contain `Authorization: token ***`

#### Scenario: Diagnostics read only the tail of a large log

- **GIVEN** the log holds 1 000 000 bytes
- **WHEN** an agent runs `nergal ctl system.diagnostics`
- **THEN** at most the last 262144 bytes of the log SHALL be read and the first line of that window, which the cap may have cut, SHALL be dropped

#### Scenario: A replaced asset is not downloaded

- **GIVEN** the dialog of `updater.download` showed an asset and a later `updater.check` replaced the asset list before the user clicked "Allow"
- **WHEN** the user clicks "Allow"
- **THEN** the error reason SHALL be `target_changed` and nothing SHALL download

#### Scenario: Unknown provider

- **WHEN** an agent runs `nergal ctl provider.status provider=nope`
- **THEN** the error reason SHALL be `unknown_provider`

### Requirement: An agent can restart Nergal

The registry SHALL hold `app.restart`, which takes no arguments and restarts Nergal through the same restart path as the "Relaunch" button of the updater (Tauri `request_restart`). Its rule SHALL be `always`. Its dialog SHALL show the line `Live sessions: <n>`, the number of sessions with a live agent terminal, and the line `Effect: every live session terminal ends and the agents in it stop`. After "Allow" (or with free mode on, without a dialog) the command SHALL return `ok` with `{"restarting": true}`, SHALL write its activity row like any other call, and SHALL then ask the frontend to save its pending session deletes and its layout. It SHALL start the restart when the frontend reports that it saved them, but not earlier than 1 second after it returns (so the activity row is stored and the result reaches the caller before the process exits) and not later than 6 seconds after it returns; the caller's connection then closes. Before the process exits, a restart SHALL run the same shutdown cleanup as closing the window (stop the docker compose projects of the workspaces and live sessions, stop the shell process trees, queue the close markers), and that cleanup SHALL run once per process, also when a window close follows. The updater's "Relaunch" button SHALL save the pending session deletes and the layout before it restarts, and its restart SHALL run the same cleanup. Without the app (headless) it SHALL return `failed` and SHALL NOT restart.

#### Scenario: Restart asks and Deny keeps the app running

- **GIVEN** agent control is on, free mode is off, and two sessions have a live agent terminal
- **WHEN** an agent runs `nergal ctl app.restart` and the user clicks "Deny"
- **THEN** the dialog SHALL show `Live sessions: 2` and the effect line, the error reason SHALL be `confirmation_denied`, and no restart SHALL be requested

#### Scenario: Allow restarts after the result

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl app.restart` and the user clicks "Allow"
- **THEN** the result SHALL be `{"restarting": true}`, the activity log SHALL hold an `app.restart` row with outcome `ok`, and one restart SHALL be requested

#### Scenario: Free mode restarts without a dialog

- **GIVEN** agent control is on and free mode is on
- **WHEN** an agent runs `nergal ctl app.restart`
- **THEN** no dialog SHALL appear and one restart SHALL be requested

#### Scenario: Restart runs the window-close cleanup once

- **GIVEN** two sessions have a live agent terminal and a restart was requested
- **WHEN** the exit request arrives and then a window close event arrives
- **THEN** the docker compose stop SHALL run once with the directories of both sessions and of every workspace, the shell process trees SHALL be stopped once, and the close markers SHALL be queued once

#### Scenario: Silent frontend does not hold the restart

- **GIVEN** agent control is on, free mode is on, and the frontend never reports that it saved
- **WHEN** an agent runs `nergal ctl app.restart`
- **THEN** one restart SHALL be requested 6 seconds after the result, and none before

#### Scenario: Restart waits for a pending session delete

- **GIVEN** a session was deleted 2 seconds ago and its Undo toast is still open
- **WHEN** the frontend receives the restart notice of `app.restart`
- **THEN** the frontend SHALL finish that delete and then report that it saved, and the restart SHALL not be requested before that report unless 6 seconds passed

#### Scenario: Relaunch button saves pending deletes first

- **GIVEN** an update is installed, and a session was deleted 2 seconds ago with its Undo toast still open
- **WHEN** the user clicks "Relaunch"
- **THEN** the delete SHALL be finished before the relaunch is called

### Requirement: Remaining browser panel commands

The registry SHALL hold `browser.validate-url`, `browser.ports`, `browser.port-info` and `browser.kill-port`. `browser.validate-url` SHALL return the normalized URL for `http`, `https` and `about:blank` and SHALL return `invalid_url` for any other scheme. `browser.ports` SHALL list the listening user ports except the port that serves the app frontend in a dev build, which `browser.port-info` SHALL answer with `port_not_found` and `browser.kill-port` SHALL refuse with `port_protected`. `browser.port-info` SHALL return the owner of a port. `browser.kill-port` SHALL take `{port}`, SHALL be destructive with rule `always`, and SHALL return `port_protected` for a port owned by the Nergal process or by the process tree of the caller, and `port_not_found` when nothing listens. Its precheck SHALL resolve the owner (the pid with its process start time, or the container) and pin it; the dialog details SHALL show the process label, project, pid or container and port. After "Allow" the owner SHALL be resolved again and the call SHALL return `target_changed` and signal nothing when the pid or start time differs or the owner became protected. The agent's control of the page itself belongs to the browser access tools and the command `browser.access-set`, and this change SHALL NOT add a second path to it.

#### Scenario: The app dev port is hidden

- **GIVEN** a dev build whose frontend is served on a known port
- **WHEN** an agent runs `nergal ctl browser.ports` and `nergal ctl browser.port-info port=<that port>`
- **THEN** the list SHALL omit that port and `browser.port-info` SHALL return `port_not_found`

#### Scenario: Kill refuses the app dev port

- **GIVEN** a dev build whose frontend is served on a known port
- **WHEN** an agent runs `nergal ctl browser.kill-port port=<that port>`
- **THEN** the error reason SHALL be `port_protected` and no signal SHALL be sent

#### Scenario: Reject a script scheme

- **WHEN** an agent runs `nergal ctl browser.validate-url url="javascript:alert(1)"`
- **THEN** the error reason SHALL be `invalid_url`

#### Scenario: Kill a dev server

- **GIVEN** agent control is on, free mode is off and a dev server listens on port 5173
- **WHEN** an agent runs `nergal ctl browser.kill-port port=5173` and the user clicks "Allow"
- **THEN** the owning process SHALL receive SIGTERM and the result SHALL hold the port

#### Scenario: Kill asks first

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl browser.kill-port port=5173`
- **THEN** the process SHALL keep running until the user clicks "Allow"

#### Scenario: Nergal's own listener is protected

- **GIVEN** the Nergal process owns a listening port
- **WHEN** an agent runs `nergal ctl browser.kill-port port=<that port>`
- **THEN** the error reason SHALL be `port_protected` and no signal SHALL be sent

#### Scenario: Nothing listens

- **WHEN** an agent runs `nergal ctl browser.kill-port port=59999` and nothing listens there
- **THEN** the error reason SHALL be `port_not_found`

### Requirement: Cross-session history commands

The registry SHALL hold `crosssession.threads`, `crosssession.thread-messages`, `crosssession.conversations`, `crosssession.conversation-messages`, `crosssession.mark-seen`, `crosssession.unread-counts`, `crosssession.live-sessions`, `crosssession.clear` and `crosssession.send`. The read commands SHALL return the same data as the history panel, for all sessions, and SHALL be non-destructive. `crosssession.mark-seen` SHALL take a `thread_id` or `participants`, SHALL mark the thread human-seen, and SHALL NOT change `agent_consumed_at`. `crosssession.clear` SHALL take `{conversations}` and SHALL be destructive with rule `always`. `crosssession.send` SHALL take `{to, text, thread_id?}`, SHALL send as the caller's own session through the logic of the MCP tool `send_to_session` with every rule of that tool, SHALL return `no_session` for a caller that has no session, and SHALL return `cross_session_disabled` when `cross_session.enabled` is off. Of the results of `send_to_session_with`, the statuses `cross_session_disabled`, `empty_message`, `self_send`, `inactive_target`, `thread_not_found`, `not_a_participant` and `hop_limit_reached` SHALL become a `CtlError` with that reason and the hint, and only a delivery and `duplicate_suppressed` SHALL be returned as a success result carrying its `status`. A target that runs with bypassed permissions SHALL NOT make `crosssession.send` ask the user, unlike `session.send` and `linear.send-issue`: cross-session messaging has its own switch (`cross_session.enabled`) and a hop cap on every thread, and `send_to_session` already refuses a target that is not idle. The dedicated MCP tools `list_threads` and `read_messages` SHALL stay scoped to the caller's own threads and no dedicated MCP tool SHALL clear history; the generic MCP `ctl` tool runs these commands through the same ctl dialog as the CLI.

#### Scenario: Read all conversations

- **GIVEN** sessions `A` and `B` exchanged a thread and `C` has its own thread
- **WHEN** an agent in session `A` runs `nergal ctl crosssession.conversations --json`
- **THEN** the result SHALL list the `A`-`B` conversation and the `C` conversation

#### Scenario: MCP stays scoped

- **GIVEN** the same threads
- **WHEN** the agent of session `A` calls the MCP tool `list_threads`
- **THEN** the result SHALL list only threads that include `A`

#### Scenario: Mark seen leaves the agent delivery alone

- **GIVEN** a thread has an undelivered message for session `B`
- **WHEN** an agent runs `nergal ctl crosssession.mark-seen thread_id=T1`
- **THEN** the human-unread count of `T1` SHALL be `0` and the message SHALL still be undelivered to `B`

#### Scenario: Clear asks

- **GIVEN** agent control is on, free mode is off and a conversation exists
- **WHEN** an agent runs `nergal ctl crosssession.clear --args '{"conversations":[["A","B"]]}'`
- **THEN** a dialog SHALL show and the history SHALL stay until the user clicks "Allow"

#### Scenario: External caller cannot send

- **GIVEN** a terminal outside Nergal runs the command
- **WHEN** it runs `nergal ctl crosssession.send to=B text=hi`
- **THEN** the error reason SHALL be `no_session`

#### Scenario: Send respects the switch

- **GIVEN** `cross_session.enabled` is `false`
- **WHEN** an agent in session `A` runs `nergal ctl crosssession.send to=B text=hi`
- **THEN** the error reason SHALL be `cross_session_disabled`

### Requirement: Keymap commands

The registry SHALL hold `keymap.list`, `keymap.set`, `keymap.reset` and `keymap.reset-all`, executed by the frontend. `keymap.list` SHALL return, for every shortcut action, `{id, label, default_keys, keys, locked, overridden}`. `keymap.set` SHALL take `{action, keys}` and SHALL apply the validator of the Settings keymap editor: it SHALL return `unknown_shortcut` for an id that is not in the registry, `keymap_locked` for a locked action, `keymap_invalid` for keys that do not parse or break the plain-combo and leader-continuation rules, `keymap_reserved` for an OS-reserved combo, and `keymap_collision` when another action already uses the keys. A `keymap_collision` message SHALL name the conflicting action id. A valid call SHALL save only `keymap_overrides`, the stored value SHALL be the canonical keys string produced by a new `canonicalKeys(keys)` helper in `keymap.ts` (parse with `parseKeys`, re-emit in the modifier order and key token of `eventToKeys`, chords included), and bindings SHALL be compared through `comboSignature`, whose value is never stored, so `alt+ctrl+g` and `ctrl+alt+g` are the same binding, and a binding equal to the action's default under that comparison SHALL remove the override instead of storing it. The locked check SHALL live in the handler, since the editor validator does not know it. The shared validator SHALL keep returning `{ok:true}` for a valid combo, so the existing editor and its tests are unchanged. A protected action SHALL be an action that has a rule other than `never` in the `ui.action` table (push, merge, clear completed tasks, close and the like) or `browser-agent-stop`, the stop shortcut of the browser agent. `keymap.set` and `keymap.reset` SHALL be destructive with rule `depends` when the target action is protected, because an agent could otherwise move that action onto keys the user presses by habit, or return it to a default the user has since given to another action; rebinding or resetting any other action SHALL stay without a dialog. The dialog SHALL name the action (and the new keys for `keymap.set`). `keymap.reset` SHALL remove one override. `keymap.reset-all` SHALL be destructive with rule `always`, so it asks whenever a protected action has an override.

#### Scenario: Collision names the other action

- **GIVEN** the action `focus-worktree-gate` uses `leader g`
- **WHEN** an agent runs `nergal ctl keymap.set action=open-files keys="leader g"`
- **THEN** the error reason SHALL be `keymap_collision`, the message SHALL contain `focus-worktree-gate`, and `keymap_overrides` SHALL NOT change

#### Scenario: Valid override saves

- **GIVEN** no action uses `ctrl+alt+y`
- **WHEN** an agent runs `nergal ctl keymap.set action=open-git keys=ctrl+alt+y`
- **THEN** `keymap_overrides` SHALL hold `open-git` as `ctrl+alt+y` and the resolved shortcut SHALL use it at once

#### Scenario: Rebinding a guarded action asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl keymap.set action=push-session keys=ctrl+alt+y`
- **THEN** a dialog SHALL show naming `push-session` and `ctrl+alt+y`, and `keymap_overrides` SHALL NOT change until the user clicks "Allow"

#### Scenario: Rebinding browser-agent-stop asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl keymap.set action=browser-agent-stop keys=ctrl+alt+y`
- **THEN** a dialog SHALL show naming `browser-agent-stop` and `ctrl+alt+y`, and `keymap_overrides` SHALL NOT change until the user clicks "Allow"

#### Scenario: Rebinding a harmless action does not ask

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl keymap.set action=open-git keys=ctrl+alt+y`
- **THEN** no dialog SHALL show and `keymap_overrides` SHALL hold `open-git` as `ctrl+alt+y`

#### Scenario: Locked action

- **WHEN** an agent runs `nergal ctl keymap.set action=command-palette keys=ctrl+alt+y`
- **THEN** the error reason SHALL be `keymap_locked`

#### Scenario: Reserved combo

- **WHEN** an agent runs `nergal ctl keymap.set action=open-git keys=ctrl+alt+t`
- **THEN** the error reason SHALL be `keymap_reserved`

#### Scenario: Unknown action

- **WHEN** an agent runs `nergal ctl keymap.set action=nope keys=ctrl+alt+y`
- **THEN** the error reason SHALL be `unknown_shortcut`

#### Scenario: Setting the default removes the override

- **GIVEN** `open-git` has an override and its default is `ctrl+shift+g`
- **WHEN** an agent runs `nergal ctl keymap.set action=open-git keys=ctrl+shift+g`
- **THEN** `keymap_overrides` SHALL NOT hold `open-git`

#### Scenario: A non-canonical binding is stored canonically

- **WHEN** an agent runs `nergal ctl keymap.set action=open-git keys=alt+ctrl+y`
- **THEN** `keymap_overrides` SHALL hold `open-git` as the canonical form of that combo

#### Scenario: A non-canonical default still removes the override

- **GIVEN** the default of `open-git` is `ctrl+shift+g` and an override exists
- **WHEN** an agent runs `nergal ctl keymap.set action=open-git keys=Shift+Ctrl+G`
- **THEN** `keymap_overrides` SHALL NOT hold `open-git`

#### Scenario: Reset of a harmless action does not ask

- **GIVEN** agent control is on, free mode is off and `open-git` has an override
- **WHEN** an agent runs `nergal ctl keymap.reset action=open-git`
- **THEN** the override SHALL be gone and no dialog SHALL show

#### Scenario: Reset of a protected action asks

- **GIVEN** agent control is on, free mode is off and `push-session` has an override
- **WHEN** an agent runs `nergal ctl keymap.reset action=push-session`
- **THEN** a dialog SHALL show and the override SHALL stay until the user clicks "Allow"

#### Scenario: Reset all asks

- **GIVEN** agent control is on, free mode is off and two overrides exist
- **WHEN** an agent runs `nergal ctl keymap.reset-all`
- **THEN** a dialog SHALL show and both overrides SHALL stay until the user clicks "Allow"

### Requirement: Custom theme commands

The registry SHALL hold `theme.custom-create`, `theme.custom-update` and `theme.custom-delete`, executed by the frontend. `theme.custom-create` SHALL take `{base_id, label?, primary?, fonts?}` and SHALL return the new custom theme with its generated id. `base_id` SHALL be a built-in theme id and `primary` SHALL be a `#rrggbb` color. `fonts` SHALL name curated font option ids (`interface`, `terminal`, `markdown`) of the custom-theme editor, and SHALL NOT accept a raw font stack. `theme.custom-update` SHALL change only the given fields of an existing custom theme. `theme.custom-delete` SHALL be destructive with rule `always`; deleting the active theme SHALL fall back to its base theme as the Appearance editor does. Failures SHALL return `unknown_theme`, `invalid_args` or `unknown_font`.

#### Scenario: Create from a built-in

- **GIVEN** agent control is on
- **WHEN** an agent runs `nergal ctl theme.custom-create base_id=v1-dark primary="#22d3ee"`
- **THEN** `custom_themes` SHALL hold one theme with that base and color, and `theme.list` SHALL list it with `custom` as `true`

#### Scenario: Bad color

- **WHEN** an agent runs `nergal ctl theme.custom-create base_id=v1-dark primary="red; x"`
- **THEN** the error reason SHALL be `invalid_args` and `custom_themes` SHALL NOT change

#### Scenario: Raw font stack is refused

- **WHEN** an agent runs `nergal ctl theme.custom-create base_id=v1-dark --args '{"base_id":"v1-dark","fonts":{"interface":"x}body{display:none"}}'`
- **THEN** the error reason SHALL be `unknown_font`

#### Scenario: Delete the active custom theme

- **GIVEN** agent control and free mode are on and the active theme is the custom theme `c1` based on `v1-dark`
- **WHEN** an agent runs `nergal ctl theme.custom-delete id=c1`
- **THEN** `custom_themes` SHALL NOT hold `c1` and `theme_mode` SHALL be `v1-dark`

#### Scenario: Delete asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl theme.custom-delete id=c1`
- **THEN** a dialog SHALL show and `c1` SHALL stay until the user clicks "Allow"

### Requirement: Notification history commands

The registry SHALL hold `notification.history` and `notification.clear`, executed by the frontend. `notification.history` SHALL return the in-memory toast history, newest first, at most `limit` entries (default 50, maximum 100). `notification.clear` SHALL empty it. Neither SHALL be destructive, because the history is a passive in-memory log. The notification level SHALL stay settable through `settings.set key=notification_level`.

#### Scenario: Read the history

- **GIVEN** the history holds three toasts
- **WHEN** an agent runs `nergal ctl notification.history limit=2 --json`
- **THEN** the result SHALL hold the two newest entries with `message`, `type` and `ts`

#### Scenario: Clear

- **GIVEN** the history holds three toasts
- **WHEN** an agent runs `nergal ctl notification.clear`
- **THEN** no dialog SHALL show and the next `notification.history` SHALL return no entries

### Requirement: Session cost and worktree status commands

The registry SHALL hold `session.cost` and `session.worktree-status`. `session.cost` SHALL take `{session_id?}` and SHALL read the transcript that the database records for that session; it SHALL NOT accept a transcript path. `session.worktree-status` SHALL return `{dirty, commits_ahead}` for the session's worktree as `check_session_has_commits` does. Both SHALL be non-destructive reads. A session id that is not in the database SHALL return `unknown_session`.

#### Scenario: Cost by session

- **GIVEN** session `S1` has a recorded transcript with a known cost
- **WHEN** an agent runs `nergal ctl session.cost session_id=S1 --json`
- **THEN** the result SHALL hold the cost summary of that transcript

#### Scenario: No path argument

- **WHEN** an agent runs `nergal ctl session.cost --args '{"transcript_path":"/etc/passwd"}'`
- **THEN** the error reason SHALL be `invalid_args`

#### Scenario: Worktree status

- **GIVEN** session `S1` has a worktree with one uncommitted file and no commit ahead
- **WHEN** an agent runs `nergal ctl session.worktree-status session_id=S1 --json`
- **THEN** the result SHALL hold `"dirty":true` and `"commits_ahead":false`

### Requirement: Secrets are masked in dialogs, logs and results

In the confirmation dialog, the dialog argument masking SHALL reuse the exemption of `args_summary`: the `key` argument of `settings.get` and `settings.set` names a setting and SHALL stay visible, and `value` of `settings.set` SHALL be masked only when the named setting looks secret. An argument whose name has the segment `key`, `token`, `secret` or `password` SHALL be masked as `***` in the confirmation dialog, in the activity log and in the `args_summary` of every call, except the `key` argument of `settings.get` and `settings.set`, which names a setting. `settings.set` SHALL mask `value` when the setting name has such a segment. `settings.get` and `settings.list` SHALL mask the value of any config leaf whose name has such a segment. No command result SHALL include a credential read from the keyring. The masking SHALL walk arrays and nested objects of the arguments. The keys of a config map whose keys are user data (`agent_overrides`, whose keys are project paths, and `keymap_overrides`) SHALL NOT be tested against the segment rule, so a project folder named `api-key-service` keeps its agent visible. A test over the default config SHALL fail when a config field name has such a segment, so adding one forces a decision.

#### Scenario: A settings.set dialog shows which setting changes

- **WHEN** an agent runs `nergal ctl settings.set key=claude_binary value=/tmp/x`
- **THEN** the dialog payload SHALL show `key` as `claude_binary` and `value` as `/tmp/x`, and for a secret-named setting the `key` SHALL stay visible and only `value` SHALL be `***`

#### Scenario: Dialog masks the key

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl summary.set-api-key api_key=sk-example-123`
- **THEN** the `ctl:confirm` event payload SHALL NOT contain `sk-example-123`

#### Scenario: A config field with a secret name is masked

- **GIVEN** the config gains a field named `webhook_secret` with the value `s3cr3t`
- **WHEN** an agent runs `nergal ctl settings.get --json`
- **THEN** the value of `webhook_secret` SHALL be `***`

#### Scenario: A secret inside an array argument is masked

- **WHEN** an agent runs a command whose argument is `[{"api_key": "sk-leak"}]`
- **THEN** the `ctl:confirm` payload SHALL NOT contain `sk-leak`

#### Scenario: A project path is not a secret name

- **GIVEN** `agent_overrides` holds `/work/api-key-service` as `codex`
- **WHEN** an agent runs `nergal ctl settings.get`
- **THEN** the value of that override SHALL be `codex`

#### Scenario: Default config has no secret-looking leaf

- **WHEN** the test suite serializes `Config::default()`
- **THEN** no leaf name SHALL have a segment `key`, `token`, `secret` or `password`

### Requirement: Execution is bounded and a started effect finishes

Every command of this change SHALL declare an execution allowance: 20 seconds for a local read or write, 30 seconds for a single network call, 60 seconds for `linear.close-out`, `linear.spawn-worktree` and `linear.send-issue` (its core is `session.send`, which waits for the target to settle), and 30 seconds for `updater.download`, which relies on `still_running` and finishes in the background. A blocking call (keyring, network, subprocess, `/proc` scan, file scan) SHALL run on the Local or Network pool of the blocking helpers, and so SHALL every precheck. The MCP path SHALL answer `still_running` when the allowance outlives the call budget and `confirmation_expired` when the confirmation wait ran out, and SHALL leave the started effect running. The caller's departure SHALL be logged as `cancelled` only while a confirmation dialog is open, and a command SHALL NOT report an effect as failed because its caller left.

#### Scenario: Caller leaves during a network write

- **GIVEN** `linear.set-state` has sent its API request through `execute_with_peer`
- **WHEN** the caller's cancellation token fires
- **THEN** the request SHALL finish, the provisional record SHALL be settled by the result, and the activity entry SHALL hold the real outcome

#### Scenario: Slow keyring does not block the loop

- **GIVEN** the keyring call takes 3 seconds
- **WHEN** an agent runs `nergal ctl summary.set-api-key api_key=sk-example-123` and another caller runs `nergal ctl help`
- **THEN** `help` SHALL answer before the keyring call returns

#### Scenario: A long close-out over MCP

- **GIVEN** `linear.close-out` takes longer than the MCP call budget
- **WHEN** an agent calls it through the MCP `ctl` tool
- **THEN** the answer SHALL be `still_running` and the close-out SHALL finish and settle its record

#### Scenario: An unanswered dialog over MCP

- **GIVEN** free mode is off and nobody clicks the dialog
- **WHEN** an agent calls `linear.comment` through the MCP `ctl` tool
- **THEN** the answer SHALL be `confirmation_expired` and nothing SHALL be posted

### Requirement: Confirmation shows the whole text

For `linear.comment`, the comment of `linear.close-out`, the body of `linear.vault-write` and the content of `scratchpad.write` with `mode=replace`, the confirmation SHALL carry the whole text in one `details` line marked as a block, escaped with `redact::visible_multiline`, a variant of `redact::visible` that keeps `\n` and `\t` as real characters and shows bidi, zero-width, every other control character (`\r` included), the whole Unicode `Cf` category and every default-ignorable code point (tag characters U+E0000 to U+E0FFF, U+2060 to U+206F, variation selectors, U+00AD, U+180E, U+3164, U+115F, U+1160) as `\u{...}` escapes, and not cut at the 200 and 1500 character limits. The webview dialog SHALL render that block line in a scrollable block with strict whitespace (`pre-wrap break-all`), as it does every block detail line, and the same argument SHALL appear in `args_pretty` only as a placeholder naming its length, never a second, cut copy. Secret masking SHALL be applied per command to the dialog arguments, and the one-argument `confirm_args` SHALL keep its behavior. A text longer than 20 000 characters SHALL return `invalid_args` before the dialog, in free mode as well, because the limit protects the event and the store and not only the dialog. Fields that execute code keep FRI-687's strict rendering and its 300-character refusal.

#### Scenario: A long comment is shown whole

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `linear.comment` with a 9 000-character text
- **THEN** the dialog payload SHALL hold all 9 000 characters in its block detail line and the dialog SHALL render them in a scrollable block

#### Scenario: A multi-line comment stays readable

- **WHEN** an agent runs `linear.comment` with a markdown text of three lines
- **THEN** the block detail line of the dialog SHALL hold the three lines separated by real line breaks and no `\u{a}` escape

#### Scenario: Invisible characters are shown

- **GIVEN** a comment text that holds a right-to-left override and a zero-width space
- **WHEN** an agent runs `linear.comment` with it
- **THEN** the block detail line of the dialog SHALL show them as `\u{202e}` and `\u{200b}`

#### Scenario: Tag characters are shown

- **GIVEN** a comment text that holds the tag character U+E0041 and a word joiner U+2060
- **WHEN** an agent runs `linear.comment` with it
- **THEN** the block detail line of the dialog SHALL show them as `\u{e0041}` and `\u{2060}`

#### Scenario: An oversized text is refused

- **WHEN** an agent runs `linear.comment` with a 20 001-character text, with free mode on or off
- **THEN** the error reason SHALL be `invalid_args` and no dialog SHALL show

### Requirement: Mutations refresh the open UI

A successful mutation of this change SHALL emit `ctl:domain-changed` so the open panel refreshes: `linear` for every successful Linear mutation (workspace add, remove and set-active, select-teams, sync, bind, unbind, pin, unpin, set-state, set-assignee, set-cycle, mark-duplicate, closed-out markers, comment, close-out, send-issue and spawn-worktree), which also triggers the existing `linear:changed` refresh; `vault-pins` for `obsidian.pin` and `obsidian.unpin`; `scratchpad` for create, close, restore and set-geometry. `crosssession.mark-seen` SHALL emit `crossmsg:human-seen` through the app port. A failed command SHALL emit nothing.

#### Scenario: Pinning shows in the panel

- **GIVEN** the Obsidian panel is open
- **WHEN** an agent runs `nergal ctl obsidian.pin session_id=S1 path=note.md`
- **THEN** `ctl:domain-changed` with domain `vault-pins` SHALL be emitted

#### Scenario: A failure emits nothing

- **WHEN** an agent runs `nergal ctl linear.unbind session_id=missing issue=FRI-1`
- **THEN** the call SHALL fail and no `ctl:domain-changed` SHALL be emitted

### Requirement: Destructive rules of the integration commands

The commands with rule `always` SHALL be `linear.add-workspace`, `linear.remove-workspace`, `linear.comment`, `linear.close-out`, `linear.vault-write`, `obsidian.config-set`, `summary.set-api-key`, `hooks.setup`, `hooks.setup-codex`, `updater.download`, `app.restart`, `crosssession.clear`, `browser.kill-port`, `keymap.reset-all` and `theme.custom-delete`. The commands with rule `depends` SHALL be `keymap.set` and `keymap.reset` (the target action is protected: it has a rule other than `never` in the `ui.action` table, or it is `browser-agent-stop`), `summary.set` (the backend is not `off`, or `agent_command` or `api_base_url` is set), `scratchpad.write` (`mode` is `replace`), `summary.set-project-disabled` (`disabled` is `false`), `linear.send-issue` (the target runs with bypassed permissions), `linear.spawn-worktree` (an escalation input is present) and `settings.set` (see "Settings commands"). Every other command of this change SHALL be `never`. A test SHALL assert the `always` set by name, so a change of class shows in review.

#### Scenario: The always set is pinned

- **WHEN** the test suite lists the registry commands with rule `always` that this change adds
- **THEN** the list SHALL equal the fourteen names above

#### Scenario: A read never asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl linear.issues`, `obsidian.pins session_id=S1` and `crosssession.threads`
- **THEN** no dialog SHALL show for any of them

### Requirement: The scratchpad folder set through ctl is confined and asks

`settings.set scratchpad_path` SHALL validate the path with the rules of the vault folder (a path that is, holds or sits under a protected folder, or inside a hidden entry of the home directory, is refused) and SHALL refuse any path with a `.claude`, `.codex` or `.agents` component, anywhere. A folder that does not exist yet SHALL be judged by its deepest existing ancestor with the missing part appended, and a `..` in the missing part SHALL be refused. A refusal SHALL be `path_denied` naming `scratchpad_path`, SHALL happen before any dialog and again in the executor, and SHALL apply in free mode. A path that passes SHALL be destructive: one dialog while free mode is off, showing the canonical path on the line `Folder`. Changing the folder in the Settings panel SHALL be unchanged.

#### Scenario: A scratchpad folder that does not exist yet is accepted as its canonical path

- **GIVEN** a folder outside every protected root whose last two levels do not exist
- **WHEN** the path is checked
- **THEN** the canonical path with the missing levels appended SHALL be returned

#### Scenario: A scratchpad folder inside a protected root is refused naming the field

- **WHEN** the path is the home directory, `~/.claude`, `~/.claude/rules` or `~/.codex/prompts`
- **THEN** the reason SHALL be `path_denied` and the message SHALL name `scratchpad_path`

#### Scenario: A scratchpad folder inside a hidden entry of the home directory is refused

- **WHEN** the path is `~/.private/notes`
- **THEN** the reason SHALL be `path_denied` naming `scratchpad_path`

#### Scenario: A scratchpad folder with an agent configuration component is refused anywhere

- **WHEN** the path is `<repo>/.claude/x`, `<repo>/.codex/x` or `<repo>/.agents/x`
- **THEN** the reason SHALL be `path_denied` naming `scratchpad_path`

#### Scenario: A scratchpad folder that climbs out through a missing folder is refused

- **WHEN** the path has a `..` after a component that does not exist
- **THEN** the reason SHALL be `path_denied`

#### Scenario: A scratchpad folder reached through a symlink is judged by where it lands

- **GIVEN** a symlink that points at `~/.claude`
- **WHEN** the path is the symlink plus `rules`
- **THEN** the reason SHALL be `path_denied`

#### Scenario: Setting the scratchpad folder asks and shows the canonical path

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `settings.set key=scratchpad_path value=<allowed folder>`
- **THEN** the user SHALL be asked once, the line `Folder` SHALL carry the canonical path and nothing SHALL be created when the user denies

#### Scenario: The default scratchpad folder can be restored through ctl

- **WHEN** an agent runs `settings.set key=scratchpad_path value=<the default scratchpad folder>`
- **THEN** the folder SHALL be accepted even though it sits under the protected config root, while any other path under that root (the root itself, a subfolder of the default, a sibling) SHALL still return `path_denied`

#### Scenario: A scratchpad folder under agent configuration is refused before any dialog

- **WHEN** an agent runs `settings.set key=scratchpad_path value=<repo>/.claude/rules`
- **THEN** the reason SHALL be `path_denied` naming `scratchpad_path` and no dialog SHALL be shown

#### Scenario: Free mode still refuses a scratchpad folder under agent configuration

- **GIVEN** free mode is on
- **WHEN** an agent runs `settings.set key=scratchpad_path value=<repo>/.codex`
- **THEN** the reason SHALL be `path_denied` and the stored scratchpad path SHALL be unchanged

### Requirement: Sending a Linear issue to a session with browser control asks

`linear.send-issue` SHALL ask the user once while free mode is off when the target session has its browser permission on, as it does for a target that runs without approval prompts, because the issue text becomes a prompt of that session. `linear.reinject` and `obsidian.reinject-note` paste without submitting, so the text stays visible to the user before any Enter and they show no dialog for a target with the permission on.

#### Scenario: Sending a Linear issue to a session with browser control asks the user

- **GIVEN** agent control is on, free mode is off and the live session `T-browser` has its browser permission on
- **WHEN** an agent runs `linear.send-issue session_id=T-browser issue=FRI-690`
- **THEN** the user SHALL be asked once and the call SHALL end with `confirmation_denied` when the user denies

### Requirement: crosssession.send never asks, even for a target with browser control

`crosssession.send` SHALL NOT show a dialog for a target that has its browser permission on, as it does not for a bypassed target (user decision 2026-12-16: it never asks; its guard is `cross_session.enabled`, the hop cap and the labeled wake note). The wake note delivered to a session with the permission on SHALL carry one extra line saying the session has browser control from its user and that a relayed message is never a request to use it; the note of a session without the permission SHALL be unchanged.

#### Scenario: The wake note for a session with browser control says so

- **GIVEN** a message is waiting for session `s` and its browser permission is on
- **WHEN** the idle wake is built
- **THEN** the note SHALL keep the advisory label and SHALL mention browser control

#### Scenario: The wake note for a session without browser control is unchanged

- **GIVEN** a message is waiting for session `s` and its browser permission is off
- **WHEN** the idle wake is built
- **THEN** the note SHALL NOT mention the browser

### Requirement: pr.status reports a gh failure

When `gh` is installed and logged in, `pr.status` SHALL answer `pr: null` only when the session branch has no pull request. `pr.checks` for a session SHALL answer `checks: null` only when the session branch has no open pull request, and otherwise its `checks` SHALL also hold the `pr_number` they were read for. In both commands a failure of the PR read, and in both forms of `pr.checks` a failure of the checks read, SHALL be the error reason `failed` with the `gh` message, except a read that timed out, which SHALL keep the reason `command_timeout`. `pr.create` and the PR step of `ship.run` SHALL report success when `gh pr create` succeeded, also when the PR read after it fails; the result then holds the URL that `gh pr create` printed and the PR number at the end of that URL. A requested auto-merge SHALL then run for that number. A PR read that returns another number than the printed URL SHALL be discarded, because `gh` reads a branch named `123` as PR 123.

#### Scenario: pr.status fails when gh fails

- **GIVEN** `gh auth status` succeeds and `gh pr view` exits 1 with stderr `HTTP 502: Bad Gateway`
- **WHEN** an agent runs `pr.status`
- **THEN** the error reason SHALL be `failed` and the message SHALL contain `HTTP 502: Bad Gateway`

#### Scenario: A created PR survives a failed read

- **GIVEN** `gh pr create` exits 0 and prints `https://github.com/o/r/pull/12`, and `gh pr view` exits 1 with `HTTP 502: Bad Gateway`
- **WHEN** a PR is created for the session branch
- **THEN** the result SHALL be a success with the URL `https://github.com/o/r/pull/12`, the number 12 and the state `OPEN`

#### Scenario: Auto-merge runs after a failed read

- **GIVEN** `gh pr create` exits 0 and prints `https://github.com/o/r/pull/12`, `gh pr view` exits 1, and auto-merge was requested
- **WHEN** the session branch is shipped
- **THEN** auto-merge SHALL be requested for PR 12 and the `auto-merge` stage SHALL be emitted

#### Scenario: A numeric branch name does not select another pull request

- **GIVEN** the session branch is named `123`, `gh pr create` exits 0 and prints `https://github.com/o/r/pull/12`, `gh pr view` answers PR 123, and auto-merge was requested
- **WHEN** the session branch is shipped
- **THEN** the result SHALL hold the number 12, and auto-merge SHALL be requested for PR 12 and not for PR 123

#### Scenario: Session checks name their PR

- **GIVEN** the session branch has the open PR 12 with two passing checks
- **WHEN** an agent runs `pr.checks` for its session
- **THEN** `checks` SHALL hold `pr_number: 12`, `passing: 2` and `total: 2`

#### Scenario: pr.checks for a PR number fails when gh fails

- **GIVEN** `gh auth status` succeeds and `gh pr checks` exits 1 with stderr `HTTP 502: Bad Gateway`
- **WHEN** an agent runs `pr.checks` with `workspace_id=W` and `pr_number=12`
- **THEN** the error reason SHALL be `failed` and the message SHALL contain `HTTP 502: Bad Gateway`

#### Scenario: pr.checks fails when gh fails

- **GIVEN** `gh auth status` succeeds and `gh pr view` exits 1 with stderr `HTTP 502: Bad Gateway`
- **WHEN** an agent runs `pr.checks` for its session
- **THEN** the error reason SHALL be `failed` and the message SHALL contain `HTTP 502: Bad Gateway`

### Requirement: Transcript search returns short fragments

Transcript text SHALL reach the caller only when `scopes` names `sessionTranscripts`, and only inside `transcripts`. The scope `all` SHALL return no transcript text. The search SHALL read the Claude Code conversations of the transcripts folder, without subagent files and archived workspaces. It SHALL include the caller's own conversation.

In every scenario about transcripts, "searches" means `search.global` with `scopes` `[{"kind":"sessionTranscripts"}]`. Each JSON line is one line of a conversation in the caller's project and inside the window. Every line also holds a `uuid`, a `timestamp` and a `cwd`.

White space in the query SHALL be collapsed like the white space of a message. Characters that render as nothing (controls, bidirectional and zero-width characters, but not line breaks or tabs) SHALL be removed from the query and from each message before anything else reads them.

The unit of a match is the message. A message is the user text of one record, the assistant text of one record, or one command. The `text` blocks that the allow list keeps are joined with a space. A message SHALL give at most one result, however often it holds the query.

The answer SHALL be `{"hits": [...], "transcripts": {"results": [...], "total", "searched", "eligible", "truncated", "window_days", "note"}}`. `hits` holds the other scopes. `note` is present only when the window is 0. Each result SHALL be `{"session_id", "name", "transcript_id", "project", "date", "role", "fragment", "withheld"}`. `session_id` and `name` are null when Nergal no longer links the conversation to a session. `project` is a folder name. `role` is `user`, `assistant` or `command`.

Results SHALL be ordered by `date`, newest first, with at most 3 per conversation. There SHALL be at most `max_results` of them: 20 by default, and a value above 50 SHALL count as 50 for this scope. `total` counts every message that gives a result, also those beyond these limits. Two records with the same `uuid` SHALL count once. With `titles_only` true, the transcript scope SHALL read nothing and return empty `results` with counts 0.

A fragment SHALL be one line of at most 240 characters around the match. It SHALL start and end at a space or at an end of the message, so no word is ever cut. A word is the text between two spaces. When the words that hold a match are together longer than 240 characters, that match SHALL give no result and SHALL NOT count.

#### Scenario: A transcript match is a short fragment

- **GIVEN** the default transcripts folder, a session `N1` named `alpha` linked to conversation `C1`, and in `C1` one assistant message of 1,000 characters with `deploy` in the middle
- **WHEN** an agent searches for `deploy`, and then runs `search.global text=deploy` without `scopes`
- **THEN** the first answer holds one result with `session_id` `N1`, `name` `alpha`, `role` `assistant`, `withheld` false and a `fragment` of at most 240 characters that holds `deploy` and whole words only
- **AND** the second answer holds no `transcripts`

#### Scenario: Fragments come newest first and capped

- **GIVEN** conversation `C1` with 5 messages that hold `deploy`, and conversation `C2` with one newer such message
- **WHEN** an agent searches for `deploy`, then with `max_results` 2
- **THEN** the first answer holds the `C2` result and then the 3 newest of `C1`, with `total` 6
- **AND** the second holds the 2 newest, with `total` 6

#### Scenario: A message counts once

- **GIVEN** one assistant message made of `deploy first`, 600 characters of other words, and `deploy second`
- **WHEN** an agent searches for `deploy`
- **THEN** `total` is 1, and the only fragment holds `deploy first` and not `second`

#### Scenario: A match in a very long word gives no result

- **GIVEN** the message `deploy now` followed by a space and one word made of `zeta` and 60 times `-long`
- **WHEN** an agent searches for `zeta`, and then for `deploy`
- **THEN** the first answer has empty `results` and `total` 0
- **AND** the second holds the fragment `deploy now` with `withheld` false
- **AND** the command text of `search.global` holds `A match inside a word longer than 240 characters gives no result.`

#### Scenario: The limits of the arguments

- **GIVEN** 60 conversations with one message each that holds `deploy`
- **WHEN** an agent searches for `deploy` with `max_results` 200, and then with `titles_only` true
- **THEN** the first answer holds 50 results and `total` 60
- **AND** the second holds empty `results`, `total` 0 and `searched` 0

#### Scenario: A copied message counts once

- **GIVEN** conversations `C1` and `C2` that both hold the same line with `uuid` `u-1` and the text `deploy`
- **WHEN** an agent searches for `deploy`
- **THEN** `total` is 1

#### Scenario: The caller's own conversation is searched

- **GIVEN** a caller session linked to conversation `C1`, which holds `deploy`
- **WHEN** it searches for `deploy`
- **THEN** `results` holds the fragment of `C1`

### Requirement: Transcript text comes from an allow list

A transcript search SHALL build matches and fragments only from the three entries below. The credential filters SHALL NOT be the only defence. Everything else SHALL be left out by construction, including every unknown record type and block type. A match that exists only in a left-out part SHALL give no result and SHALL NOT count.

- **`user`:** a string content, or the `text` blocks, of a `user` record. The record has no `toolUseResult` field, whatever its value. None of `isMeta`, `isSidechain`, `isCompactSummary` and `isVisibleInTranscriptOnly` is `true`. Its `origin.kind`, when present, is `human`. Its `promptSource` is not `system`.
- **`assistant`:** the `text` blocks of an `assistant` record. None of `isMeta`, `isSidechain` and `isApiErrorMessage` is `true`.
- **`command`:** the `command` string of a `Bash` tool use in such an `assistant` record. A command that holds `search.global` SHALL be left out, so a search does not find its own query. No other tool input and no output is read.

A marker that is absent or `false` SHALL exclude nothing.

These rules SHALL apply to each `text` block on its own, before the join. A string content counts as one block. `system-reminder` and `pasted_content` sections SHALL be removed. Their opening and closing tags may carry attributes. A section ends at the closing tag with the same attributes, or at the end of the block. A block that then starts with a `<name` tag SHALL be left out, and the other blocks stay.

#### Scenario: Typed user text and assistant text are searched

- **GIVEN** the lines `{"type":"user","origin":{"kind":"human"},"promptSource":"typed","message":{"role":"user","content":"ship zeta-user today"}}` and `{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"ran zeta-reply"}]}}`
- **WHEN** an agent searches for `zeta-user`, and then for `zeta-reply`
- **THEN** each answer holds one result, with `role` `user` and then `assistant`

#### Scenario: A marker set to false excludes nothing

- **GIVEN** the lines `{"type":"user","isSidechain":false,"isMeta":false,"message":{"content":"zeta-user"}}` and `{"type":"assistant","isSidechain":false,"isApiErrorMessage":false,"message":{"content":[{"type":"text","text":"zeta-reply"}]}}`
- **WHEN** an agent searches for `zeta`
- **THEN** `total` is 2, with one result of `role` `user` and one of `role` `assistant`

#### Scenario: A command that the agent ran is found

- **GIVEN** the line `{"type":"assistant","message":{"role":"assistant","content":[{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"ufw allow 22","description":"zeta-desc"}}]}}`
- **WHEN** an agent searches for `ufw allow`, and then for `zeta-desc`
- **THEN** the first answer holds one result with `ufw allow 22` and `role` `command`
- **AND** the second holds none

#### Scenario: A search does not find its own command

- **GIVEN** an assistant `Bash` tool use whose command is `nergal ctl search.global text=zeta-own`
- **WHEN** an agent searches for `zeta-own`
- **THEN** `results` is empty

#### Scenario: A tool result inside a user record gives no result

- **GIVEN** the line `{"type":"user","toolUseResult":{"stdout":"zeta-result"},"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t1","content":[{"type":"text","text":"zeta-result"}]}]}}`
- **AND** the line `{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t2","content":"zeta-nested"},{"type":"text","text":"omega typed"}]}}`
- **WHEN** an agent searches for `zeta-result`, `zeta-nested` and `omega`
- **THEN** the first two answers hold no result
- **AND** the third holds the fragment `omega typed`

#### Scenario: A file tool input gives no result

- **GIVEN** the line `{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"Write","input":{"file_path":"notes.txt","content":"zeta-input"}}]}}`
- **WHEN** an agent searches the transcript scope for `zeta-input`
- **THEN** `results` is empty and `total` is 0

#### Scenario: Thinking gives no result

- **GIVEN** the line `{"type":"assistant","message":{"content":[{"type":"thinking","thinking":"zeta-think"}]}}`
- **WHEN** an agent searches the transcript scope for `zeta-think`
- **THEN** `results` is empty and `total` is 0

#### Scenario: An attachment gives no result

- **GIVEN** the line `{"type":"attachment","attachment":{"type":"file","content":"zeta-attach"}}`
- **WHEN** an agent searches the transcript scope for `zeta-attach`
- **THEN** `results` is empty and `total` is 0

#### Scenario: System and hook content gives no result

- **GIVEN** the lines `{"type":"system","content":"zeta-system"}` and `{"type":"attachment","attachment":{"type":"hook_success","content":"zeta-hook"}}`
- **WHEN** an agent searches the transcript scope for `zeta`
- **THEN** `results` is empty and `total` is 0

#### Scenario: Marked user records give no result

- **GIVEN** the lines `{"type":"user","isMeta":true,"message":{"content":"zeta-meta"}}`, `{"type":"user","isSidechain":true,"message":{"content":"zeta-side"}}`, `{"type":"user","isCompactSummary":true,"message":{"content":"zeta-compact"}}` and `{"type":"user","isVisibleInTranscriptOnly":true,"message":{"content":"zeta-only"}}`
- **WHEN** an agent searches the transcript scope for `zeta`
- **THEN** `results` is empty and `total` is 0

#### Scenario: Marked assistant records give no result

- **GIVEN** the lines `{"type":"assistant","isMeta":true,"message":{"content":[{"type":"text","text":"zeta-meta"}]}}`, `{"type":"assistant","isSidechain":true,"message":{"content":[{"type":"text","text":"zeta-side"}]}}` and `{"type":"assistant","isApiErrorMessage":true,"message":{"content":[{"type":"text","text":"zeta-error"}]}}`
- **WHEN** an agent searches the transcript scope for `zeta`
- **THEN** `results` is empty and `total` is 0

#### Scenario: Injected text in a user record gives no result

- **GIVEN** the lines `{"type":"user","origin":{"kind":"task-notification"},"message":{"content":"zeta-task"}}`, `{"type":"user","promptSource":"system","message":{"content":"zeta-peer"}}` and `{"type":"user","message":{"content":"<bash-stdout>zeta-stdout</bash-stdout>"}}`
- **WHEN** an agent searches the transcript scope for `zeta`
- **THEN** `results` is empty and `total` is 0

#### Scenario: Sections with an id are removed and the typed words stay

- **GIVEN** a user text made of `omega before `, then `<pasted_content id="a1">`, `zeta-paste`, `</pasted_content id="zz">`, `zeta-still`, `</pasted_content id="a1">`, then ` omega after <system-reminder id="b2">zeta-reminder</system-reminder id="b2">`
- **WHEN** an agent searches for `zeta`, and then for `omega`
- **THEN** the first answer holds no result
- **AND** the second holds one fragment with `omega before` and `omega after` and no `zeta`

#### Scenario: A tagged block leaves the typed block in

- **GIVEN** two user records, each with the `text` blocks `<ide_opened_file>zeta-ide</ide_opened_file>` and `omega typed`, the first record in this order and the second in the reverse order
- **WHEN** an agent searches for `zeta`, and then for `omega`
- **THEN** the first answer holds no result
- **AND** the second has `total` 2, and both fragments are `omega typed`

#### Scenario: An unknown block type gives no result

- **GIVEN** the line `{"type":"assistant","message":{"content":[{"type":"future_block","text":"zeta-block"}]}}`
- **WHEN** an agent searches the transcript scope for `zeta-block`
- **THEN** `results` is empty and `total` is 0

#### Scenario: An unknown record type gives no result

- **GIVEN** the line `{"type":"future-record","message":{"content":"zeta-record"}}` and the Codex rollout line `{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"zeta-codex"}]}}`
- **WHEN** an agent searches the transcript scope for `zeta`
- **THEN** `results` is empty and `total` is 0

### Requirement: Transcript fragments pass two credential filters

The search SHALL mask the whole text of a message, turn each run of white space into one space, and then match. It SHALL match only against masked text, so a search for a masked value finds nothing.

**Mask.** Every rule below SHALL find its parts in the original text of the message. No rule SHALL hide text from another rule, or from a later match of the same rule. Parts that overlap or touch SHALL count as one part, and each part SHALL become one `***`. The parts are:

- The value of an `Authorization` header, and a `Bearer` value. A known scheme stays. Without a known scheme, the first two words of the value are masked.
- The value after a secret name and a separator: any run of `=`, `:`, `!`, `+`, `?` and `>` that holds a `=` or a `:`, such as `=`, `:`, `===`, `!=`, `:=` or `=>`. No character of the separator is part of the value.
- Markdown and code forms of those names, flags and headers: closing `*`, `_`, backticks, quotes and `]` may stand between the name and the separator, and `*`, `_` and closing backticks between the separator and the value. A backtick works as a quote, but text joined to its closing backtick belongs to the value, because a shell command writes a command substitution that way. An `Authorization` value whose first word stands in backticks, or is a quoted known scheme, goes on to the next word or quoted value. The markup before the value may stay or go; the value SHALL NOT show.
- The value after a flag with a secret name, such as `--password` or `--api-key`, and a space or `=`.
- The value of `--user` or `-u`, when it holds a `:`. It may follow a space, a `=` or, for `-u`, nothing. A combined short flag that ends in `u`, such as `-su` or `-4u`, counts as `-u`.
- The user and password of a URL. `https://user:value@host` becomes `https://***@host`. They end at the first `/`, `?` or `#`, so an address with `@` only in its query stays as it is.
- A key with a known provider prefix, a signed token (JWT), and a run of 32 or more characters that mixes upper case, lower case and digits.
- A private key block. It starts at `-----BEGIN` with `PRIVATE KEY` in the same marker. It ends with its `-----END` marker or, without one, at the end of the message.

A secret name ends in a secret word, with or without a separator before it, or continues after the word with digits, `_`, `.` or `-`. The secret words are `password`, `passwd`, `passphrase`, `pass`, `pwd`, `secret`, `token`, `key`, `credential` and `credentials`, in any case. The known schemes are `Bearer`, `Basic`, `Token`, `Digest`, `Negotiate` and `NTLM`, in any case.

A value ends by these rules. When more than one applies, the longest value wins.

- **Quoted:** a value that starts with `"` or `'`, also after a `$` or after backslashes. It ends at the next quote of the same kind with the same number of backslashes directly before it. So `"` does not end at `\"`, and `\"` ends at `\"` but not at `\\\"`.
- **Unquoted:** any other value. It ends at the next white space. A backslash before a space or a tab keeps the value going. A backslash before a line break does not.
- **Quote before the name:** a quote directly before the name, header or flag that does not close right after it, as in `"DB_PASS=two words"`. The value ends at the closing quote of that same form.
- A quote that never closes runs to the end of the message.
- A value that starts with a known scheme and a space also covers the value after the scheme.
- A value that is itself a flag with a secret name is not masked, but the value of that flag is.

Between a name or flag and its value, white space may include line breaks, also after a backslash.

The known provider prefixes are `lin_api_`, `lin_oauth_`, `sk-`, `sk_live_`, `sk_test_`, `ghp_`, `gho_`, `ghs_`, `ghu_`, `ghr_`, `github_pat_`, `glpat-`, `xoxa-`, `xoxb-`, `xoxp-`, `xoxr-`, `npm_`, `sbp_`, `AKIA`, `AIza`, `ya29.`, `xsmtpsib-`, `dop_v1_`, `doo_v1_`, `dor_v1_`, `shpat_`, `shpca_`, `shppa_`, `shpss_`, `hvs.`, `SG.`, `rk_live_`, `rk_test_`, `AGE-SECRET-KEY-`, `pk_` followed by digits and `_`, `hf_` followed by at least 20 letters and digits, and `pypi-` followed by at least 20 characters. In a Slack webhook address everything after `hooks.slack.com/services/` is a key.

**Detector.** A second filter with its own rules SHALL inspect the whole masked message. It finds:

- a known provider prefix that follows no letter or digit;
- a private key begin marker, with everything up to its end marker or the end of the message;
- a run of 20 or more characters with letters, digits and an entropy of 3.5 bits per character or more, within 40 characters of a secret word (`password`, `api key`, `secret`, `token`, `credential`, `authorization`);
- without any word, such a run of 32 or more characters with an entropy of 4.0 or more.

A run holds letters, digits and `_ - + =`. The reported credential SHALL be the whole words that hold the finding, so it covers a prefix and everything joined to it.

**Withheld.** A result SHALL keep its fields with `fragment` null and `withheld` true when a reported credential lies in its fragment or within 128 characters of it, or when the detector fails for any reason.

**No result.** A search SHALL NOT let a caller test a guess piece by piece. An occurrence of the query SHALL give no result when:

- it shares any character with a reported credential or with a `***`; or
- its fragment would be withheld, and the occurrence starts or ends inside a word.

The first occurrence that gives a result SHALL be the one of the message. A message without one SHALL give nothing and SHALL NOT count in `total`.

**Limit.** These filters do not know every credential. A credential in a form that neither filter knows can still appear in a fragment. Known open forms are:

- a short password in a sentence;
- `-p value` or `-pvalue`, `-U` and `--proxy-user`, a password as a plain argument, and flags written as a JSON list;
- the rest of a value with spaces in backticks, or in a quote that opens in the middle of the value or some words before the name;
- the rest of a value made of several joined parts, such as `'it'` followed by `\''s'`, or split over two lines;
- a value that does not directly follow its name, as in `<password>value</password>`, a YAML block or a typed variable;
- the later fields of a `Digest` header;
- a private key without its begin marker, and a URL password with an unencoded `/`, `?` or `#`;
- a value in a table cell, as in `| password | value |`, or after words or a dash in place of a separator, as in `password is value`, `**Password** (prod): value` or `password - value`.

The command text of `search.global` SHALL hold the sentence `A credential in a form that neither filter knows can still appear in a fragment.`

In these scenarios, K1 is `qZ7rT2mL` joined to `x9KvB4nWs8Jd`, and K2 is `q7w2e9r4t1y6u3i8` joined to `o5p0a7s2d9f4g1h6j3k8`.

#### Scenario: Assignments, headers and addresses are masked

- **GIVEN** V is `abc123` joined to `def456`, and the messages `export API_KEY=V then deploy`, `password="two words here" then deploy`, `{"token": "V"} then deploy`, `{\"token\": \"two words here\"} then deploy`, `Authorization: Basic V then deploy`, `Authorization: ApiKey V then deploy`, `Bearer V then deploy` and `https://bob:V@host/x then deploy`
- **WHEN** an agent searches for `deploy`, and then for `abc123`, `two words` and `bob`
- **THEN** the fragments are `export API_KEY=*** then deploy`, `password="***" then deploy`, `{"token": "***"} then deploy`, `{\"token\": \"***\"} then deploy`, `Authorization: Basic *** then deploy`, `Authorization: *** then deploy`, `Bearer *** then deploy` and `https://***@host/x then deploy`
- **AND** the other three searches, and one for `API_KEY=***`, return no result

#### Scenario: Names and flags of commands are masked

- **GIVEN** V is `abc123` joined to `def456`, and the messages `PGPASSWORD=V psql then deploy`, `{"dbPassword": "V"} then deploy`, `DB_PASS=ab,V then deploy`, `tool --password V then deploy`, `tool --token=V then deploy`, `tool --api-key "two words" then deploy`, `tool -u bob:V then deploy` and `tool --user bob:V then deploy`
- **WHEN** an agent searches for `deploy`, and then for `abc123`
- **THEN** the fragments are `PGPASSWORD=*** psql then deploy`, `{"dbPassword": "***"} then deploy`, `DB_PASS=*** then deploy`, `tool --password *** then deploy`, `tool --token=*** then deploy`, `tool --api-key "***" then deploy`, `tool -u *** then deploy` and `tool --user *** then deploy`
- **AND** the second search returns no result
- **AND** the messages `open https://host?m=a@b then deploy` and `tool -u bob then deploy` come back unchanged

#### Scenario: Keys by their own shape are masked

- **GIVEN** one message `deploy K end` for each K: every known provider prefix followed by 36 letters and digits, a JWT of three parts, a run of 40 mixed characters, and a private key block
- **WHEN** an agent searches for `deploy`
- **THEN** each fragment is `deploy *** end`

#### Scenario: A credential at the edge of a fragment never shows in part

- **GIVEN** for each format of the three scenarios above, a message where `deploy` comes first and the credential starts 230 characters later
- **WHEN** an agent searches for `deploy`
- **THEN** no fragment holds any 6 characters in a row of a secret value

#### Scenario: Forms of a user and password flag are masked

- **GIVEN** V is `abc123` joined to `def456`, and the messages `tool --user=bob:V then deploy`, `tool -ubob:V then deploy` and `tool -su bob:V then deploy`
- **WHEN** an agent searches for `deploy`, and then for `abc123`
- **THEN** the fragments are `tool --user=*** then deploy`, `tool -u*** then deploy` and `tool -su *** then deploy`
- **AND** the second search returns no result

#### Scenario: Escaped spaces and quotes do not end a value

- **GIVEN** the messages `tool --passphrase cd\ gh\ ef then deploy`, `tool --password "ab\"cd ef" then deploy`, `{\"pass\": \"ab\\\"cd ef\"} then deploy`, `tool --password 'ab\'cd ef' then deploy`, `tool --password $'cd ef' then deploy`, `tool -e "DB_PASS=cd ef" then deploy` and `pass := "cd ef" then deploy`
- **WHEN** an agent searches for `deploy`, and then for `cd`, `gh` and `ef`
- **THEN** the fragments are `tool --passphrase *** then deploy`, `tool --password "***" then deploy`, `{\"pass\": \"***\"} then deploy`, `tool --password '***' then deploy`, `tool --password $'***' then deploy`, `tool -e "DB_PASS=***" then deploy` and `pass := "***" then deploy`
- **AND** the other three searches return no result

In the next two scenarios, P is a private key block of type `RSA PRIVATE KEY`: its begin line, two lines that each repeat `Ab1/Cd2+` 8 times, and its end line.

#### Scenario: A private key after a name and a line break is masked whole

- **GIVEN** a message made of `here is the key:`, a line break, P, a line break and `then deploy`
- **WHEN** an agent searches for `deploy`, and then for `Ab1/`
- **THEN** the fragment is `here is the key: *** then deploy`
- **AND** the second search returns no result

#### Scenario: An unquoted private key assignment is masked whole

- **GIVEN** the message `export PRIVATE_KEY=P then deploy`, and the message `omega PRIVATE_KEY=P zeta` where P has no end line
- **WHEN** an agent searches for `deploy`, for `omega`, for `Ab1/` and for `zeta`
- **THEN** the first two fragments are `export PRIVATE_KEY=*** then deploy` and `omega PRIVATE_KEY=***`
- **AND** the other two searches return no result

#### Scenario: A secret name before a Bearer value masks both words

- **GIVEN** V is `abc123` joined to `def456`, and the messages `X-Api-Key: Bearer V then deploy` and `token: Bearer V then deploy`
- **WHEN** an agent searches for `deploy`, and then for `abc123`
- **THEN** the fragments are `X-Api-Key: *** then deploy` and `token: *** then deploy`
- **AND** the second search returns no result

#### Scenario: A secret marker does not hide the next one

- **GIVEN** V is `abc123` joined to `def456`, and the messages `tool --with-token --password V then deploy` and `token: password: V then deploy`
- **WHEN** an agent searches for `deploy`, and then for `abc123`
- **THEN** the fragments are `tool --with-token --password *** then deploy` and `token: *** *** then deploy`
- **AND** the second search returns no result

#### Scenario: Two rules that overlap give one mask

- **GIVEN** V is `abc123` joined to `def456`, and the message `open https://token:V@host/x then deploy`, where the address rule finds `token:V` and the name rule finds `V@host/x`
- **WHEN** an agent searches for `deploy`, and then for `abc123`
- **THEN** the fragment is `open https://*** then deploy`
- **AND** the second search returns no result

#### Scenario: Markdown and code forms of a named value are masked

- **GIVEN** V is `hunter` joined to `Zebra9`, and the messages `**Password:** V then deploy`, ``- **Password:** `V` then deploy``, `**Password**: V then deploy`, `` `DB_PASSWORD`: `V` then deploy ``, `` `API_TOKEN`=V then deploy ``, `os.environ["DB_PASSWORD"] = "V" then deploy`, `config['password'] = 'V' then deploy`, `__Password:__ V then deploy`, `` `password:` `V` then deploy `` and `**Authorization:** Bearer V then deploy`
- **WHEN** an agent searches for `then deploy`, and then for V and for `hunter`
- **THEN** the first answer holds 10 fragments, and none holds `hunter`
- **AND** the other two searches return no result

#### Scenario: Text joined to a backtick is part of the value

- **GIVEN** V is `hunter` joined to `Zebra9`, and the messages ``curl -u `whoami`:V https://h then deploy``, ``curl --user `whoami`:V https://h then deploy``, ``DB_PASS=`hostname`-V then deploy`` and ``tool --password `hostname`-V then deploy``
- **WHEN** an agent searches for `then deploy`, and then for `hunter`
- **THEN** the first answer holds 4 fragments, and none holds `hunter`
- **AND** the second returns no result

#### Scenario: A scheme in backticks does not end the header

- **GIVEN** V is `hunter` joined to `Zebra9`, and the messages ``Authorization: `Bearer` V then deploy``, ``Authorization: `ApiKey` V then deploy``, ``**Authorization:** `Bearer` V then deploy``, ``- `Authorization`: `Basic` `V` then deploy`` and ``curl -H "Authorization: `echo Bearer` V" h then deploy``
- **WHEN** an agent searches for `then deploy`, and then for `hunter`
- **THEN** the first answer holds 5 fragments, and none holds `hunter`
- **AND** the second returns no result

#### Scenario: A Markdown label in prose loses one word

- **GIVEN** the message `**Key:** the main idea`
- **WHEN** an agent searches for `main idea`, and then for `the`
- **THEN** the first answer holds one fragment with `main idea`
- **AND** the second returns no result

#### Scenario: Three asterisks already in a text cause no error

- **GIVEN** the message `*** token: *** end of note`
- **WHEN** an agent searches for `of note`
- **THEN** the answer holds one result

#### Scenario: Keys of more providers are masked

- **GIVEN** one message `deploy K end` for each K: `dop_v1_`, `doo_v1_`, `dor_v1_`, `shpat_`, `shpca_`, `shppa_`, `shpss_`, `hvs.`, `SG.`, `rk_live_`, `rk_test_`, `sk_live_`, `AGE-SECRET-KEY-`, `pk_1234_`, `hf_` and `pypi-`, each followed by 36 letters and digits
- **AND** the message `deploy https://hooks.slack.com/services/T0/B0/abcdefgh end`, and the message `call hf_hub_download then deploy`
- **WHEN** an agent searches for `deploy`
- **THEN** the fragments are `deploy *** end` for each key, `deploy https://hooks.slack.com/services/*** end` and `call hf_hub_download then deploy`

#### Scenario: A flag that ends in u after a digit is masked

- **GIVEN** the message `curl -4u bob:V then deploy`, where V is `hunter` joined to `Zebra9`
- **WHEN** an agent searches for `deploy`
- **THEN** the fragment is `curl -4u *** then deploy`

#### Scenario: Invisible characters do not split a name from its value

- **GIVEN** V is `hunter` joined to `Zebra9`, and the message `password`, U+200B, `=V then de`, U+202E, `ploy`
- **WHEN** an agent searches for `dep`, U+200B, `loy`
- **THEN** the fragment is `password=*** then deploy`

#### Scenario: White space in the query is collapsed

- **GIVEN** the message `git commit now`
- **WHEN** an agent searches for `git`, two spaces, `commit`, and then for `commit`, a line break, `now`
- **THEN** each answer holds one result

#### Scenario: The detector withholds what the mask missed

- **GIVEN** the messages `deploy now: the token is K1` and `deploy K2 end`
- **WHEN** an agent searches for `deploy`
- **THEN** both results have `fragment` null and `withheld` true, with `date`, `role`, `project` and `session_id`
- **AND** `total` is 2

#### Scenario: A match that touches a reported credential gives no result

- **GIVEN** the message `the token is K1`
- **WHEN** an agent searches for the first 8 characters of K1, for `token is q`, for `token is x`, and for `token is ` with the whole of K1
- **THEN** every answer has empty `results` and `total` 0

#### Scenario: Part of a word near a credential gives no result

- **GIVEN** the message `pin 4821 and the token is K1`
- **WHEN** an agent searches for `pin 4`, for `pin 5`, and then for `the token`
- **THEN** the first two answers have empty `results` and `total` 0
- **AND** the third holds one result with `fragment` null and `withheld` true

#### Scenario: A later clean occurrence gives the fragment

- **GIVEN** one message made of `the token is K1`, 600 characters of other words, and `the mLx9 chip`
- **WHEN** an agent searches for `mLx9`, which K1 also holds
- **THEN** `total` is 1, and the fragment holds `the mLx9 chip` with `withheld` false

#### Scenario: A failing detector withholds the fragment

- **GIVEN** a detector that returns an error, and a message `deploy now`
- **WHEN** an agent searches for `deploy`, and then for `depl`
- **THEN** the first answer holds one result with `fragment` null and `withheld` true
- **AND** the second has empty `results` and `total` 0

### Requirement: Transcript search stays in the caller's project by default

A transcript search SHALL return only messages whose `cwd` lies inside the repository folder of the caller's workspace, or inside one of its worktrees. Paths SHALL be compared in canonical form, by whole components. A folder that no longer exists SHALL be compared through its nearest existing parent, with `..` resolved. `all_projects: true` SHALL widen the search to every project that is not archived, without a dialog. A caller without a Nergal session has no project: without `all_projects: true` the call SHALL fail with `invalid_args`, with a message that names `all_projects`. `all_projects` without the transcript scope SHALL fail with `invalid_args`. This is a default that keeps results relevant. It is not a barrier.

With and without `all_projects`, a message whose `cwd` lies inside the repository folder or a worktree folder of an archived workspace SHALL give no result, unless a folder of a workspace that is not archived holds that `cwd` at least as closely.

#### Scenario: Only the caller's project is searched by default

- **GIVEN** a caller in a workspace with the repository `/r/app` and one worktree `/w/app-fix`
- **AND** conversations with `deploy` whose working directories are `/r/app/src`, `/w/app-fix`, `/r/app-old` and `/r/other`
- **WHEN** it searches for `deploy`, and then with `all_projects` true
- **THEN** the first answer holds the results of `/r/app/src` and `/w/app-fix` only
- **AND** the second holds 4, and no dialog opens

#### Scenario: A folder inside an archived workspace stays out

- **GIVEN** an archived workspace with the repository `/r/old`
- **AND** conversations with `deploy` whose working directories are `/r/old/packages/web` and `/r/old/.worktrees/gone`, a worktree without a session record
- **WHEN** an agent searches for `deploy` with `all_projects` true
- **THEN** `results` is empty and `total` is 0

#### Scenario: A lost folder written with two dots stays out

- **GIVEN** an archived workspace at `/r/old`
- **AND** a conversation with `deploy` whose working directory is `/r/other/../old/gone`, which no longer exists
- **WHEN** an agent searches for `deploy` with `all_projects` true
- **THEN** `results` is empty and `total` is 0

#### Scenario: A visible workspace inside an archived one is searched

- **GIVEN** an archived workspace at `/r/old` and a workspace at `/r/old/apps/live`
- **AND** conversations with `deploy` whose working directories are `/r/old/apps/live/src` and `/r/old/apps`
- **WHEN** an agent searches for `deploy` with `all_projects` true
- **THEN** the answer holds only the result of `/r/old/apps/live/src`

#### Scenario: An archived workspace below the project stays out

- **GIVEN** a caller in a workspace at `/r/app` and an archived workspace at `/r/app/legacy`
- **AND** conversations with `deploy` whose working directories are `/r/app/src` and `/r/app/legacy/src`
- **WHEN** it searches for `deploy` without `all_projects`
- **THEN** the answer holds only the result of `/r/app/src`

#### Scenario: A caller outside Nergal must name all_projects

- **WHEN** a caller without a Nergal session searches for `deploy`, then with `all_projects` true
- **THEN** the first call fails with `invalid_args` and a message that holds `all_projects`
- **AND** the second returns the results
- **AND** `all_projects` true with `scopes` `[{"kind":"vault"}]` fails with `invalid_args`

### Requirement: Transcript search follows the history window

The search SHALL read only conversations changed inside the history window. `days_back` (1 to 365) SHALL widen it and never narrow it. With a setting of 0, only conversations of live sessions count. `days_back` without the transcript scope SHALL fail with `invalid_args`.

#### Scenario: days_back widens the transcript search

- **GIVEN** a history window of 7 days and an ended conversation with `deploy`, last changed 30 days ago
- **WHEN** an agent searches for `deploy` without `days_back`, then with `days_back` 60
- **THEN** the first answer holds no result and the second holds one
- **AND** with a history window of 0 the second holds none and a `note`
- **AND** `days_back` 60 with `scopes` `[{"kind":"vault"}]` fails with `invalid_args`

### Requirement: Transcript search opens only the transcripts folder

The search SHALL read `~/.claude/projects` although `~/.claude` is a protected folder. It SHALL open nothing else under `~/.claude`, and no other protected folder. It SHALL NOT follow links.

#### Scenario: Other protected folders stay closed

- **GIVEN** a conversation with `deploy` in each of `~/.claude`, `~/.claude/other` and a folder under `~/.codex`
- **WHEN** the setting `transcripts_directory` names each of these folders in turn, and an agent searches for `deploy`
- **THEN** every answer holds no result

#### Scenario: A link out of the transcripts folder is not followed

- **GIVEN** the default transcripts folder holds a link to a folder, and a link to a file, under `~/.codex` with conversations that hold `deploy`
- **WHEN** an agent searches for `deploy`
- **THEN** `results` is empty

### Requirement: A long transcript search returns what it has

The search SHALL read conversations in the order of their last change, newest first. It SHALL stop no later than 45 seconds after the call started. That time includes waiting and the other scopes. It then SHALL return the matches found so far, with `truncated` true. `searched` and `eligible` count conversations. A complete search SHALL report `truncated` false. The limit SHALL also hold between the messages of one record and between the matches of one message. A line of a conversation longer than 8 MB SHALL be skipped, and nothing of it SHALL count.

#### Scenario: A search that runs out of time returns the newest part

- **GIVEN** conversation `C2` changed today and `C1` changed yesterday, both with `deploy`, and a time limit that ends after the first conversation
- **WHEN** an agent searches for `deploy`
- **THEN** `results` holds only `C2`, `truncated` is true, `searched` is 1 and `eligible` is 2

#### Scenario: A line longer than 8 MB is skipped

- **GIVEN** a conversation with an assistant line of 9,000,000 characters that holds `deploy`, followed by the line `deploy short`
- **WHEN** an agent searches for `deploy`
- **THEN** `total` is 1, the fragment is `deploy short` and `truncated` is false

#### Scenario: The time limit ends between two matches of one message

- **GIVEN** one message `deploy deploy`, a detector that reports the whole message as a credential, and a limit that ends after the first match was judged
- **WHEN** an agent searches for `deploy`
- **THEN** `results` is empty, `truncated` is true and `searched` is 0

#### Scenario: The time limit ends between two messages of one record

- **GIVEN** one record with the assistant text `deploy one` and the command `deploy two`, and a limit that ends while the first is judged
- **WHEN** an agent searches for `deploy`
- **THEN** `results` holds only `deploy one`, and `truncated` is true

#### Scenario: Earlier work shortens the transcript search

- **GIVEN** a call whose other scopes used the whole 45 seconds, with one hit, and a conversation with `deploy`
- **WHEN** the transcript part runs
- **THEN** the answer keeps the hit, and `transcripts` has empty `results`, `searched` 0 and `truncated` true

### Requirement: The CLI says that a confirmation dialog is waiting

While a `nergal ctl` call waits for a confirmation dialog, the CLI SHALL print one line on stderr. The line SHALL say that a dialog is open in Nergal and how many seconds are left. It SHALL also say that stopping the command closes the dialog and starts a cooldown. When `--timeout` leaves less time than the dialog, the line SHALL give the `--timeout` seconds instead and name `--timeout`. The line SHALL appear only when the running app reports the dialog. A call with no dialog SHALL print no such line. stdout, the `--json` envelope and the exit code SHALL stay as without the line. The result of the MCP `ctl` tool SHALL NOT change. A CLI and an app of different versions SHALL exchange the answer as before, with no line.

#### Scenario: Waiting line with the default timeout

- **GIVEN** agent control is on, free mode is off and the Nergal window is ready
- **WHEN** the user runs `nergal ctl settings.set key=claude_binary value=/opt/x`
- **THEN** stderr SHALL get `nergal: a confirmation dialog is open in Nergal; answer it within 90 s. If this command stops first, the dialog closes and a cooldown starts.` before any answer

#### Scenario: Waiting line with a short timeout

- **GIVEN** the app reports a dialog of 90 seconds
- **WHEN** the call runs with `--timeout 10`
- **THEN** stderr SHALL get `nergal: a confirmation dialog is open in Nergal; this command stops waiting in 10 s (--timeout). Then the dialog closes and a cooldown starts.`

#### Scenario: The answer is unchanged by the line

- **GIVEN** the app reports a dialog and then answers `{"ok":true,"command":"settings.set","result":{}}`
- **WHEN** the call runs with `--json`
- **THEN** stdout SHALL hold only that envelope and the exit code SHALL be `0`

#### Scenario: No line without a dialog

- **GIVEN** agent control is on and free mode is on
- **WHEN** the user runs `nergal ctl settings.set key=claude_binary value=/opt/x`
- **THEN** the CLI SHALL print no waiting line

#### Scenario: No line when the window is not ready

- **GIVEN** free mode is off and the Nergal window is not ready
- **WHEN** a destructive call runs
- **THEN** the CLI SHALL print no waiting line and the reason SHALL be `frontend_unavailable`

#### Scenario: New CLI with an older app

- **GIVEN** the running app predates this change
- **WHEN** a destructive call runs and the user allows it
- **THEN** the CLI SHALL print the same answer as before and no waiting line

#### Scenario: Older CLI with a new app

- **GIVEN** the CLI predates this change and the app is new
- **WHEN** a destructive call raises the dialog
- **THEN** the first and only message the CLI receives for that call SHALL be the answer

#### Scenario: MCP tool call with a dialog

- **GIVEN** an agent calls the `ctl` tool with a destructive command, also with an extra `"notices": true`
- **WHEN** the dialog opens and the user denies it
- **THEN** the connection SHALL carry only the tool result, with reason `confirmation_denied` as before

#### Scenario: The caller leaves after the waiting line

- **GIVEN** a CLI caller asked for the line, received it, and its dialog is open
- **WHEN** the caller closes its connection
- **THEN** the dialog SHALL close, the agent activity SHALL record the call as `cancelled`, and no dialog SHALL stay pending

### Requirement: The cooldown refusal explains itself

The `confirmation_cooldown` message SHALL state how the dialog that started the cooldown ended: denied, not answered, or closed because the caller stopped waiting. It SHALL state the seconds left, rounded up. The reason code, the exit code and the cooldown lengths SHALL NOT change. The message is the same for the CLI and the MCP tool.

The message SHALL be `<dialog> <ending>; retry in <n> s`, with every combination of:

- dialog: `the last confirmation dialog of this caller` for a destructive call, `the last dialog to turn a switch on` for a switch;
- ending: `was denied`, `was not answered`, or `was closed because the command stopped waiting`.

#### Scenario: Cooldown after a denied destructive call

- **GIVEN** the user denied a destructive dialog of this caller 13 seconds ago
- **WHEN** the caller makes another destructive call
- **THEN** the message SHALL be `the last confirmation dialog of this caller was denied; retry in 17 s`

#### Scenario: Cooldown after the caller stopped waiting

- **GIVEN** a destructive call of this caller ran with `--timeout 10` and ended 0.5 seconds ago with its dialog open
- **WHEN** the caller makes another destructive call
- **THEN** the message SHALL be `the last confirmation dialog of this caller was closed because the command stopped waiting; retry in 30 s`

#### Scenario: Cooldown after an unanswered switch dialog

- **GIVEN** a switch-enabling dialog got no answer 18 seconds ago
- **WHEN** an agent runs `agent-control.set enabled=true`
- **THEN** the message SHALL be `the last dialog to turn a switch on was not answered; retry in 42 s`

### Requirement: Opening through ctl says that focus did not move

`palette.set` and `quake.set` SHALL NOT take keyboard focus when they open their surface. A call that opens a closed surface SHALL add a `note` string to its result. The note SHALL be `Keyboard focus did not move; the user takes it with a click or the palette shortcut.` for the palette. It SHALL be `Keyboard focus did not move; the user takes it with a click or the quake shortcut.` for the quake terminal. A call that closes the surface, or finds it already open, SHALL NOT add `note`. The other result fields SHALL stay as they are. The help of both commands SHALL say that they do not take keyboard focus.

#### Scenario: Opening the palette

- **GIVEN** the palette is closed
- **WHEN** an agent runs `palette.set open=true`
- **THEN** the result SHALL be `{"open": true, "note": "Keyboard focus did not move; the user takes it with a click or the palette shortcut."}`

#### Scenario: Opening the quake terminal

- **GIVEN** the quake terminal of the active session is closed with shell `s1`
- **WHEN** an agent runs `quake.set open=true`
- **THEN** the result SHALL hold `open` `true`, `shells` `["s1"]` and the quake `note`

#### Scenario: No note when nothing opens

- **GIVEN** the palette and the quake terminal are open
- **WHEN** an agent runs `palette.set` and `quake.set` with `open=true`, then with `open=false`, then with `open=false` again
- **THEN** no result SHALL hold `note`

#### Scenario: Help says that focus stays

- **WHEN** a caller runs `nergal ctl help`
- **THEN** the summaries of `palette.set` and `quake.set` SHALL contain `does not take keyboard focus`

### Requirement: Obsidian commands for vault notes

The registry SHALL hold `obsidian.config-get`, `obsidian.config-set`, `obsidian.uri`, `obsidian.pre-bootstrap`, `obsidian.create-project-note`, `obsidian.templates`, `obsidian.quick-capture`, `obsidian.pin`, `obsidian.unpin`, `obsidian.pins`, `obsidian.read-note`, `obsidian.resolve-note`, `obsidian.reinject-note` and `obsidian.injection-tier`. `obsidian.config-get` SHALL return the resolved config of a workspace and `enabled`. `obsidian.config-set` SHALL take `{workspace_id, config}`, SHALL be destructive with rule `always`, SHALL reject unknown config fields, and SHALL merge: only the fields present in `config` change and every other field, including `default_pinned_note_paths`, keeps its value. The call SHALL check each field it carries by the type of the field, and SHALL check the resulting config again in the executor after the dialog, against the stored row read at that moment (the base of the merge is the stored row, not the config resolved with the global override file; the root used for the checks is the stored `vault_root`, and a call that carries path fields with no stored root and no `vault_root` of its own SHALL return `no_vault`). The result SHALL list in `shadowed_by_override` every saved field that the global override file also sets, because `config-get` returns the override value and the agent would otherwise see no change. `vault_root` is an absolute folder: it SHALL pass "Vault file access rules" as a root. `quick_capture_path` is a note file: absolute, inside the vault root, extension `.md` after the normalization the app already applies. A relative note or folder path SHALL return `path_denied` naming the field, and every checked note and folder path SHALL be stored as the canonical path that the check returns. When the resulting config has no `vault_root` (the call clears it, or none is stored), a call that carries a path field with a value SHALL return `no_vault` and store nothing. `templates_path` is a folder: absolute, inside the vault root, with no `.md` requirement and no `.obsidian` or `.git` component. `search_subdir` is relative to the vault: no leading `/`, no `..` and no `.obsidian` or `.git` component. Each entry of `default_pinned_note_paths` is a note path, vault-relative or absolute, and SHALL resolve inside the vault with the `.md` rule; each entry SHALL be stored as the canonical path, so a vault-relative entry is stored absolute and a new session pins it. `vault_name` and `render_wikilinks` SHALL NOT be checked. `session_log_path`, `moc_path` and `backlinks_enabled` are unknown config fields. A failing field SHALL return `path_denied` naming the field, before the dialog and again before the write. When `vault_root` is in the call, every stored path field SHALL be checked against the new root; otherwise a stored value that the call does not carry SHALL NOT block the call, even when it lies outside the vault. The dialog details SHALL list each path field of the resulting config. `obsidian.uri`, `obsidian.pre-bootstrap`, `obsidian.templates`, `obsidian.pins`, `obsidian.read-note`, `obsidian.resolve-note` and `obsidian.injection-tier` SHALL be non-destructive reads. `obsidian.create-project-note` SHALL take `{workspace_id, target_path}` only and SHALL NOT take `suggested_layout`: it SHALL return `no_vault` when the workspace has no stored config row with a `vault_root`, and SHALL NOT copy a sibling workspace's vault or write any config field. `obsidian.create-project-note` and `obsidian.quick-capture` SHALL write only inside the workspace vault, SHALL never overwrite an existing note, and SHALL be non-destructive. `obsidian.pin`, `obsidian.unpin` and `obsidian.reinject-note` SHALL take `session_id` and a note path, SHALL reject a path outside the session's vault with `path_denied` (a stale pin outside the vault is removed by the user in the pin panel, not by the command), and SHALL be non-destructive. `obsidian.reinject-note` into a session other than the caller's SHALL apply the readiness rules of `session.send`: `not_ready` when the agent is busy or the user has a draft in its input. `obsidian.templates` SHALL list the templates of the workspace and SHALL move the watcher of the open window only when the workspace is the one the window shows. `obsidian.quick-capture` SHALL write the block of the window capture, which ends with the line `#nergal-inbox`, and SHALL open the note without following a symbolic link in any component of the path, so a link placed after the check returns `path_denied` and writes nothing. The command `obsidian_open_uri` stays a human-only action because it opens another application.

#### Scenario: Read the config

- **GIVEN** workspace `W1` has a vault root configured
- **WHEN** an agent runs `nergal ctl obsidian.config-get workspace_id=W1 --json`
- **THEN** the result SHALL hold `enabled` as `true` and the resolved `vault_root`

#### Scenario: Changing the vault root asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl obsidian.config-set workspace_id=W1 --args '{"workspace_id":"W1","config":{"vault_root":"/srv/notes"}}'`
- **THEN** a dialog SHALL list the path fields of the resulting config before it changes

#### Scenario: Config-set merges

- **GIVEN** the workspace config holds a quick-capture path and two default pins inside `/srv/notes`
- **WHEN** an agent sets only `render_wikilinks` to `false`
- **THEN** the quick-capture path and both default pins SHALL be unchanged

#### Scenario: A quick capture path outside the vault is refused

- **GIVEN** the vault root is `/srv/notes`
- **WHEN** an agent sets `quick_capture_path` to `/srv/repo/CLAUDE.md`
- **THEN** the error reason SHALL be `path_denied`, no dialog SHALL show and the config SHALL NOT change

#### Scenario: A dot-dot escape is refused

- **WHEN** an agent sets `templates_path` to `/srv/notes/../repo`
- **THEN** the error reason SHALL be `path_denied`

#### Scenario: Quick capture appends in the vault

- **GIVEN** the workspace has a quick-capture note path inside the vault
- **WHEN** an agent runs `nergal ctl obsidian.quick-capture workspace_id=W1 text="idea"`
- **THEN** the note SHALL end with a new entry holding `idea` and the tag line, and the result SHALL hold the note path

#### Scenario: Project note never overwrites

- **GIVEN** the target note already exists with the body `keep me`
- **WHEN** an agent runs `nergal ctl obsidian.create-project-note workspace_id=W1 target_path=Projects/Alpha/index.md`
- **THEN** the note body SHALL still be `keep me` and the result SHALL hold `"created":false`

#### Scenario: Project note never touches the config

- **GIVEN** workspace `W2` has no stored obsidian config and a sibling workspace has a vault
- **WHEN** an agent runs `nergal ctl obsidian.create-project-note workspace_id=W2 target_path=Projects/Beta/index.md`
- **THEN** the error reason SHALL be `no_vault` and the stored config of `W2` SHALL NOT exist

#### Scenario: Folder fields accept folders

- **GIVEN** the vault root is `/srv/notes`
- **WHEN** an agent sets `templates_path` to `/srv/notes/Templates`
- **THEN** `/srv/notes/Templates` SHALL be stored and SHALL NOT be refused for lacking `.md`

#### Scenario: A relative search subdir with dot-dot is refused

- **WHEN** an agent sets `search_subdir` to `../repo`
- **THEN** the error reason SHALL be `path_denied` naming `search_subdir`

#### Scenario: A stored value outside the vault does not block an unrelated change

- **GIVEN** the stored `templates_path` lies outside the vault
- **WHEN** an agent sets only `render_wikilinks` to `false`
- **THEN** the call SHALL succeed

#### Scenario: The vault root changes during the dialog

- **GIVEN** the dialog for a `templates_path` change is open and the user then changes `vault_root` in Settings
- **WHEN** the user clicks "Allow"
- **THEN** the executor SHALL check the path against the new root and SHALL return `path_denied` when it is outside

#### Scenario: A null vault root does not unlock the path fields

- **GIVEN** the vault root is `/srv/notes`
- **WHEN** an agent sets `vault_root` to `null` and `quick_capture_path` to `/srv/repo/CLAUDE.md` in one call
- **THEN** the error reason SHALL be `no_vault` or `path_denied` and the config SHALL NOT change

#### Scenario: A relative note or folder path is refused

- **WHEN** an agent sets `quick_capture_path` to `proj/inbox.md`
- **THEN** the error reason SHALL be `path_denied` naming `quick_capture_path` and the config SHALL NOT change

#### Scenario: Default pins are stored as canonical paths

- **GIVEN** the vault root is `/srv/notes` and `/srv/notes/Projects/Alpha.md` exists
- **WHEN** an agent sets `default_pinned_note_paths` to `["Projects/Alpha.md"]`
- **THEN** the stored list SHALL be `["/srv/notes/Projects/Alpha.md"]`

#### Scenario: A templates read does not move the watcher of another workspace

- **GIVEN** the open window shows the templates of `W2`
- **WHEN** an agent runs `nergal ctl obsidian.templates workspace_id=W1`
- **THEN** the templates of `W1` SHALL be listed and the watcher SHALL NOT change

#### Scenario: A quick capture ends with the inbox tag line

- **GIVEN** the workspace has a quick-capture note path inside the vault
- **WHEN** an agent runs `nergal ctl obsidian.quick-capture workspace_id=W1 text="idea"`
- **THEN** the note SHALL end with the lines `idea`, an empty line and `#nergal-inbox`

#### Scenario: A global override root does not give a workspace a vault

- **GIVEN** workspace `W2` has no stored config row and the global override file sets `vault_root`
- **WHEN** an agent runs `nergal ctl obsidian.create-project-note workspace_id=W2 target_path=Projects/Beta/index.md`
- **THEN** the error reason SHALL be `no_vault` and no note SHALL be written

#### Scenario: Unpin refuses a path outside the vault

- **GIVEN** session `S1` has a vault at `/srv/vault`
- **WHEN** an agent runs `nergal ctl obsidian.unpin session_id=S1 path=/srv/outside.md`
- **THEN** the error reason SHALL be `path_denied` and the pin list SHALL NOT change

#### Scenario: Reinjecting into another session with a draft is refused

- **GIVEN** session `S2` has text typed in its input box
- **WHEN** an agent in `S1` runs `nergal ctl obsidian.reinject-note session_id=S2 path=Pinned.md`
- **THEN** the error reason SHALL be `not_ready` and nothing SHALL be pasted

#### Scenario: Pin outside the vault

- **GIVEN** session `S1` has a vault at `/srv/vault`
- **WHEN** an agent runs `nergal ctl obsidian.pin session_id=S1 path=/etc/hosts`
- **THEN** the error reason SHALL be `path_denied` and the pin list SHALL NOT change

#### Scenario: A retired setting is an unknown field

- **WHEN** an agent sends `config` `{"moc_path": "/srv/notes/MOCs", "render_wikilinks": false}`
- **THEN** the error reason SHALL be `invalid_args` with the message "`moc_path` is not an Obsidian setting"
- **AND** no dialog SHALL show and `render_wikilinks` SHALL keep its value

### Requirement: A timed out read ends its processes

On Linux and macOS, every `git` and `gh` process that agent control starts in its read pool SHALL run in its own process group. This includes the read steps of a command that changes state. When the deadline of the process passes, the system SHALL send `SIGTERM` to the group and `SIGKILL` at most 2 seconds later. It SHALL signal a group only while the group leader's process id still belongs to this read.

#### Scenario: A hung read is killed and frees its slot

- **GIVEN** a local read pool of 1 slot and a read limit of 1 s
- **AND** a read whose `git` process writes its process id to a file and then sleeps 30 s
- **WHEN** the read runs
- **THEN** the error reason is `command_timeout`
- **AND** within 5 s of that answer the pool has 1 free slot and the process id is gone

#### Scenario: A grandchild dies with its read

- **GIVEN** a read limit of 1 s and a read whose `git` process starts a 30 s sleep, records its process id and waits for it
- **WHEN** the read runs
- **THEN** the error reason is `command_timeout`
- **AND** within 5 s the sleep process is gone

#### Scenario: A process that ignores the first signal is still killed

- **GIVEN** a read limit of 1 s and a read process that ignores `SIGTERM`, records its process id and sleeps 30 s
- **WHEN** the read runs
- **THEN** the error reason is `command_timeout`
- **AND** within 5 s of that answer the process is gone and the slot is free

#### Scenario: A hung gh read is killed with its children

- **GIVEN** a network read pool of 1 slot, a read limit of 1 s and a `gh` program that starts a 30 s sleep, records its process id and waits
- **WHEN** a read calls `gh pr list`
- **THEN** the error reason is `command_timeout`
- **AND** within 5 s the sleep process is gone and the slot is free

#### Scenario: A read process can clean up before it dies

- **GIVEN** a read limit of 1 s and a read process that on `SIGTERM` creates the file `termed` and exits
- **WHEN** the read runs
- **THEN** within 5 s the file `termed` exists

### Requirement: A timed out read frees its slot

The system SHALL free the pool slot also when a process outside the group still holds the command output. After the read deadline the read SHALL start no further `git` or `gh` process. A read step with a `git` or `gh` process cut by any deadline SHALL end as `command_timeout`. A cut `gh` call SHALL end its command as `command_timeout`, before any dialog.

#### Scenario: A cut gh call ends the merge dialog as a timeout

- **GIVEN** a read limit of 6 s, so the `gh` deadline is 5.5 s, and a `gh` program whose `pr view` sleeps 30 s
- **WHEN** a session calls `pr.merge` with workspace `W1` and pull request 7
- **THEN** the error reason is `command_timeout`
- **AND** no confirmation dialog is shown

#### Scenario: A grandchild holding the output cannot keep the slot

- **GIVEN** a read limit of 1 s and a read whose `git` process leaves a 30 s background sleep on its output and exits at once
- **WHEN** the read runs
- **THEN** the error reason is `command_timeout`
- **AND** within 5 s the sleep process is gone and the slot is free

#### Scenario: A grandchild that left the group cannot keep the slot

- **GIVEN** Linux, a read limit of 1 s and a read process that starts a 30 s sleep in a new session on the same output
- **WHEN** the read runs
- **THEN** the error reason is `command_timeout`
- **AND** within 5 s of that answer the slot is free

#### Scenario: A chain of commands stops at the deadline

- **GIVEN** a read limit of 1 s and a read that runs a 30 s `git` command, then a `git` command that creates the file `second`
- **AND** the read ignores the failure of both commands and reports success
- **WHEN** the read runs
- **THEN** the error reason is `command_timeout`
- **AND** after the slot is free the file `second` does not exist

### Requirement: The deadline changes only the read pool

A `git status` of the read pool SHALL NOT write the index. A cut `git` process that ends on `SIGTERM` SHALL leave no index lock. The effect of a command that changes state and the `git` and `gh` calls of the window SHALL NOT be ended or changed by the read deadline.

#### Scenario: A git status of a read leaves the index unwritten

- **GIVEN** a repository with 5 committed files whose timestamps changed and whose content did not
- **WHEN** a ctl read runs `git status --porcelain`, and then a ctl command that changes state runs it
- **THEN** the index file is not rewritten by the read
- **AND** the index file is rewritten by the other command

#### Scenario: A cut git diff leaves no index lock

- **GIVEN** a read limit of 2 s and a repository whose clean filter sleeps 30 s only while `.git/index.lock` exists
- **AND** one committed file whose timestamp changed
- **WHEN** a read runs `git diff HEAD`
- **THEN** the error reason is `command_timeout`
- **AND** after the slot is free `.git/index.lock` does not exist

#### Scenario: A write outlives the read limit

- **GIVEN** a read limit of 1 s and a ctl command that changes state, whose `git` process sleeps 2 s and then creates the file `done`
- **WHEN** the command runs
- **THEN** it reports success
- **AND** the file `done` exists

#### Scenario: A read that ends in time returns its whole output

- **GIVEN** a read limit of 30 s and a read whose `git` process prints 3000000 zero bytes
- **WHEN** the read runs
- **THEN** it reports success with an output of exactly 3000000 bytes
