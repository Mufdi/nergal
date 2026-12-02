## ADDED Requirements

### Requirement: The modifier picks the placement
Opening a session SHALL use the `focused` placement on a plain click or `Enter`, and the `beside` placement on `Ctrl+click` or `Ctrl+Enter`. A click SHALL use `beside` only when `Ctrl` is the only modifier held. This SHALL apply to a sidebar session row, a collapsed-sidebar session icon and a TopBar session tab.

#### Scenario: A plain click opens in the focused pane
- **GIVEN** the layout holds `[s1, s2]`, `focusedIndex` is 0, and `s3` is in no pane
- **WHEN** the user clicks the sidebar row of `s3`
- **THEN** the layout holds `[s3, s2]` and `focusedIndex` is 0

#### Scenario: Ctrl+click opens beside
- **GIVEN** the layout holds `[s1]`, the row has room for 2 panes, and `s2` is in no pane
- **WHEN** the user presses `Ctrl` and clicks the sidebar row of `s2`
- **THEN** the layout holds `[s1, s2]` and `focusedIndex` is 1
- **AND** `focusZoneAtom` is `"terminal"`

#### Scenario: Ctrl+click on a TopBar tab opens beside
- **GIVEN** the TopBar tabs are `[s1, s2]`, the layout holds `[s1]`, and the row has room for 2 panes
- **WHEN** the user presses `Ctrl` and clicks the TopBar tab of `s2`
- **THEN** the layout holds `[s1, s2]` and `focusedIndex` is 1

#### Scenario: Ctrl+Shift+click keeps the focused placement
- **GIVEN** the layout holds `[s1]` and `s2` is in no pane
- **WHEN** the user presses `Ctrl+Shift` and clicks the sidebar row of `s2`
- **THEN** the layout holds `[s2]`

#### Scenario: Ctrl+click on a collapsed-sidebar icon moves the keyboard to the terminal
- **GIVEN** the sidebar is collapsed, the layout holds `[s1]` with room for 2 panes, and `s2` is in no pane
- **WHEN** the user presses `Ctrl` and clicks the collapsed-sidebar icon of `s2`
- **THEN** the layout holds `[s1, s2]` and `focusedIndex` is 1
- **AND** `focusZoneAtom` is `"terminal"` and the new pane's terminal holds the keyboard, as after a `Ctrl+click` on an expanded row

### Requirement: An open beside follows the pane open rules
The `beside` placement SHALL use the open rules of `session-panes`. A session already in a pane SHALL get its pane focused. With no room, no pane SHALL be added and the toast `No room for another pane` SHALL show. A `completed` session SHALL open its transcript tab, as a plain click does. An idle session with no terminal SHALL resume its own conversation.

#### Scenario: Ctrl+click on a pane session focuses its pane
- **GIVEN** the layout holds `[s1, s2]` and `focusedIndex` is 0
- **WHEN** the user presses `Ctrl` and clicks the sidebar row of `s2`
- **THEN** the layout holds `[s1, s2]` and `focusedIndex` is 1

#### Scenario: Ctrl+click on an idle session resumes it
- **GIVEN** session `s5` is idle, has no terminal, is not in the fresh set, and the layout holds `[s1]` with room for 2 panes
- **WHEN** the user presses `Ctrl` and clicks the sidebar row of `s5`
- **THEN** `start_claude_session` is called for `s5` with `resume` `"continue"`

#### Scenario: Ctrl+click with no room
- **GIVEN** the layout holds `[s1, s2]`, the row has room for 2 panes only, and the terminal zone has focus
- **WHEN** the user presses `Ctrl` and clicks the sidebar row of `s3`
- **THEN** the layout holds `[s1, s2]`
- **AND** an info toast reads `No room for another pane`
- **AND** `focusZoneAtom` is `"sidebar"` and the row of `s3` holds DOM focus, as after any mouse down in the sidebar

### Requirement: Ctrl+Enter opens the selected sidebar session beside
When the event target is inside the sidebar zone and the selected sidebar row is a session row, `Ctrl+Enter` SHALL open that session beside and SHALL NOT toggle the fullscreen terminal. The selected row SHALL be the row that shows the selection highlight, for the fullscreen check, for `Ctrl+Enter` and for `Enter`. In every other case `Ctrl+Enter` SHALL keep its current behavior. One `Ctrl+Enter` SHALL open at most one session.

