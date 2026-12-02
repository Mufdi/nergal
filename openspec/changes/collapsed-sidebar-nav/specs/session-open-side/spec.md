## ADDED Requirements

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
