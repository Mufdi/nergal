# quake-terminal Specification

## Purpose
TBD - created by archiving change quake-terminal. Update Purpose after archive.

## Requirements

### Requirement: Quake terminal overlay

The system SHALL provide a full-width Quake terminal overlay that drops below the TopBar over the content area (above the StatusBar), holding N shell tabs for the active session, resizable in height. It SHALL be toggled and focused with `Ctrl+}` (bound respecting `event.code` per the WebKitGTK convention). The overlay SHALL stay mounted while closed: a closed overlay is translated above the content area and hidden, and its shell terminals keep their rendered grid. The open and close slide SHALL animate only `transform`, on a compositing layer that persists across toggles.

#### Scenario: Toggle and focus cycle

- **WHEN** the overlay is hidden and the user presses `Ctrl+}`
- **THEN** it SHALL open and receive focus (accent border on the quake zone)
- **WHEN** it is visible but unfocused and the user presses `Ctrl+}`
- **THEN** focus SHALL move to it without hiding it
- **WHEN** it is visible and focused and the user presses `Ctrl+}`
- **THEN** it SHALL hide

#### Scenario: Stays visible when focus leaves

- **WHEN** the overlay is open and the user focuses another zone (e.g. `Ctrl+ñ` to the agent terminal)
- **THEN** the overlay SHALL remain visible (logs readable) and the accent border SHALL follow the focused zone

#### Scenario: Visibility is per-session

