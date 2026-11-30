## ADDED Requirements

### Requirement: Linear issue as a document tab

The system SHALL let the user open a Linear issue as a non-singleton document tab of the right panel, with type `linear-issue` and id `linear-issue:<issueId>`. The tab SHALL render the issue as a single column with the same body, detail cache and actions as the floating detail, and its drill-in history SHALL be independent of the floating detail. Tabs are session-scoped, so opening one SHALL require an active session.

#### Scenario: Converting without a session keeps the detail open

- **GIVEN** no session is active and the floating detail is open
- **WHEN** the user presses `T` or clicks "Open as tab (T)"
- **THEN** a toast SHALL explain that tabs are session-scoped
- **AND** the floating detail SHALL stay open

#### Scenario: Open as tab from the floating detail toolbar

- **GIVEN** the floating detail is open for issue `FRI-605` and a session is active
- **WHEN** the user clicks the "Open as tab (T)" toolbar button
- **THEN** a tab with id `linear-issue:<id of FRI-605>` SHALL be created and activated in the right panel
- **AND** the floating detail SHALL close
- **AND** the focus zone SHALL be set to the panel so the new tab takes focus
- **AND** focus SHALL NOT return to the Linear panel list or the terminal

#### Scenario: Reopening an issue reactivates its tab

- **GIVEN** a tab for issue A is open and another tab is active
- **WHEN** the user opens issue A as a tab again
- **THEN** the existing tab for issue A SHALL become active
- **AND** the tab count SHALL NOT change

#### Scenario: Several issues coexist as tabs

- **WHEN** the user opens issue A and then issue B as tabs
- **THEN** two tabs `linear-issue:<A>` and `linear-issue:<B>` SHALL exist

#### Scenario: Tab label

- **WHEN** a tab opens for an issue present in the mirror
- **THEN** its label SHALL be the identifier followed by the title
- **AND** the label SHALL be "Issue" when the issue is not in the mirror

#### Scenario: No active session

- **GIVEN** no session is active
- **WHEN** the user triggers "Open as tab"
- **THEN** the system SHALL show a toast explaining that tabs are session-scoped
- **AND** SHALL NOT create a tab

#### Scenario: Tab shows the issue as a document with the detail's actions

- **WHEN** the tab for an issue is active
- **THEN** the tab SHALL render the issue body in one column
- **AND** the header SHALL show the title, the history navigation and the verb toolbar (assign, close-out, send, spawn, pin, bind, re-inject) without the "Open as tab" button

#### Scenario: Tab history is independent of the floating detail

- **GIVEN** a tab for issue A and the floating detail open on issue B
- **WHEN** the user drills into a sub-issue inside the tab
- **THEN** the floating detail SHALL keep showing issue B
- **AND** the tab history SHALL step with `Ctrl+←/→` only while focus is inside the tab

#### Scenario: Issue leaves the mirror while its tab is open

- **GIVEN** the tab for issue A is open and the detail payload for A is cached
- **WHEN** a sync removes A from the mirror
- **THEN** the tab SHALL stay open and keep rendering the cached payload
- **AND** SHALL NOT crash or close itself

#### Scenario: Tab verbs fire only inside their own tab

- **GIVEN** two issue tabs are open
- **WHEN** the user presses a verb key (`S`, `W`, `P`, `B`, `R`, `C`) with focus inside the active tab
- **THEN** the verb SHALL act on that tab's current issue only

## MODIFIED Requirements

### Requirement: Keyboard-first navigation

The panel SHALL be a focus zone (`data-focus-zone="linear"`). List rows SHALL participate in arrow navigation via `data-nav-item`, navigable with the within-list tier (`Alt+↑/↓`). Collapsible groups SHALL support `data-nav-expanded` with arrow-left/right collapse. The group-by mode SHALL cycle with `Shift+←/→`. `Enter` on a selected issue SHALL open its detail. The bare letter `T` SHALL open the issue as a document tab: on the selected row while the panel zone is focused, and on the open issue while the floating detail is focused. `T` SHALL NOT act while an input, textarea or editor has focus, nor with any modifier. When fired from the floating detail, `T` SHALL also close it. All bindings SHALL match on `event.code` and SHALL be checked against `src/stores/shortcuts.ts` for collisions before being added.

#### Scenario: Arrow navigation through the list

- **WHEN** the panel zone is focused and the user presses the within-list nav keys
- **THEN** selection SHALL move between issue rows
- **AND** `Enter` SHALL open the selected issue's detail

#### Scenario: Group collapse

- **WHEN** a group header is selected and the user presses arrow-left
- **THEN** the group SHALL collapse via its `data-nav-expanded` state

#### Scenario: T on a panel row opens a tab

- **GIVEN** the Linear panel zone is focused and a row for issue A is selected
- **WHEN** the user presses `T`
- **THEN** the tab `linear-issue:<A>` SHALL open and become active
- **AND** no floating detail SHALL open or close as a side effect

#### Scenario: T on a panel row wins over an open floating detail

- **GIVEN** the floating detail is open for issue B and the panel zone has focus with a row for issue A selected
- **WHEN** the user presses `T`
- **THEN** the tab `linear-issue:<A>` SHALL open
- **AND** the floating detail SHALL stay open on issue B

#### Scenario: T inside the floating detail converts it to a tab

- **GIVEN** the floating detail is open for issue A
- **WHEN** the user presses `T` with focus outside any input
- **THEN** the tab `linear-issue:<A>` SHALL open and become active
- **AND** the floating detail SHALL close

#### Scenario: T is ignored while typing

- **GIVEN** the comment textarea of the floating detail has focus
- **WHEN** the user presses `T`
- **THEN** the character SHALL be typed
- **AND** no tab SHALL open

#### Scenario: T with a modifier is ignored

- **WHEN** the user presses `Ctrl+T`, `Alt+T`, `Shift+T` or `Meta+T` in the Linear zone
- **THEN** the Linear tab verb SHALL NOT fire

#### Scenario: Row action opens a tab

- **GIVEN** a session is active and the Linear panel shows a row for issue A
- **WHEN** the user clicks the "Open as tab (T)" row action, visible on row hover and on the keyboard cursor
- **THEN** the tab `linear-issue:<A>` SHALL open and become active
- **AND** no floating detail SHALL open or close as a side effect
