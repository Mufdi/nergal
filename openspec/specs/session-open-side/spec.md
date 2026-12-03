# session-open-side Specification

## Purpose
TBD - created by archiving change session-open-side. Update Purpose after archive.

## Requirements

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
A session menu SHALL open on a right-click of a sidebar session row and on a right-click of a TopBar session tab. The sidebar row SHALL NOT show a hover button that opens the menu. It SHALL show, beside the `Rename` and `Delete` hover buttons, one hover quick-action button for the session's `Open beside` or `Move to tab` item (the first of those two the menu would list, none when the menu lists neither). The button SHALL have the `aria-label` and tooltip of that item, SHALL run the action directly without opening a menu, and a click on it SHALL NOT open the session.

#### Scenario: The hover button opens beside
- **GIVEN** the layout holds `[s1]` with room for 2 panes, `s3` is in no pane, and the user hovers the sidebar row of `s3`
- **WHEN** the user clicks the `Open beside` button on that row
- **THEN** the layout holds `[s1, s3]` and no menu opens

#### Scenario: The hover button moves a pane session to a tab
- **GIVEN** the layout holds `[s1, s2]` and the user hovers the sidebar row of `s2`
- **WHEN** the user clicks the `Move to tab` button on that row
- **THEN** the layout holds `[s1]` and `s2` is in no pane

#### Scenario: No quick action when the menu lists neither item
- **GIVEN** the layout holds `[s1]` and the user hovers the sidebar row of `s1`, or the row of a `completed` session in no pane
- **WHEN** the row shows its hover buttons
- **THEN** it shows `Rename` and `Delete` only, and no `Session actions`, `Open beside` or `Move to tab` button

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
A click or key inside the open menu SHALL act only on the menu. It SHALL NOT also open the row's session or activate the selected sidebar row, for a menu opened by right-click. The sidebar letters `d` and `r` SHALL NOT start a delete or a rename.

#### Scenario: Enter on a menu item runs only that item
- **GIVEN** the sidebar zone has focus, the selected row is `s2`, the layout holds `[s1]` with room for 2 panes, and the menu of `s3` is open
- **WHEN** the user moves to `Open beside` and presses `Enter`
- **THEN** the layout holds `[s1, s3]`
- **AND** `s2` is in no pane

#### Scenario: Move to tab from the context menu stays moved
- **GIVEN** the layout holds `[s1, s2]` and the user right-clicked the sidebar row of `s2`
- **WHEN** the user clicks `Move to tab`
- **THEN** the layout holds `[s1]` and `s2` is in no pane

#### Scenario: Global shortcuts ignore keys while a menu is open
- **GIVEN** a session menu is open on any surface and `terminalFullscreenAtom` is false
- **WHEN** the user presses `Ctrl+Enter`, an `Alt+←` or `Alt+→` pane walk, or a leader chord
- **THEN** the global dispatcher runs no entry, and `terminalFullscreenAtom` is false

#### Scenario: Enter on the focused hover button does not open the highlighted row
- **GIVEN** the `Open beside` button of row `s3` holds DOM focus, the layout has room, and the highlighted row is `s2`
- **WHEN** the user presses `Enter`
- **THEN** the layout holds `s3` in a new pane and `s2` is in no pane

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

#### Scenario: Rename from the context menu keeps the input
- **GIVEN** the user right-clicked the sidebar row of `s3`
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

### Requirement: The collapsed sidebar separates workspace groups
The collapsed sidebar SHALL list session icons grouped by workspace, in workspace order, then session order. A `completed` session SHALL NOT appear. A workspace with no listed session SHALL NOT form a group. A separator SHALL sit between two consecutive groups, SHALL NOT sit before the first group, and SHALL NOT sit after the last group. Two separators SHALL NOT be adjacent. Hovering a separator SHALL show the name of the workspace whose group follows it, in an immediate tooltip. A separator SHALL NOT be a nav item. The separator hover area SHALL be at least 16px wide and 8px tall.

#### Scenario: Two workspaces get one separator
- **GIVEN** workspace `alpha` holds sessions `a1`, `a2` and workspace `beta` holds session `b1`, all `running`
- **WHEN** the collapsed sidebar lays out its entries
- **THEN** the entries are `a1`, `a2`, separator(`beta`), `b1`