- **WHEN** the quake is open in session A and the user switches to session B where it was closed
- **THEN** the overlay SHALL be hidden, and SHALL reappear when switching back to A (mirrors the right panel's per-session collapsed state)

#### Scenario: Tab shortcuts while the quake holds focus

- **WHEN** focus is in the quake zone
- **THEN** `Ctrl+W` SHALL close the active shell tab (instead of soft-closing the session), `Ctrl+Shift+T` SHALL open a new shell tab, and `Ctrl+Tab` / `Ctrl+Shift+Tab` SHALL cycle between shell tabs

#### Scenario: Slide phases on open and close

- **GIVEN** the overlay is in phase `hidden`
- **WHEN** it opens
- **THEN** it SHALL enter phase `entering`, and SHALL reach phase `shown` when the slide-down animation ends
- **WHEN** it closes from phase `shown`
- **THEN** it SHALL enter phase `exiting`, and SHALL reach phase `hidden` only when the slide-up animation ends (or a fallback timer of twice the slide duration fires)

#### Scenario: Session switch closes with the exit slide

- **GIVEN** the overlay is open in session A and closed in session B
- **WHEN** the user switches from A to B
- **THEN** the overlay SHALL enter phase `exiting` and play the same exit slide as a close in one session, reaching `hidden` when the slide-up animation ends
- **AND** if the quake held focus, the focus zone SHALL reset to `terminal`, so typing goes to B's agent terminal
- **WHEN** the user switches back from B to A
- **THEN** the overlay SHALL play the enter slide

#### Scenario: Focus glow does not animate during a slide

- **GIVEN** the panel glow is on
- **WHEN** the overlay is in phase `entering` or `exiting`
- **THEN** the `border-color` and `box-shadow` transitions of the overlay and of the panels below it SHALL be off, so the focus accent changes in a single frame

#### Scenario: Scrollback survives close and reopen

- **GIVEN** a quake shell has printed 200 lines and the user scrolled up 50 lines
- **WHEN** the user closes the overlay and reopens it in the same session
- **THEN** the shell SHALL show the same rows and scroll position, with no re-fit and no full repaint on reopen

#### Scenario: Hidden overlay never holds focus

- **GIVEN** focus is inside the quake overlay
- **WHEN** the overlay leaves phase `shown` for any reason (toggle or session switch)
- **THEN** the focused element inside the overlay SHALL be blurred, and a hidden overlay SHALL not be focusable or clickable

### Requirement: Quake is a distinct focus zone

The system SHALL add a `quake` focus zone with a `data-focus-zone='quake'` container and the accent border driven by the existing focus system. It SHALL NOT participate in the `alt+left/right` zone cycle; it is reachable only via `Ctrl+}`.

#### Scenario: Accent border reflects focus

- **WHEN** the quake zone holds focus
- **THEN** its border SHALL render in the focus accent color, consistent with the other zones

### Requirement: Per-session auxiliary shells

Auxiliary shells SHALL be shell PTYs owned by a session (keyed under its id), spawned without writing any agent launch command. They SHALL use the session's cwd (worktree). Switching the active session SHALL swap the quake's shells; closing a session SHALL terminate its shells.

#### Scenario: Shells follow the active session

- **WHEN** the user switches from session A to session B
- **THEN** the quake SHALL show B's shells, not A's

#### Scenario: Shells die with the session

- **WHEN** a session is closed
- **THEN** its auxiliary shell PTYs SHALL be terminated

#### Scenario: Shell exit retires its tab

- **WHEN** the shell process ends on its own (the user types `exit`, or it crashes)
- **THEN** its tab SHALL be removed from the quake; teardown-driven kills SHALL NOT be confused with self-exits

### Requirement: Per-region terminal rendering

The canvas renderer SHALL support multiple regions (at least `center` for agent terminals and `quake` for shells), so agent terminals and a shell render simultaneously. The `quake` region SHALL have one host and one active terminal. The `center` region SHALL have one host per session pane, each showing at most one session terminal. Its active terminal SHALL be the terminal of the focused pane. The quake overlay SHALL follow the session of the focused pane.

#### Scenario: Agent and shell visible together

- **WHEN** the overlay is open with a running shell while an agent session is active
- **THEN** both the agent terminal (center) and the shell (quake) SHALL render at the same time without the single-host conflict

#### Scenario: Two panes and a shell visible together

- **GIVEN** two panes hold sessions `s1` and `s2`, and pane 2 is focused
- **WHEN** the user opens the quake overlay
- **THEN** the terminals of `s1` and `s2` and the quake shell of `s2` SHALL render at the same time
- **AND** the quake overlay SHALL show the shells of `s2`

### Requirement: Environment shells

A session SHALL support a list of environment shells defined as `(label, command, cwd?)`. Each entry spawns a quake shell, in `cwd` when set (`~` expands; relative paths resolve against the workspace root — worktrees live inside the repo, so session-cwd-relative would point somewhere the user doesn't mean; a missing directory falls back to the session cwd). The command SHALL auto-run when the session is first created, and SHALL be pre-filled (typed, not executed) when the session is re-opened after an app restart. The persisted set SHALL be the session's **live tab set**: definitions seed from the new-session modal, ad-hoc tabs join it, closed tabs leave it, and a command submitted in any quake shell updates that tab's remembered command — along with the shell's working directory at submit time, when it differs from the session cwd.

#### Scenario: Auto-run on creation

- **WHEN** a session is created with an environment shell `(dev, "pnpm dev")`
- **THEN** a quake shell labeled `dev` SHALL spawn and run `pnpm dev`

#### Scenario: Pre-fill on re-open

- **WHEN** that session is re-opened after an app restart
- **THEN** the `dev` shell SHALL respawn with `pnpm dev` typed at the prompt, not executed, so a single Enter re-runs it

#### Scenario: Ad-hoc shells remember their last command

- **WHEN** the user opens an ad-hoc shell, runs `docker compose up`, closes Nergal, and re-opens the session
- **THEN** that tab SHALL come back with `docker compose up` pre-filled

#### Scenario: Shells remember their working directory

- **WHEN** the user `cd`s an ad-hoc shell to `../backend`, runs `pnpm start`, and re-opens the session after a restart
- **THEN** that tab SHALL respawn with `../backend` as its working directory and `pnpm start` pre-filled
- **AND** if the remembered directory no longer exists, the shell SHALL spawn in the session cwd instead

#### Scenario: Cwd in definitions and suggestions

- **WHEN** the user sets a cwd on an environment-shell row in the new-session modal or on a per-workspace suggestion
- **THEN** the spawned shell SHALL start in that directory, resolving `~` and relative paths against the workspace root
- **AND** the modal SHALL live-validate the directory and SHALL NOT create the session while a non-empty cwd doesn't resolve to a real directory
- **AND** quick-picking the suggestion SHALL carry its cwd into the session's definition

### Requirement: Prelude vs environment shells

The launch-options `startup_command` SHALL be a prelude that runs in the agent terminal before the agent (so the agent inherits its env) and is expected to exit. Long-running commands SHALL be expressed as environment shells, never as the prelude, so they do not block the agent launch.

#### Scenario: Long-running command does not block the agent

- **WHEN** the user wants `pnpm dev` at session start
- **THEN** it SHALL be configured as an environment shell (quake), and the agent SHALL launch normally regardless of `pnpm dev` not exiting

### Requirement: Per-workspace environment-shell suggestions

Settings SHALL provide a per-workspace library of suggested environment shells `(label, command)`, persisted per workspace. At session creation, the user SHALL be able to quick-pick from the active workspace's suggestions to populate the environment-shells list.

#### Scenario: Suggestions are scoped to the workspace

- **WHEN** the user opens the new-session modal in workspace A
- **THEN** only workspace A's suggested environment shells SHALL be offered for quick-pick

### Requirement: Quake shells reattach after a reload
The saved tab set of a session SHALL keep the shell id of each tab. A new interface load SHALL reuse the saved id, so each tab shows its own live shell. A tab saved without an id SHALL get `env-<position>`. Each interface load SHALL retire the ended shells of every session. A shell exit in a session whose tabs are not seeded SHALL kill that shell and SHALL NOT change the saved tab set: this is the exception to "Shell exit retires its tab", which applies to seeded tabs. Shape of a saved tab: `label` text, `command` text, `cwd` text or null, `shell_id` text, optional.

#### Scenario: A saved tab keeps its shell id
- **GIVEN** session `s1` has no quake tab
- **WHEN** the user adds a quake shell and its id is `shell-100-1`
- **THEN** the saved tab set is `[{label: "shell 1", command: "", cwd: null, shell_id: "shell-100-1"}]`

#### Scenario: A reload reuses the saved ids
- **GIVEN** the saved tabs `api` with id `env-1` and `shell 2` with id `shell-100-1`
- **WHEN** a new interface load seeds the quake tabs of the session
- **THEN** the tab ids are `env-1` and `shell-100-1`
- **AND** no shell is started by the seed

#### Scenario: The stored tab keeps the id
- **GIVEN** the tab JSON `{"label":"api","command":"pnpm dev","cwd":null,"shell_id":"env-1"}` and the same JSON without `shell_id`
- **WHEN** each one is stored and read back
- **THEN** the first keeps `shell_id` `env-1` and the second has no `shell_id` key

#### Scenario: A load retires ended quake shells
- **GIVEN** the workspaces hold sessions `s1` and `s2`
- **WHEN** the shells are reattached
- **THEN** the live shells of `s1` and of `s2` are listed once each

#### Scenario: An exit before the seed keeps the saved tabs
- **GIVEN** session `s2` has two saved tabs, `env-0` and `env-1`, and no tab is seeded yet
- **WHEN** the event `shell:exited` arrives with `s2::env-1`, and then the session is seeded
- **THEN** `kill_aux_shell` is called with `sessionId` `s2` and `shellId` `env-1`, and the tab set is not saved
- **AND** the seed creates the tabs `env-0` and `env-1`
