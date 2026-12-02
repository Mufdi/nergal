## MODIFIED Requirements

### Requirement: Codex adapter implements AgentAdapter via FileHooks transport

The system SHALL ship a `CodexAdapter` in `src-tauri/src/agents/codex/mod.rs` that implements `AgentAdapter` and declares `Transport::FileHooks { settings_path: <resolved hooks path>, hook_event_names: [...] }`. The resolved hooks path SHALL come from `resolve_codex_hooks_path` (`$CODEX_HOME/hooks.json` when `CODEX_HOME` is set and non-empty, otherwise `~/.codex/hooks.json`). The declared event names SHALL be the events the install registers. `PermissionRequest` is not among them: Codex supports it, but Nergal installs no blocking `ask-user` hook for Codex, and a non-blocking `send` hook could not satisfy the ask:user flow. The adapter SHALL reuse the foundation's Unix socket and dispatch infrastructure — no new transport machinery.

#### Scenario: Adapter declares FileHooks transport with Codex paths

- **WHEN** `CodexAdapter::transport()` is called
- **THEN** it SHALL return `Transport::FileHooks { settings_path: resolve_codex_hooks_path(...), hook_event_names: ["SessionStart", "SessionEnd", "PreToolUse", "PostToolUse", "UserPromptSubmit", "Stop"] }`

#### Scenario: Hook event arrives via shared Unix socket

- **WHEN** Codex fires a hook (e.g., `PreToolUse`) configured by the Codex hooks install
- **AND** the hook command is `nergal hook send pre-tool --agent codex`
- **THEN** the existing `/tmp/nergal.sock` server SHALL receive the JSON payload
- **AND** the foundation's dispatcher SHALL resolve `agent_id == 'codex'` from the `nergal_session_id` and route the parse step to `CodexAdapter`

### Requirement: setup_agent('codex') writes hooks.json with nergal entries

The system SHALL provide a Codex hooks install that merges Nergal's hook entries into `~/.codex/hooks.json`. The install SHALL run only when the user activates "Configure" in the hooks dialog. Nergal's entries SHALL be `SessionStart`, `SessionEnd`, `PreToolUse`, `PostToolUse`, `Stop` and `UserPromptSubmit`, each with matcher `"*"` and a `nergal hook send <label> --agent codex` command. `UserPromptSubmit` SHALL NOT use `inject-edits`, because that command consumes pending Claude Code plan edits. The install SHALL NOT reorder or remove existing entries other than obsolete Nergal ones. The hooks file SHALL come from the pure resolver `resolve_codex_hooks_path(codex_home: Option<OsString>, home: Option<PathBuf>)`: `$CODEX_HOME/hooks.json` when `CODEX_HOME` is set and non-empty, otherwise `~/.codex/hooks.json`. Existing non-nergal hook entries SHALL be preserved. The install SHALL NOT panic on a malformed file. The install SHALL fail with an error, leaving the file bytes unchanged, when the file is not valid JSON, its root is not an object, `hooks` is present but not an object, or a Nergal event value is not an array. When an install changes the file, the system SHALL first copy the old file to `hooks.json.bak` and then write atomically. When the merge changes nothing, the system SHALL NOT write the file or the backup. The system SHALL NOT edit Codex's `config.toml`.

#### Scenario: Setup on fresh Codex install

- **WHEN** the install runs and `hooks.json` does not exist
- **THEN** the file SHALL be created with the six Nergal events, each holding one entry with matcher `"*"`
- **AND** no `.bak` file SHALL be created

#### Scenario: Each event runs its pinned command

- **WHEN** the install writes the file
- **THEN** `SessionStart` SHALL run `nergal hook send session-start --agent codex`, `SessionEnd` `nergal hook send session-end --agent codex`, `PreToolUse` `nergal hook send pre-tool --agent codex`, `PostToolUse` `nergal hook send post-tool --agent codex`, `Stop` `nergal hook send stop --agent codex` and `UserPromptSubmit` `nergal hook send user-prompt --agent codex`
- **AND** no entry SHALL contain `inject-edits`

#### Scenario: Existing Nergal entries keep their position

- **GIVEN** `hooks.json` holds a user `Stop` entry, then the canonical Nergal `Stop` entry, then another user `Stop` entry
- **WHEN** the install runs
- **THEN** the three entries SHALL keep that order

#### Scenario: The path resolver picks CODEX_HOME

- **WHEN** `resolve_codex_hooks_path(Some("<dir>"), Some("<home>"))` runs
- **THEN** it SHALL return `<dir>/hooks.json`
- **AND** `Some("")` or `None` for `codex_home` with `Some("<home>")` SHALL return `<home>/.codex/hooks.json`
- **AND** `None` for both SHALL return no path
- **AND** transport and install SHALL both call this pure function, so no test mutates the environment

#### Scenario: Setup with existing user hooks