#### Scenario: Ctrl+Enter on a selected session row
- **GIVEN** the sidebar zone has focus, the selected row is session `s2`, the layout holds `[s1]` with room for 2 panes, and `terminalFullscreenAtom` is false
- **WHEN** the user presses `Ctrl+Enter`
- **THEN** the layout holds `[s1, s2]` and `focusedIndex` is 1
- **AND** `terminalFullscreenAtom` is false

#### Scenario: Ctrl+Enter on a workspace row keeps fullscreen
- **GIVEN** the sidebar zone has focus, the selected row is a workspace row, and `terminalFullscreenAtom` is false
- **WHEN** the user presses `Ctrl+Enter`
- **THEN** `terminalFullscreenAtom` is true

#### Scenario: Ctrl+Enter in the terminal keeps fullscreen
- **GIVEN** the terminal zone has focus and `terminalFullscreenAtom` is false
- **WHEN** the user presses `Ctrl+Enter`
- **THEN** `terminalFullscreenAtom` is true and the layout is unchanged

#### Scenario: A rebound fullscreen key still toggles fullscreen in the sidebar
- **GIVEN** the `fullscreen-terminal` entry is rebound to a key other than `Ctrl+Enter`, the sidebar zone has focus, the selected row is session `s2`, and `terminalFullscreenAtom` is false
- **WHEN** the user presses the rebound key
- **THEN** `terminalFullscreenAtom` is true and the layout is unchanged

#### Scenario: The highlighted row opens, not a stale index
- **GIVEN** the user moved into the sidebar zone with `Alt+←`, so the first row is highlighted, and that row is session `s4`
- **WHEN** the user presses `Ctrl+Enter`
- **THEN** `s4` opens beside and no other session opens

#### Scenario: Enter opens the highlighted row
- **GIVEN** the user moved into the sidebar zone with `Alt+←`, so the first row is highlighted, that row is session `s4`, and the layout holds `[s1]`
- **WHEN** the user presses `Enter`
- **THEN** the layout holds `[s4]`

#### Scenario: A row with DOM focus does not open a second session
- **GIVEN** the sidebar row of `s3` holds DOM focus after a right-click, and the highlighted row is `s2`
- **WHEN** the user presses `Ctrl+Enter`
- **THEN** exactly one new pane opens, and it shows `s2`

### Requirement: The new-session modal offers both placements
The new-session modal SHALL create the session in the focused pane on `Enter`, a double click on an agent card, or a digit key. It SHALL create the session beside on `Ctrl+Enter` from any row, input, chip or button of the modal; `Ctrl+Enter` SHALL never add or remove an environment shell. The key hints SHALL list `Enter` · `create` and `Ctrl+Enter` · `create beside`. A new session SHALL start fresh in both placements.

#### Scenario: Enter creates in the focused pane
- **GIVEN** the layout holds `[s1, s2]` with `focusedIndex` 0
- **WHEN** the user creates session `s9` with `Enter` in the modal
- **THEN** the layout holds `[s9, s2]` and `focusedIndex` is 0
- **AND** `start_claude_session` is called for `s9` with `resume` `null`

#### Scenario: Ctrl+Enter creates beside
- **GIVEN** the layout holds `[s1]` and the row has room for 2 panes
- **WHEN** the user creates session `s9` with `Ctrl+Enter` in the modal
- **THEN** the layout holds `[s1, s9]` and `focusedIndex` is 1
- **AND** `s9` is in the fresh set until its terminal starts

#### Scenario: Ctrl+Enter from the startup-command input
- **GIVEN** the modal is open, the startup-command input holds focus, and the layout holds `[s1]` with room for 2 panes
- **WHEN** the user presses `Ctrl+Enter`
- **THEN** the new session opens beside `s1`

#### Scenario: Ctrl+Enter on the remove-shell button keeps the shell
- **GIVEN** the modal lists 2 environment shells, the remove button of shell 1 holds focus, and the layout holds `[s1]` with room for 2 panes
- **WHEN** the user presses `Ctrl+Enter`
- **THEN** the new session opens beside `s1` with 2 environment shells

### Requirement: A new session created beside without room stays visible
When a `beside` creation finds no room for another pane, the new session SHALL open in the focused pane. An info toast SHALL read `No room for another pane` with the description `Opened in the focused pane. Each pane needs at least 60 columns.`

#### Scenario: Ctrl+Enter creation without room
- **GIVEN** the layout holds `[s1, s2]`, `focusedIndex` is 1, and the row has room for 2 panes only
- **WHEN** the user creates session `s9` with `Ctrl+Enter` in the modal
- **THEN** the layout holds `[s1, s9]` and `focusedIndex` is 1
- **AND** exactly one toast shows, with the description `Opened in the focused pane. Each pane needs at least 60 columns.`

