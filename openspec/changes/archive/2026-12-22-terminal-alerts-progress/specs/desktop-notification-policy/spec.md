## MODIFIED Requirements

### Requirement: Notification kinds and level

Every desktop notification SHALL have a kind. `waiting` kinds: `input` (a question to the user), `attention` (a Claude Code `Notification` of type `permission_prompt` or `agent_needs_input`), `plan` (plan ready for review), `idle` (the agent is idle for real) and `program` (a terminal program asked for a notification through OSC 9, OSC 777;notify or OSC 99). Every other `Notification` type, task completed, background agent finished, permission denied, Linear assignment and ClickUp assignment are `info`. Codex sessions install no `Notification` or permission hooks, so they only produce `idle`, `plan` and `program` notifications; a Codex approval request reaches the user only as a `program` notification from its OSC 9. The config field `notification_level` SHALL accept `all`, `waiting` and `none`, and SHALL default to `waiting`. With `all` every kind SHALL notify; with `waiting` only `waiting` kinds SHALL notify; with `none` nothing SHALL notify.

#### Scenario: Default level drops informational notifications

- **GIVEN** `notification_level` is absent from the config
- **WHEN** a task completes while the window is unfocused
- **THEN** no desktop notification SHALL be sent

#### Scenario: Default level keeps a question

- **GIVEN** `notification_level` is `waiting` and the window is unfocused
- **WHEN** Claude asks the user a question
- **THEN** one desktop notification SHALL be sent

#### Scenario: Level none silences everything

- **GIVEN** `notification_level` is `none` and the window is unfocused
- **WHEN** a plan becomes ready
- **THEN** no desktop notification SHALL be sent

#### Scenario: Default level keeps a program notification

- **GIVEN** `notification_level` is `waiting` and the window is unfocused
- **WHEN** a terminal program sends `ESC ] 9 ; Build finished BEL`
- **THEN** one desktop notification SHALL be sent with body `Build finished`

#### Scenario: Level none silences a program notification

- **GIVEN** `notification_level` is `none` and the window is unfocused
- **WHEN** a terminal program sends `ESC ] 9 ; Build finished BEL`
- **THEN** no desktop notification SHALL be sent

#### Scenario: Focused window silences a program notification

- **GIVEN** `notification_level` is `all` and the Nergal window has the focus
- **WHEN** a terminal program sends `ESC ] 9 ; Build finished BEL`
- **THEN** no desktop notification SHALL be sent

### Requirement: Notification level setting

Settings SHALL offer a "Notifications" control, in its own "Notifications" section of the Settings navigation (not inside another section), with three options: "All", "Agent waits or a program notifies" and "None". The second option SHALL be described, in the control's help text, as also letting a program running in any shell notify, because `program` is a `waiting` kind. Changing it SHALL save `notification_level` to disk at once, without the Settings Save button, and SHALL apply to the next notification, from the frontend and the backend, without a restart. An unknown stored value SHALL read as `waiting`.

#### Scenario: Change the level

- **GIVEN** the Settings navigation lists a "Notifications" section
- **WHEN** the user opens it and picks "None"
- **THEN** the config SHALL hold `notification_level: "none"`
- **AND** the next plan-ready event SHALL send no desktop notification

#### Scenario: The waiting option names program notifications

- **WHEN** the user opens the "Notifications" control
- **THEN** the second option SHALL read "Agent waits or a program notifies"
- **AND** the help text SHALL say that a program running in any shell can also notify

## ADDED Requirements

### Requirement: Terminal program notifications are limited per terminal
Program notifications SHALL be limited at the source, per terminal, with the trailing-edge rule of the requirement "Alerts are limited with a trailing edge" in `terminal-wezterm`: one per 2 seconds, the newest one held until the window ends. Two terminals SHALL NOT share the window. A program notification SHALL NOT use the 5-minute `idle` and `info` windows and SHALL NOT reset them. The title SHALL always start with the name of the owning session (`Terminal` for a free shell), followed by ` · ` and the program title when the program gave one, so a program cannot pose as Nergal or an agent. The body SHALL be the program body, or the title text when the body is empty. A toast sent by the agent terminal of a Claude Code session SHALL NOT produce a program notification, because its hooks already notify for the same events; a toast from a Codex agent terminal SHALL. The body SHALL have `&`, `<` and `>` replaced by `&amp;`, `&lt;` and `&gt;` before it reaches `notify-send`, so a notification server that renders markup shows the text and no link or image. The desktop notification command SHALL pass the title and body to `notify-send` after a `--` argument, so text that starts with `-` cannot be read as an option.

#### Scenario: Burst of notifications
- **GIVEN** `notification_level` is `waiting` and the window is unfocused
- **WHEN** one shell terminal sends 20 OSC 9 notifications within 1 second
- **THEN** exactly two desktop notifications SHALL be sent: the first at once and the last when the window ends

#### Scenario: Window reopens after 2 seconds
- **WHEN** a shell terminal sends an OSC 9 notification at 10:00:00.0 and another at 10:00:02.1
- **THEN** two desktop notifications SHALL be sent

#### Scenario: Terminals do not share the window
- **WHEN** shell terminals of sessions `A` and `B` each send an OSC 9 notification at the same moment
- **THEN** two desktop notifications SHALL be sent

#### Scenario: Title defaults to the session name
- **GIVEN** session `S1` is named `api-refactor` and has an auxiliary shell `S1::x1`
- **WHEN** the shell sends `ESC ] 9 ; Tests passed BEL`
- **THEN** the desktop notification SHALL have title `api-refactor` and body `Tests passed`

#### Scenario: Free shell title
- **WHEN** a free shell pane sends `ESC ] 9 ; Tests passed BEL`
- **THEN** the desktop notification SHALL have title `Terminal` and body `Tests passed`

#### Scenario: Program title is prefixed with the session name
- **GIVEN** session `S1` is named `api-refactor`
- **WHEN** its shell terminal sends `ESC ] 777 ; notify ; Claude Code ; Done BEL`
- **THEN** the desktop notification SHALL have title `api-refactor · Claude Code` and body `Done`

#### Scenario: Claude Code terminal toast does not duplicate a hook notification
- **GIVEN** a Claude Code session with `notification_level` `all`
- **WHEN** its agent terminal sends `ESC ] 9 ; Needs input BEL`
- **THEN** no program notification SHALL be sent

#### Scenario: Codex approval request notifies
- **GIVEN** a Codex session, `notification_level` `waiting`, the window unfocused
- **WHEN** its agent terminal sends `ESC ] 9 ; approval-requested BEL`
- **THEN** one desktop notification SHALL be sent with title the session name

#### Scenario: Markup in the body is escaped
- **WHEN** a shell terminal sends `ESC ] 9 ; a & <b>x</b> BEL`
- **THEN** the body argument passed to `notify-send` SHALL be `a &amp; &lt;b&gt;x&lt;/b&gt;`

#### Scenario: Program notification does not block an idle notification
- **GIVEN** `notification_level` is `waiting`, the window is unfocused and a shell of session `A` sent a program notification at 10:00:00
- **WHEN** session `A` reaches idle at 10:00:05
- **THEN** one `idle` notification SHALL be sent

#### Scenario: Text cannot inject notify-send options
- **WHEN** a shell terminal sends `ESC ] 777 ; notify ; --urgency=critical ; x BEL`
- **THEN** the arguments passed to `notify-send` SHALL contain `--` before the title `--urgency=critical`
- **AND** the same SHALL hold for every other desktop notification