- **WHEN** the install runs and `hooks.json` holds a user `PostToolUse` entry with command `echo bash`
- **THEN** the user entry SHALL stay first and unchanged
- **AND** the Nergal entry SHALL be appended after it
- **AND** any obsolete Nergal entry from older versions SHALL be removed
- **AND** `hooks.json.bak` SHALL hold the previous bytes

#### Scenario: Re-running the install changes nothing

- **GIVEN** `hooks.json` is the output of a completed install
- **WHEN** the install runs again
- **THEN** the file bytes SHALL be identical
- **AND** the modification time of `hooks.json` and the absence of a new `.bak` SHALL show no write

#### Scenario: Invalid JSON is never replaced

- **GIVEN** `hooks.json` contains `{ not json`
- **WHEN** the install runs
- **THEN** the install SHALL return an error that names `hooks.json`
- **AND** the file bytes SHALL be unchanged

#### Scenario: Malformed top-level hooks value is normalized

- **GIVEN** `hooks.json` is `{"hooks": []}`
- **WHEN** the install runs
- **THEN** the old replace-with-empty-object normalization is rejected: the install SHALL NOT panic, SHALL NOT replace the value, and SHALL return an error naming `hooks`
- **AND** the file bytes SHALL be unchanged

#### Scenario: Malformed Nergal event value fails the install

- **GIVEN** `hooks.json` is `{"hooks": {"Stop": {}}}`
- **WHEN** the install runs
- **THEN** the install SHALL return an error naming `Stop`
- **AND** the file bytes SHALL be unchanged

#### Scenario: Unrelated malformed event does not block the install

- **GIVEN** `hooks.json` is `{"hooks": {"MyEvent": null}}`
- **WHEN** the install runs
- **THEN** it SHALL succeed, add the six Nergal events and keep `hooks.MyEvent` as `null`

### Requirement: Codex session shows a hook-trust notice

A Codex session view SHALL show a notice while the cached hook status is `needs_attention`, telling the user to approve and enable Nergal's hooks with `/hooks` in Codex, with a Rescan action that refreshes the status. The notice copy SHALL live in one constant in `src/lib/` that tests read. The notice SHALL also tell the user that Nergal's hooks do not run when the hooks feature is off, and that `hooks = true` under `[features]` in Codex's `config.toml` turns it on. That sentence can show only when the status read reports `needs_attention`. The notice SHALL NOT render for `ok` or `unknown`.

#### Scenario: Notice for hooks that need attention

- **WHEN** a Codex session view renders and the cached hook status is `needs_attention`
- **THEN** the notice SHALL render with a Rescan action
- **AND** the notice text SHALL contain `/hooks` and `[features]`, and SHALL NOT contain `relaunch Nergal`

#### Scenario: No notice otherwise

- **WHEN** the cached hook status is `ok` or `unknown`, or the session is not a Codex session
- **THEN** the notice SHALL NOT render

## ADDED Requirements

### Requirement: Codex hooks status probe

The system SHALL expose a read-only command that reports the Codex hooks install state. The response SHALL contain `registered` (true when the install would change nothing), `hooks_path`, `binary_on_path`, `codex_installed` and `error` (message or null). A malformed file SHALL yield `registered: false` and a non-null `error`. The probe SHALL NOT create, modify or delete any file or directory.

#### Scenario: File absent

- **GIVEN** neither `~/.codex/` nor `hooks.json` exists
- **WHEN** the probe runs
- **THEN** `registered` SHALL be `false`
- **AND** neither the directory nor the file SHALL exist afterward

#### Scenario: Completed install

- **GIVEN** `hooks.json` is the output of a completed install
- **WHEN** the probe runs
- **THEN** `registered` SHALL be `true`

#### Scenario: One event missing

- **GIVEN** `hooks.json` is the output of a completed install without the `Stop` entry
- **WHEN** the probe runs
- **THEN** `registered` SHALL be `false`

#### Scenario: Unreadable file

- **GIVEN** `hooks.json` contains invalid JSON
- **WHEN** the probe runs
- **THEN** the response SHALL have `registered: false` and an `error` that names `hooks.json`
- **AND** the file bytes SHALL be unchanged

### Requirement: A successful Codex install refreshes the hook-trust status

After a Codex install writes or confirms the file, the system SHALL request one hook-trust refresh through the existing background read. The install SHALL be one function `install_then(path, on_success)` so tests can count `on_success` calls without a Tauri handle. The system SHALL NOT grant trust itself. The user SHALL approve the new hooks with `/hooks` in Codex.

#### Scenario: Install triggers a refresh

- **WHEN** the Codex install command returns success
- **THEN** exactly one hook-trust refresh SHALL be requested

#### Scenario: Failed install requests no refresh

- **WHEN** the Codex install command returns an error
- **THEN** no hook-trust refresh SHALL be requested

### Requirement: nergal hook send is quiet outside a Nergal session

