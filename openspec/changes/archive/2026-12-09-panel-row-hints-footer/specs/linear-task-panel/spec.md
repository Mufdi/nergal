## MODIFIED Requirements

### Requirement: Keyboard-first navigation

The panel SHALL be a focus zone (`data-focus-zone="linear"`). List rows SHALL participate in arrow navigation via `data-nav-item`, navigable with the within-list tier (`Alt+↑/↓`) and with plain `↑/↓`. Collapsible groups SHALL support `data-nav-expanded` with arrow-left/right collapse. The group-by mode SHALL cycle with `Shift+←/→`. `Enter` on a selected issue SHALL open its detail. The bare letter `T` SHALL open the issue as a document tab: on the selected row while the panel zone is focused, and on the open issue while the floating detail is focused. `T` SHALL NOT act while an input, textarea or editor has focus, nor with any modifier. When fired from the floating detail, `T` SHALL also close it. All bindings SHALL match on `event.code` and SHALL be checked against `src/stores/shortcuts.ts` for collisions before being added.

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
- **WHEN** the user clicks the "Open as tab (T)" row action, visible on row hover
- **THEN** the tab `linear-issue:<A>` SHALL open and become active
- **AND** no floating detail SHALL open or close as a side effect

#### Scenario: Keyboard cursor hides the row actions

- **GIVEN** the Linear panel zone is focused and the mouse is outside the list
- **WHEN** the user moves the keyboard cursor to the row for issue A
- **THEN** the row for issue A SHALL show no row action buttons

#### Scenario: Hover still shows the row actions

- **WHEN** the mouse hovers the row for issue A
- **THEN** the row SHALL show its row action buttons, including "Open as tab (T)"

## ADDED Requirements

### Requirement: Fixed footer of keyboard hints

The Linear panel SHALL show a footer with its keyboard hints below the issue list, built with the shared `HintBar` and `Hint` components. The footer SHALL stay at the bottom of the panel while the list scrolls. It SHALL list exactly: `↑/↓` move, `Enter` open, `T` tab, `S` send, `W` worktree, `P` pin, `B` bind, `R` re-inject, `C` close out, `V` vault, and, only while the vault switch is on, `O` Obsidian (the only verb vault rows answer besides `T`). It SHALL show when the panel is not loading, lists at least one row and its list keys are active (no issue detail or zen view open), with labels on wide panels and keys only on narrow ones; in the keys-only mode each key SHALL keep its action name for screen readers. Vault rows SHALL follow the same hover-only rule for their action buttons.

#### Scenario: Footer stays while the list scrolls

- **GIVEN** the Linear panel lists more issues than fit
- **WHEN** the user scrolls the list to the end
- **THEN** the hints footer SHALL stay visible at the bottom of the panel

#### Scenario: Footer keys match the handlers

- **WHEN** the footer renders
- **THEN** every key it shows SHALL be a key the panel's handlers match for that action, taken from the same key map the handlers use
- **AND** a conditional verb (for example `R` on a row that is neither bound nor pinned) MAY do nothing on a row where it does not apply

#### Scenario: Vault switch adds the Obsidian hint

- **GIVEN** the vault switch is on
- **WHEN** the footer renders
- **THEN** it SHALL end with the `O` Obsidian hint after the `V` vault hint
