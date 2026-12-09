# desktop-notification-policy Specification

## Purpose
TBD - created by archiving change desktop-notification-policy. Update Purpose after archive.

## Requirements

### Requirement: Notification kinds and level

Every desktop notification SHALL have a kind. `waiting` kinds: `input` (a question to the user), `attention` (a Claude Code `Notification` of type `permission_prompt` or `agent_needs_input`), `plan` (plan ready for review) and `idle` (the agent is idle for real). Every other `Notification` type, task completed, background agent finished, permission denied, Linear assignment and ClickUp assignment are `info`. Codex sessions install no `Notification` or permission hooks, so they only produce `idle` and `plan` notifications. The config field `notification_level` SHALL accept `all`, `waiting` and `none`, and SHALL default to `waiting`. With `all` every kind SHALL notify; with `waiting` only `waiting` kinds SHALL notify; with `none` nothing SHALL notify.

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

### Requirement: A turn end notifies only when the agent is idle for real

A `Stop` hook event SHALL send an `idle` notification only when no pending background agent remains: every entry of `background_tasks` is a background shell (an entry with a `command` field), or the list is empty or absent. A `Stop` with at least one non-shell entry (a background agent) SHALL send no notification. A long-running background shell (for example a dev server) SHALL NOT keep the session from notifying.

#### Scenario: Stop with background work stays silent

- **GIVEN** the window is unfocused
- **WHEN** a `Stop` arrives with `background_tasks: [{"id": "bg1"}]`
- **THEN** no desktop notification SHALL be sent

#### Scenario: Stop with only a background shell notifies

- **GIVEN** the window is unfocused and the session sent no `idle` notification in the last 5 minutes
- **WHEN** a `Stop` arrives with `background_tasks: [{"id": "b1", "command": "pnpm dev"}]`
- **THEN** one `idle` notification SHALL be sent

#### Scenario: Stop without background work notifies

- **GIVEN** the window is unfocused and the session sent no notification in the last 5 minutes
- **WHEN** a `Stop` arrives with `background_tasks: []`
- **THEN** one `idle` notification SHALL be sent

### Requirement: Per-session limit

A session SHALL send at most one `idle` notification and at most one `info` notification within 5 minutes; each kind has its own window, so an `info` never suppresses an `idle`. Later ones in a window SHALL be dropped, not delayed. `input`, `attention` and `plan` notifications SHALL always be sent and SHALL NOT reset a window. Linear and ClickUp assignments SHALL each have their own window. The decision and the window update SHALL happen together, so two events at the same moment cannot both pass.

#### Scenario: Second idle within 5 minutes is dropped

- **GIVEN** session `A` sent an `idle` notification at 10:00:00
- **WHEN** session `A` reaches idle again at 10:03:00
- **THEN** no notification SHALL be sent
- **AND** an idle at 10:05:01 SHALL send one

#### Scenario: A question passes the limit

- **GIVEN** session `A` sent an `idle` notification at 10:00:00
- **WHEN** session `A` asks a question at 10:01:00
- **THEN** one notification SHALL be sent

#### Scenario: An info notification does not block the idle one

- **GIVEN** `notification_level` is `all` and session `A` sent an `info` notification at 10:00:00
- **WHEN** session `A` reaches idle at 10:02:00
- **THEN** one `idle` notification SHALL be sent

#### Scenario: Sessions do not share the window

- **GIVEN** session `A` sent an `idle` notification at 10:00:00
- **WHEN** session `B` reaches idle at 10:01:00
- **THEN** one notification SHALL be sent

### Requirement: No notification while Nergal has the focus

No desktop notification SHALL be sent while the main Nergal window has the focus, from the frontend or from the backend. When the focus state cannot be read, the window SHALL count as unfocused. Every notification that is sent SHALL be logged by the backend with its title and the backend's own focus reading, so a notification sent while focused can be traced.

#### Scenario: Linear assignment while focused

- **GIVEN** `notification_level` is `all` and the Nergal window has the focus
- **WHEN** the Linear poller detects a new assignment
- **THEN** no desktop notification SHALL be sent
- **AND** the in-app `linear:assigned` event SHALL still be emitted

### Requirement: Notification level setting

Settings SHALL offer a "Notifications" control, in its own "Notifications" section of the Settings navigation (not inside another section), with three options: "All", "Only when an agent waits for you" and "None". Changing it SHALL save `notification_level` to disk at once, without the Settings Save button, and SHALL apply to the next notification, from the frontend and the backend, without a restart. An unknown stored value SHALL read as `waiting`.

#### Scenario: Change the level

- **GIVEN** the Settings navigation lists a "Notifications" section
- **WHEN** the user opens it and picks "None"
- **THEN** the config SHALL hold `notification_level: "none"`
- **AND** the next plan-ready event SHALL send no desktop notification