`nergal hook send` SHALL exit with code 0 and print nothing when the hook socket does not exist, refuses the connection, or no session id is found. Invalid stdin JSON SHALL still exit non-zero. The logic SHALL live in `send_hook_event_with(socket_path, input, env_sid, ancestor_lookup) -> Result<Outcome>`; `main` SHALL only map the outcome to an exit code.

#### Scenario: No socket

- **GIVEN** `socket_path` points to a temporary path that does not exist
- **WHEN** `send_hook_event_with` receives valid JSON
- **THEN** it SHALL return the `Quiet` outcome, which `main` maps to exit code 0, and the ancestor lookup SHALL NOT be called

#### Scenario: No session id anywhere

- **GIVEN** the socket exists, `env_sid` is `None` and the ancestor lookup returns `None`
- **WHEN** `send_hook_event_with` runs
- **THEN** it SHALL return the `Quiet` outcome and send nothing

### Requirement: nergal hook send resolves the session id and the agent tag

When `NERGAL_SESSION_ID` is missing, the socket exists and the call carries an `--agent` tag (Codex), `send` SHALL read `NERGAL_SESSION_ID` (only that key) from an ancestor process. `send` SHALL copy a trailing `--agent <id>` argument into the payload as `nergal_agent`.

#### Scenario: Session id recovered from an ancestor

- **GIVEN** the socket exists, the agent tag is `codex`, `env_sid` is `None` and `ancestor_lookup("NERGAL_SESSION_ID")` returns `s1`
- **WHEN** the payload is built
- **THEN** it SHALL contain `nergal_session_id` equal to `s1`

#### Scenario: Untagged calls never walk the ancestors

- **GIVEN** the socket exists, the agent tag is `None` and `env_sid` is `None`
- **WHEN** `send_hook_event_with` runs
- **THEN** it SHALL return the `Quiet` outcome without calling the ancestor lookup

#### Scenario: Session id from the environment wins

- **GIVEN** `env_sid` is `s2`
- **WHEN** the payload is built
- **THEN** `nergal_session_id` SHALL be `s2` and the ancestor lookup SHALL NOT be called

#### Scenario: Agent tag

- **WHEN** `nergal hook send stop --agent codex` receives valid JSON
- **THEN** the payload SHALL contain `nergal_agent` equal to `codex`

### Requirement: Events of another agent are dropped before processing

In `handle_hook_line`, before `process_event`, the server SHALL drop an event whose `nergal_agent` tag differs from the `agent_id` of the session row. The pure helper `is_foreign_agent_event(tag: Option<&str>, session_agent: Option<&str>) -> bool` SHALL return `true` only when both values exist and differ. A dropped event SHALL NOT emit `hook:event`, write the session log, record a conversation id, update turn state, finalize or disarm the session, or trigger a cross-session drain. A Codex run nested inside a Codex session cannot be told apart and is an accepted limit.

#### Scenario: Helper truth table

- **WHEN** `is_foreign_agent_event` runs with `(Some("codex"), Some("claude-code"))`, `(Some("codex"), Some("codex"))`, `(None, Some("claude-code"))` and `(Some("codex"), None)`
- **THEN** it SHALL return `true`, `false`, `false` and `false`

#### Scenario: A foreign-agent event emits no hook:event

- **GIVEN** a session row with `agent_id` `claude-code` and a `stop` event tagged `nergal_agent: codex`
- **WHEN** the server handles the line
- **THEN** no `hook:event` SHALL be emitted and the session's idle state SHALL be unchanged

#### Scenario: A nested SessionEnd does not finalize or disarm the session

- **GIVEN** a session row with `agent_id` `claude-code` and a `session_end` event tagged `nergal_agent: codex`
- **WHEN** the server handles the line
- **THEN** the session SHALL NOT be finalized and its turn-end owner SHALL NOT be disarmed

#### Scenario: A nested SessionStart opens no log entry

- **GIVEN** a session row with `agent_id` `claude-code` and a `session_start` event tagged `nergal_agent: codex`
- **WHEN** the server handles the line
- **THEN** no session log entry SHALL be opened and no conversation id SHALL be recorded

### Requirement: The Stop notification names the agent

The frontend SHALL title the stop notification from the session's agent through a pure helper `stopNotificationTitle(agentId)`.

#### Scenario: Title per agent

- **WHEN** `stopNotificationTitle` runs with `codex`, `claude-code` and `undefined`
- **THEN** it SHALL return `Codex stopped`, `Claude stopped` and `Claude stopped`

## REMOVED Requirements

### Requirement: PermissionRequest mapped to ask:user backend event

**Reason**: Nothing installs a blocking `ask-user` hook for Codex, so the flow cannot run. The Codex hooks install registers only non-blocking `send` hooks, and the declared transport events no longer include `PermissionRequest`.
**Migration**: None. A future change can add a blocking Codex `ask-user` hook together with this requirement.