### Requirement: Session menu triggers
A session menu SHALL open on a right-click of a sidebar session row and on a right-click of a TopBar session tab. The sidebar row SHALL also show a hover button with the `aria-label` and tooltip `Session actions` that opens the same menu. A click on that button SHALL NOT open the session. The button SHALL stay visible while its menu is open, and the menu SHALL stay next to it.

#### Scenario: The hover button opens only the menu
- **GIVEN** the layout holds `[s1]` and the user hovers the sidebar row of `s3`
- **WHEN** the user clicks `Session actions` on that row
- **THEN** the session menu of `s3` is open and the layout holds `[s1]`

#### Scenario: The hover button stays while its menu is open
- **GIVEN** the user opened the menu of `s3` with `Session actions`
- **WHEN** the pointer moves from the row onto the menu
- **THEN** the `Session actions` button is still displayed and the menu keeps its position

### Requirement: Session menu items
The menu SHALL list these items in this order and SHALL leave out an item whose condition is false:

| Item | Condition | Action |
|---|---|---|
| `Open beside` | in no pane, not `completed` | open beside |
| `Move to tab` | in a pane of 2 or more | close its pane |
| `Rename` | sidebar | today's rename |
| `Delete` | sidebar, deletable today | today's delete flow |
| `Close tab` | TopBar | soft close, as `Ctrl+W` |

#### Scenario: Menu of a session in no pane
- **GIVEN** the layout holds `[s1, s2]`, `s3` is in no pane, and `s3` can be deleted
- **WHEN** the user right-clicks the sidebar row of `s3`
- **THEN** the menu lists `Open beside`, `Rename` and `Delete`, in that order

#### Scenario: Menu of a session in one of two panes
- **GIVEN** the layout holds `[s1, s2]`
- **WHEN** the user right-clicks the TopBar tab of `s2`
- **THEN** the menu lists `Move to tab` and `Close tab`, in that order

#### Scenario: Menu of the only pane session
- **GIVEN** the layout holds `[s1]` and `s1` is the last repo-root session of its workspace
- **WHEN** the user right-clicks the sidebar row of `s1`
- **THEN** the menu lists `Rename` only

### Requirement: Keys inside the menu stay in the menu
A click or key inside the open menu SHALL act only on the menu. It SHALL NOT also open the row's session or activate the selected sidebar row, for a menu opened by right-click or by `Session actions`. The sidebar letters `d` and `r` SHALL NOT start a delete or a rename.

#### Scenario: Enter on a menu item runs only that item
- **GIVEN** the sidebar zone has focus, the selected row is `s2`, the layout holds `[s1]` with room for 2 panes, and the menu of `s3` is open
- **WHEN** the user moves to `Open beside` and presses `Enter`
- **THEN** the layout holds `[s1, s3]`
- **AND** `s2` is in no pane

#### Scenario: Move to tab from the hover menu stays moved
- **GIVEN** the layout holds `[s1, s2]` and the user opened the menu of `s2` with `Session actions`
- **WHEN** the user clicks `Move to tab`
- **THEN** the layout holds `[s1]` and `s2` is in no pane

#### Scenario: Global shortcuts ignore keys while a menu is open
- **GIVEN** a session menu is open on any surface and `terminalFullscreenAtom` is false
- **WHEN** the user presses `Ctrl+Enter`, an `Alt+←` or `Alt+→` pane walk, or a leader chord
- **THEN** the global dispatcher runs no entry, and `terminalFullscreenAtom` is false

#### Scenario: A right-click inside the hover menu does not open the row's context menu
- **GIVEN** the menu of the sidebar row `s3` is open from `Session actions`
- **WHEN** the user right-clicks an item of that menu
- **THEN** no second menu opens, and the open menu stays the only one

#### Scenario: Enter on the focused hover button does not open the highlighted row
- **GIVEN** the `Session actions` button of row `s3` holds DOM focus, and the highlighted row is `s2`
- **WHEN** the user presses `Enter`
- **THEN** the menu of `s3` opens and `s2` is in no new pane

### Requirement: Focus after the sidebar menu closes
When the menu closes, focus SHALL move to the session's row in zone `sidebar` first, never to the hover button, and the item's action SHALL run after that. The menu SHALL NOT move focus after the action. `Open beside` with room SHALL move focus to the new pane's terminal. `Rename` SHALL move it to the rename input, and `Delete` to the confirm dialog. Every other close SHALL leave it on the row.

