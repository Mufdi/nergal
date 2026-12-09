## ADDED Requirements

### Requirement: Row actions appear on hover only

The ClickUp panel SHALL show a row's action buttons only while the mouse hovers that row. The keyboard cursor (`data-nav-selected`) SHALL NOT show them, and the row's list name SHALL stay visible on the keyboard cursor.

#### Scenario: Keyboard cursor hides the row actions

- **GIVEN** the ClickUp panel zone is focused and the mouse is outside the list
- **WHEN** the user moves the keyboard cursor to the row for task A
- **THEN** the row for task A SHALL show no row action buttons
- **AND** it SHALL still show task A's list name when the panel shows list names

#### Scenario: Hover shows the row actions

- **WHEN** the mouse hovers the row for task A
- **THEN** the row SHALL show its row action buttons

### Requirement: Fixed footer of keyboard hints

The ClickUp panel SHALL show a footer with its keyboard hints below the task list, built with the shared `HintBar` and `Hint` components. The footer SHALL stay at the bottom of the panel while the list scrolls. It SHALL list exactly: `↑/↓` move, `Enter` open, `T` tab, `S` send, `W` worktree, `P` pin, `B` bind, `R` re-inject, `C` close out, `O` open in browser. It SHALL show when the panel is not loading, lists at least one row and its list keys are active (no task detail open), with labels on wide panels and keys only on narrow ones; in the keys-only mode each key SHALL keep its action name for screen readers.

#### Scenario: Footer stays while the list scrolls

- **GIVEN** the ClickUp panel lists more tasks than fit
- **WHEN** the user scrolls the list to the end
- **THEN** the hints footer SHALL stay visible at the bottom of the panel

#### Scenario: Footer keys match the handlers

- **WHEN** the footer renders
- **THEN** every key it shows SHALL be a key the panel's handlers match for that action, taken from the same key map the handlers use
- **AND** a conditional verb (for example `C` on a row that is not bound) MAY do nothing on a row where it does not apply