#### Scenario: One workspace gets no separator
- **GIVEN** workspace `alpha` holds sessions `a1`, `a2`
- **WHEN** the collapsed sidebar lays out its entries
- **THEN** the entries are `a1`, `a2`

#### Scenario: A workspace with only completed sessions is skipped
- **GIVEN** `alpha` holds `a1` (`running`), `beta` holds `b1` (`completed`), and `gamma` holds `c1` (`running`)
- **WHEN** the collapsed sidebar lays out its entries
- **THEN** the entries are `a1`, separator(`gamma`), `c1`

#### Scenario: Three workspaces get two separators and none at the edges
- **GIVEN** `alpha`, `beta` and `gamma` each hold one `running` session
- **WHEN** the collapsed sidebar lays out its entries
- **THEN** the entries are `alpha` icon, separator(`beta`), `beta` icon, separator(`gamma`), `gamma` icon
- **AND** the first and last entries are icons

#### Scenario: Hovering a separator names the workspace
- **GIVEN** the collapsed sidebar shows a separator before the group of workspace `beta`
- **WHEN** the pointer enters the separator hover area
- **THEN** a tooltip reads `beta` with no delay

### Requirement: The collapsed sidebar supports keyboard navigation
With the sidebar zone focused and the sidebar collapsed, `ArrowDown` and `ArrowUp` SHALL move a cursor over the session icons, in layout order, using `data-nav-item` and `data-nav-selected` without moving DOM focus. The next position SHALL derive from the icon that currently holds `data-nav-selected`, and from none when no icon holds it. The cursor SHALL stop at the first and last icon. Separators SHALL NOT take the cursor. The sidebar SHALL NOT render a hidden copy of the expanded workspace list while collapsed. The cursor index SHALL reset to none when the sidebar collapses or expands.

#### Scenario: ArrowDown with no cursor starts at the first icon
- **GIVEN** the sidebar is collapsed with icons `a1`, `a2`, `b1` and no icon holds `data-nav-selected`
- **WHEN** the user presses `ArrowDown`
- **THEN** the cursor is on `a1`

#### Scenario: ArrowUp with no cursor starts at the last icon
- **GIVEN** the same icons and no cursor
- **WHEN** the user presses `ArrowUp`
- **THEN** the cursor is on `b1`

#### Scenario: Entering the zone marks the first icon and ArrowDown moves on
- **GIVEN** focus entered the sidebar zone and the first icon `a1` holds `data-nav-selected`
- **WHEN** the user presses `ArrowDown`
- **THEN** the cursor is on `a2`

#### Scenario: The cursor crosses a separator without stopping on it
- **GIVEN** the cursor is on `a2`, and a separator sits between `a2` and `b1`
- **WHEN** the user presses `ArrowDown`
- **THEN** the cursor is on `b1`

#### Scenario: The cursor stops at the last icon
- **GIVEN** the cursor is on `b1`, the last icon
- **WHEN** the user presses `ArrowDown`
- **THEN** the cursor stays on `b1`

#### Scenario: Collapsing resets the cursor
- **GIVEN** the expanded sidebar has a row that holds `data-nav-selected`
- **WHEN** the user collapses the sidebar
- **THEN** no element holds `data-nav-selected`

#### Scenario: No hidden workspace rows exist while collapsed
- **GIVEN** the sidebar is collapsed
- **WHEN** the sidebar zone is queried for `[data-nav-item]`
- **THEN** every match is a collapsed session icon

### Requirement: The collapsed cursor is visible and named
The icon that holds `data-nav-selected` in the collapsed sidebar SHALL show a background highlight (not a ring) distinct from the hover tint and SHALL show a label with its workspace name and session name. The label SHALL be hidden while the mouse is over that icon. The highlight and the label SHALL show only while the sidebar zone holds focus, and only on the icon that holds the cursor. The label SHALL NOT change the column width and SHALL draw above the terminal panel.

#### Scenario: The cursor icon shows highlight and label
- **GIVEN** the sidebar is collapsed and the cursor is on the icon of session `fix login` in workspace `alpha`
- **WHEN** the user looks at the icon
- **THEN** the icon shows a background highlight and a label `alpha · fix login`

#### Scenario: Leaving the sidebar hides highlight and label
- **GIVEN** the sidebar is collapsed and the cursor is on the icon of `s2`
- **WHEN** the user presses `Enter` and the terminal takes focus
- **THEN** the icon of `s2` shows no highlight and no label, although it still holds `data-nav-selected`