#### Scenario: Arrows work after Move to tab from the sidebar
- **GIVEN** the layout holds `[s1, s2]` and the user opened the sidebar menu of `s2`
- **WHEN** the user picks `Move to tab` and presses `ArrowDown`
- **THEN** the row of `s2` held DOM focus after the close, `focusZoneAtom` is `"sidebar"`, and the sidebar highlight moves down one row

#### Scenario: A canceled delete returns to the row
- **GIVEN** the user opened the sidebar menu of `s3` and picked `Delete`
- **WHEN** the user cancels the confirm dialog
- **THEN** the row of `s3` holds DOM focus and `focusZoneAtom` is `"sidebar"`

#### Scenario: The highlight follows the row after the menu closes
- **GIVEN** the highlighted row is `s2` and the user opened the menu of row `s3`
- **WHEN** the menu closes by a dismiss, a `Move to tab` or a canceled `Delete`
- **THEN** the row of `s3` holds DOM focus and shows the selection highlight, and `s2` does not
- **AND** `Enter` then acts on `s3`

#### Scenario: Escape on the hover menu with the pointer away
- **GIVEN** the user opened the menu of `s3` with `Session actions` and moved the pointer outside the row
- **WHEN** the user presses `Escape`
- **THEN** the row of `s3` holds DOM focus and `focusZoneAtom` is `"sidebar"`

#### Scenario: Rename from the context menu keeps the input
- **GIVEN** the user right-clicked the sidebar row of `s3`
- **WHEN** the user picks `Rename`, types `api`, and presses `Enter`
- **THEN** `rename_session` is called for `s3` with the name `api`

#### Scenario: Rename from the hover menu keeps the input
- **GIVEN** the user opened the menu of `s3` with `Session actions`
- **WHEN** the user picks `Rename`, types `api`, and presses `Enter`
- **THEN** `rename_session` is called for `s3` with the name `api`

### Requirement: Focus after the TopBar menu closes
The TopBar menu SHALL run its item's action after it has closed. On any close, picked item or not, the focus zone SHALL be `terminal` and the focused pane's terminal SHALL hold keyboard focus.

#### Scenario: Escape on the TopBar menu returns to the terminal
- **GIVEN** the terminal zone had focus and the user opened the TopBar menu of `s2`
- **WHEN** the user presses `Escape`
- **THEN** the menu closes, `focusZoneAtom` is `"terminal"`, and the focused pane's terminal holds keyboard focus

#### Scenario: Typing works after Close tab from the TopBar
- **GIVEN** the TopBar tabs are `[s1, s2]`, the layout holds `[s1]`, and the user opened the TopBar menu of `s2`
- **WHEN** the user picks `Close tab` and types `ls`
- **THEN** `terminal_input` receives `l` and `s` for `s1`

### Requirement: Move a session from a pane to a tab
`Move to tab` SHALL close the pane that shows the session, by the close rules of `session-panes`. The session SHALL stay an open TopBar tab, and its PTY and terminal SHALL stay alive with their scrollback. Showing the session in a pane again SHALL reuse the same terminal.

#### Scenario: Move to tab keeps the session
- **GIVEN** the TopBar tabs are `[s1, s2]`, the layout holds `[s1, s2]`, and `focusedIndex` is 1
- **WHEN** the user picks `Move to tab` in the menu of `s2`
- **THEN** the layout holds `[s1]` and `focusedIndex` is 0
- **AND** the TopBar tabs are still `[s1, s2]`
- **AND** no `kill_session_pty` call is made for `s2`

#### Scenario: A moved session comes back without a restart
- **GIVEN** `s2` moved from a pane to a tab and its terminal shows 300 lines of scrollback
- **WHEN** the user picks `Open beside` in the menu of `s2`
- **THEN** `s2` shows in a new pane with the same 300 lines of scrollback
- **AND** no `start_claude_session` call spawns a new PTY for `s2`, and `terminal_attach` is not called again for `s2`

#### Scenario: Move to tab on a session in no pane does nothing
- **GIVEN** the layout holds `[s1, s2]` and `s3` is in no pane
- **WHEN** the move-to-tab action runs for `s3`
- **THEN** the layout holds `[s1, s2]`

### Requirement: Keyboard moves reuse the pane shortcuts
The keyboard move of the focused pane session to a tab SHALL be `leader u` (`close-pane` of `session-panes`). The keyboard move of a tab to a new pane SHALL be `Ctrl+Enter` on its sidebar row, or `leader i` for the next tab. This change SHALL add no shortcut registry entry.

#### Scenario: The registry gains no entry
- **GIVEN** the shortcut registry after `session-panes`
- **WHEN** this change is built
- **THEN** the registry holds the same entry ids and keys
