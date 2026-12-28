## ADDED Requirements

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