#### Scenario: The label follows the cursor
- **GIVEN** the cursor is on `a1`
- **WHEN** the user presses `ArrowDown`
- **THEN** only the next icon shows a label

### Requirement: Alt+Arrow moves the sidebar cursor
In the sidebar zone, `Alt+ArrowUp` and `Alt+ArrowDown` SHALL move the `data-nav-selected` cursor exactly like the arrow keys and SHALL NOT move DOM focus.

#### Scenario: Alt+ArrowDown moves the cursor like ArrowDown
- **GIVEN** the sidebar zone holds focus and the cursor is on `a1`, followed by `a2` and `b1`
- **WHEN** the user presses `Alt+ArrowDown` twice and then `Enter`
- **THEN** `b1` opens, and DOM focus stayed on the zone container throughout

### Requirement: Project jump works in the collapsed sidebar
`Ctrl+Shift+N` SHALL set the sidebar zone, the focused workspace and the selected workspace. While collapsed, it SHALL put the cursor on the first icon of the target workspace's group, found by a query scoped to the sidebar zone. If that workspace has no icon, no icon SHALL take the cursor. It SHALL NOT expand the sidebar.

#### Scenario: Jump selects the first icon of the group
- **GIVEN** the sidebar is collapsed, `alpha` holds `a1`, `a2`, and `beta` holds `b1`, `b2`
- **WHEN** the user presses `Ctrl+Shift+2`
- **THEN** `b1` holds `data-nav-selected` and the sidebar zone has focus

#### Scenario: Jump to a workspace with no icon selects nothing
- **GIVEN** the sidebar is collapsed and `beta` holds only a `completed` session
- **WHEN** the user presses `Ctrl+Shift+2`
- **THEN** no icon holds `data-nav-selected`
- **AND** the sidebar zone has focus

### Requirement: Collapsed icons open sessions like expanded rows
A plain click or `Enter` on a collapsed-sidebar icon SHALL open the session with the same path as a click on its expanded row: the `focused` placement, a resume of an idle session that has no terminal, and `focusZoneAtom` set to `"terminal"`. `Ctrl+click` or `Ctrl+Enter` SHALL open the session beside. Each collapsed icon SHALL carry `data-session-id`, so `Ctrl+Enter` with a highlighted icon opens it beside and SHALL NOT toggle the fullscreen terminal.

#### Scenario: Enter on a live session focuses the terminal
- **GIVEN** the sidebar is collapsed, the cursor is on the icon of `s2`, and `s2` has a terminal
- **WHEN** the user presses `Enter`
- **THEN** the focused pane holds `s2`
- **AND** `focusZoneAtom` is `"terminal"`

#### Scenario: Enter on an idle session resumes it
- **GIVEN** the sidebar is collapsed, the cursor is on the icon of `s5`, and `s5` is idle, has no terminal and is not in the fresh set
- **WHEN** the user presses `Enter`
- **THEN** the launch mode of `s5` is `"continue"`

#### Scenario: A plain click on an idle icon resumes it
- **GIVEN** the sidebar is collapsed and `s5` is idle, has no terminal and is not in the fresh set
- **WHEN** the user clicks the icon of `s5`
- **THEN** the launch mode of `s5` is `"continue"` and `focusZoneAtom` is `"terminal"`

#### Scenario: A fresh session does not resume
- **GIVEN** `s6` is in the fresh set and has no terminal
- **WHEN** the user presses `Enter` on its collapsed icon
- **THEN** the launch mode of `s6` stays unset

#### Scenario: Ctrl+Enter opens the highlighted icon beside
- **GIVEN** the sidebar is collapsed, the layout holds `[s1]` with room for 2 panes, and the cursor is on the icon of `s2`
- **WHEN** the user presses `Ctrl+Enter`
- **THEN** the layout holds `[s1, s2]` and `focusedIndex` is 1
- **AND** the fullscreen terminal does not toggle

#### Scenario: Ctrl+Enter with no highlighted icon keeps fullscreen
- **GIVEN** the sidebar is collapsed with no highlighted icon
- **WHEN** the user presses `Ctrl+Enter` in the sidebar zone
- **THEN** the fullscreen terminal toggles
