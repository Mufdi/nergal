## ADDED Requirements

### Requirement: Settings groups the agent and model options

Settings SHALL have the main menu "AI" with the sections "Agents", "AI model", "Agent control" and "MCP". "AI model" SHALL hold the AI summaries model and the translation language. A notice that offers the settings of the model SHALL open "AI model".

#### Scenario: The AI menu holds the agent and model sections

- **GIVEN** Settings is open
- **WHEN** the user reads its main menus
- **THEN** they are "Environment", "Interface", "AI", "Integrations" and "About"
- **AND** "AI" lists "Agents", "AI model", "Agent control" and "MCP"

#### Scenario: A translation notice opens the model section

- **GIVEN** AI summaries are off and a translation failed for that reason
- **WHEN** the user presses "Open Settings" in the notice
- **THEN** Settings opens on "AI model"

## MODIFIED Requirements

### Requirement: Agent control settings section

Settings → Agent control SHALL show two switches: "Agent control" and "Free mode". "Free mode" SHALL be disabled while "Agent control" is off. Each switch SHALL save at once through `agent_control_set`, without the Settings Save button. Turning "Free mode" on from the UI SHALL first ask the user to confirm. The section SHALL show an "Open agent activity" button. The switches SHALL follow `config:changed`, so a change made through `ctl` shows without reopening Settings.

#### Scenario: Free mode is locked while agent control is off

- **GIVEN** agent control is off
- **WHEN** the user opens Settings → Agent control
- **THEN** the "Free mode" switch SHALL be disabled

#### Scenario: Switch follows a ctl change

- **GIVEN** Settings → Agent control is open with "Agent control" off
- **WHEN** an agent turns agent control on through `ctl` and the user allows it
- **THEN** the "Agent control" switch SHALL show on without reopening Settings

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
- `settings.open` SHALL take `{"section"?: "paths"|"agents"|"editor"|"appearance"|"notifications"|"keymap"|"ai-model"|"agent-control"|"mcp"|"scratchpad"|"obsidian"|"linear"|"about"|"getting-started"}` and open Settings on that section (default: the section last shown). `settings.close` SHALL close Settings. Another section SHALL return `invalid_args`.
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
