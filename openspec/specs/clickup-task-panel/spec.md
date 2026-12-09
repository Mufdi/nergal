# clickup-task-panel Specification

## Purpose
TBD - created by archiving change clickup-sync. Update Purpose after archive.

## Requirements

### Requirement: Read-only ClickUp right panel

The system SHALL provide a right-panel view registered as a singleton `clickup` view (category `tool`), openable from a TopBar icon and a keyboard shortcut, whose entry point is shown only when a ClickUp token is configured. The panel SHALL render its task list exclusively from the mirror and SHALL refresh on the `clickup:changed` event. The panel SHALL be read-only in this capability; write affordances are introduced by `clickup-writeback`.

#### Scenario: Panel entry hidden without a token

- **WHEN** no ClickUp token is configured
- **THEN** the panel's TopBar entry point SHALL NOT be shown

#### Scenario: Panel lists tasks from the mirror

- **WHEN** the user opens the panel with a configured token
- **THEN** the panel SHALL list tasks read from the mirror
- **AND** SHALL update when a `clickup:changed` event fires

#### Scenario: Panel works without an active session

- **WHEN** the user opens the panel while no session is active
- **THEN** the panel SHALL render the task list normally under a session-independent panel key
- **AND** SHALL NOT render an empty surface or depend on per-session panel state

### Requirement: Space scoping and organization

The panel SHALL present a persistent Space selector in its header offering "Todos" (all Spaces) plus each Space, defaulting to "Todos". The panel SHALL let the user group tasks by status, list, or assignee, and filter to tasks assigned to the token's user. Grouping and filtering SHALL be computed locally over the mirror without re-querying ClickUp.

#### Scenario: Space scope filters the list

- **WHEN** the user selects a specific Space in the header selector
- **THEN** the panel SHALL show only that Space's tasks
- **AND** selecting "Todos" SHALL show tasks from all Spaces

#### Scenario: Group-by recomputed locally

- **WHEN** the user changes the group-by mode
- **THEN** the panel SHALL regroup from the mirror
- **AND** SHALL NOT issue a ClickUp API call to do so

#### Scenario: Assigned-to-me filter

- **WHEN** the user enables the assigned-to-me filter
- **THEN** the panel SHALL show only tasks whose assignees include the token's user
- **AND** the filter SHALL resolve the user from an id cached at token validation, not from a possibly-stale status event

### Requirement: Closed tasks shown via ephemeral fetch

The panel SHALL offer a show-closed toggle that fetches closed tasks on demand. The fetched closed tasks SHALL be ephemeral: never written to the mirror (an upsert would un-tombstone them and fight the next reconcile), merged client-side with the mirror's open tasks, and subject to the same local filters (Space scope, assigned-to-me, group-by).

#### Scenario: Closed tasks never touch the mirror

- **WHEN** the user enables show-closed and the panel fetches closed tasks
- **THEN** the fetched tasks SHALL be merged into the view client-side
- **AND** SHALL NOT be upserted into the mirror

#### Scenario: Closed tasks respect assigned-to-me

- **WHEN** show-closed and assigned-to-me are both active
- **THEN** the panel SHALL show only the user's own closed tasks

### Requirement: Keyboard-first navigation

The panel SHALL be a focus zone (`data-focus-zone="clickup"`). List rows SHALL participate in arrow navigation via `data-nav-item`, navigable with the within-list tier (`Alt+↑/↓`). Collapsible groups SHALL support `data-nav-expanded` with arrow-left/right collapse. The group-by mode SHALL cycle with `Shift+←/→`. `Enter` on a selected task SHALL open its detail. All bindings SHALL match on `event.code` and SHALL be checked against `src/stores/shortcuts.ts` for collisions before being added.

#### Scenario: Arrow navigation through the list

- **WHEN** the panel zone is focused and the user presses the within-list nav keys
- **THEN** selection SHALL move between task rows
- **AND** `Enter` SHALL open the selected task's detail

#### Scenario: Group collapse

- **WHEN** a group header is selected and the user presses arrow-left
- **THEN** the group SHALL collapse via its `data-nav-expanded` state

### Requirement: Floating task-detail module

The system SHALL render a selected task's full detail in a floating module (not in the narrow panel), reusing the existing floating-module pattern. The module SHALL show the markdown description, subtasks, checklists, the comment thread, and attachments as chips — image attachments SHALL show a thumbnail and SHALL open the original in the browser on click; the system SHALL NOT store attachment binaries. The module SHALL be read-only in this capability.

#### Scenario: Open full detail in the floating module

- **WHEN** the user opens a task from the list
- **THEN** a floating module SHALL render the task's description, subtasks, checklists, comments, and attachment chips
- **AND** the narrow panel SHALL NOT be used as the full-detail surface

#### Scenario: Attachment opens in browser without local storage

- **WHEN** the user clicks an attachment chip
- **THEN** the system SHALL open the attachment's original URL in the browser
- **AND** SHALL NOT have stored the attachment binary locally

### Requirement: Untrusted ClickUp content rendered safely

ClickUp task descriptions and comments are multi-writer untrusted input rendered in a WebKitGTK webview. The system SHALL render markdown descriptions and comments through a sanitizing pipeline that strips raw HTML and script (no raw-HTML passthrough). Attachment image thumbnails SHALL load lazily only on detail open (never in list rows) and SHALL be gated so a non-image `thumbnail_url` cannot auto-load; opening the original SHALL be an explicit user action, not an automatic fetch.

#### Scenario: Description and comments are sanitized

- **WHEN** a task description or comment contains raw HTML or script
- **THEN** the renderer SHALL strip it
- **AND** SHALL NOT execute or pass through raw HTML

#### Scenario: Thumbnails load lazily and gated

- **WHEN** the task list renders
- **THEN** no attachment thumbnail SHALL auto-load in a list row
- **AND** thumbnails SHALL load only on detail open, gated against non-image URLs

### Requirement: Detail results are scoped to the displayed task

Async task-detail results (initial load, post-write confirm polling, comment/assignee refreshes) SHALL be applied to the view only if the task they were requested for is still the displayed task; results for a previously displayed task MUST be discarded.

#### Scenario: write confirm resolves after switching tasks

- **GIVEN** the user edits task A (status/description/checklist/due-date/assignee/comment) and the post-write confirm poll is still in flight
- **WHEN** the user opens task B before the poll resolves
- **THEN** the poll's result for A is not applied to the view, and B's detail renders B's data

#### Scenario: same-task confirm still lands

- **WHEN** a post-write confirm poll resolves while its task is still displayed
- **THEN** the refreshed detail is applied and the optimistic overlay entry is cleared, as today

### Requirement: Write lock resets on task switch

The single-flight write lock (`busy`) SHALL reset when the displayed task changes, and a stale write completing for a previous task MUST NOT clear the lock of a newer in-flight write.

#### Scenario: navigating mid-write does not lock the next task

- **GIVEN** a write on task A is in flight (lock held)
- **WHEN** the user opens task B
- **THEN** B's write controls are immediately usable

#### Scenario: stale completion does not unlock a fresh write

- **GIVEN** the user switched from task A (write in flight) to task B and started a write on B
- **WHEN** A's write completes
- **THEN** B's lock remains held until B's own write resolves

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
