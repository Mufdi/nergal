## MODIFIED Requirements

### Requirement: Read-only Linear right panel

The system SHALL provide a right-panel view registered as a singleton `linear` view (category `tool`), openable from a TopBar icon and a keyboard shortcut, whose entry point is shown only when a Linear API key is configured. The panel SHALL render its Linear issue list from the mirror and SHALL refresh on the `linear:changed` event. When the vault switch is on, the panel SHALL also list vault issue notes, as defined by "Vault issues in the Linear panel". The panel SHALL be read-only in this capability; write affordances are introduced by `linear-writeback`, and vault body editing by "Vault note body editing".

#### Scenario: Panel entry hidden without a key

- **WHEN** no Linear API key is configured
- **THEN** the panel's TopBar entry point SHALL NOT be shown

#### Scenario: Panel lists issues from the mirror

- **WHEN** the user opens the panel with a configured key
- **THEN** the panel SHALL list issues read from the mirror
- **AND** SHALL update when a `linear:changed` event fires

#### Scenario: Panel works without an active session

- **WHEN** the user opens the panel while no session is active
- **THEN** the panel SHALL render the issue list normally under a session-independent panel key
- **AND** SHALL NOT render an empty surface or depend on per-session panel state

### Requirement: Folded groups persist across restarts

The set of folded group and sub-group keys SHALL persist in Nergal's config (`linear_collapsed_groups`), not in browser storage, and SHALL be bounded to the 500 most recently folded keys. A config written before these fields existed SHALL load with both sets empty. Group keys SHALL derive only from server ids and state names, so a stored key keeps matching the same group after a restart. The one exception is a vault row whose project or assignee name matches no mirror entity: its group key SHALL be `vault-project:<name>` or `vault-assignee:<name>`, derived from the name in the note, because no server id exists for it.

#### Scenario: Quitting right after folding keeps the fold
- **WHEN** the user folds a group and quits the app immediately
- **THEN** `linear_collapsed_groups` in the config file SHALL contain that group key

#### Scenario: Collapsed set is bounded
- **WHEN** 520 distinct group keys have been folded
- **THEN** only the 500 most recently folded keys SHALL be persisted

#### Scenario: Folded state group survives a restart
- **WHEN** the user folds the "Done" group in the State view and restarts the app
- **THEN** the "Done" group SHALL still be folded

#### Scenario: Folded sub-group survives a restart
- **WHEN** the user folds the "Todo" sub-group inside project A and restarts the app
- **THEN** that sub-group SHALL still be folded and "Todo" inside project B SHALL stay expanded

#### Scenario: Unmatched vault names get a name-based group key
- **WHEN** a vault issue names a project that matches no mirror project and the Project view is active
- **THEN** its group key SHALL be `vault-project:<name>`, and a vault issue naming a mirror project SHALL use `project:<id>`

## ADDED Requirements

### Requirement: Vault issues in the Linear panel

The panel SHALL have a vault switch, off by default, stored in config as `linear_show_vault`. The bare key `V` (matched on `event.code`, no modifiers, not inside an input, textarea or editor, only while the panel zone is focused) SHALL toggle it. When it is on, the panel SHALL read the vault root of the active workspace's Obsidian config and list every file `<vault_root>/Projects/<project>/Linear/FRI-<n>.md` whose frontmatter has `type: linear-issue`, next to the Linear issues. A vault issue SHALL show its `id`, its title (the first `aliases` entry, else the id) and the Obsidian icon as its vault marker, and SHALL be grouped by its `linear_status`. The project and label filters SHALL match vault issues by name (frontmatter `project` against the project's name, `labels` against label names), and show-completed and the state visibility popover SHALL fold vault groups exactly as they fold mirror groups (by state name and state type); vault-only states SHALL appear in the popover. The assigned-to-me filter and the team filter SHALL NOT hide vault issues. In project grouping a vault issue SHALL join the group of its project name, in assignee grouping the group of its `assignee` (or the unassigned group), and in cycle grouping a group named "Vault". A note that cannot be parsed SHALL be skipped. A vault note whose `id` equals the `identifier` of a mirror issue SHALL NOT be listed. Vault rows SHALL NOT carry the `data-issue-id` attribute that Linear verbs read, SHALL NOT show a state picker or any Linear row action button, and no Linear verb (send, worktree, pin, bind, reinject, close-out) SHALL act on a vault row by key or by mouse. On a selected vault row, the bare key `T` SHALL open the vault issue in its own right-panel tab, and the bare key `O` or a click on the Obsidian icon SHALL open the note in Obsidian.

#### Scenario: Switch off by default

- **GIVEN** a config without `linear_show_vault`
- **WHEN** the panel opens
- **THEN** it SHALL list only mirror issues

#### Scenario: V shows the vault backlog

- **GIVEN** a vault with `Projects/Nergal/Linear/FRI-469.md` whose frontmatter has `type: "linear-issue"`, `id: "FRI-469"`, `project: "Nergal"`, `linear_status: "Backlog"` and alias "Skills browser integrado"
- **WHEN** the panel zone is focused and the user presses `V`
- **THEN** the panel SHALL list FRI-469 with the title "Skills browser integrado" and a vault marker under a "Backlog" group
- **AND** `linear_show_vault` SHALL be saved as true

#### Scenario: V does nothing while typing

- **GIVEN** focus inside the panel's search input
- **WHEN** the user presses `V`
- **THEN** the switch SHALL NOT change

#### Scenario: No vault configured

- **GIVEN** the active workspace has no Obsidian vault root
- **WHEN** the user turns the switch on
- **THEN** the panel SHALL list only mirror issues and SHALL show the notice "Set an Obsidian vault in Settings to show vault issues."

#### Scenario: Show-completed folds closed vault issues

- **GIVEN** the switch is on and the vault holds a note with `linear_status: "Shipped"` and `linear_status_type: "completed"`
- **WHEN** show-completed is off
- **THEN** the "Shipped" group SHALL be folded with its count, like a closed mirror group
- **AND** "Shipped" SHALL be listed in the state visibility popover

#### Scenario: A malformed note is skipped

- **GIVEN** a file `Projects/Nergal/Linear/FRI-1.md` without a closing frontmatter delimiter and a valid note FRI-2
- **WHEN** the vault issues are read
- **THEN** FRI-2 SHALL be listed and FRI-1 SHALL NOT

#### Scenario: A live issue is not duplicated

- **GIVEN** the mirror holds an issue with id `2cec522a-f486-4f16-83ac-88697a064270` and identifier `FRI-637`, and a stale note `FRI-637.md` exists in the vault
- **WHEN** the switch is on
- **THEN** FRI-637 SHALL be listed once, as a Linear issue

#### Scenario: The default filters show the vault backlog

- **GIVEN** assigned-to-me is on (its default) and the vault note FRI-469 has no `assignee`
- **WHEN** the switch is on
- **THEN** FRI-469 SHALL be listed

#### Scenario: The label filter matches vault issues by name

- **GIVEN** the label filter selects the Linear label named "Feature" and vault notes FRI-469 (labels "Feature") and FRI-470 (labels "Bug")
- **WHEN** the switch is on
- **THEN** FRI-469 SHALL be listed and FRI-470 SHALL NOT

#### Scenario: Linear verbs ignore a vault row

- **GIVEN** the switch is on and the vault row FRI-469 is selected in the panel
- **WHEN** the user presses `P`, `B`, `S` or `W`
- **THEN** no pin, bind, send or worktree action SHALL run

#### Scenario: T opens a vault issue as a tab

- **GIVEN** the switch is on and the vault row FRI-469 is selected in the panel
- **WHEN** the user presses `T`
- **THEN** a right-panel tab for the vault issue FRI-469 SHALL open and show the same content as its vault detail
- **AND** pressing `T` again on the same row SHALL focus that tab instead of opening a second one

#### Scenario: O opens the vault note in Obsidian

- **GIVEN** the switch is on and the vault row FRI-469 is selected in the panel
- **WHEN** the user presses `O` or clicks the row's Obsidian icon
- **THEN** Nergal SHALL ask Obsidian to open the note `Projects/Nergal/Linear/FRI-469.md`
- **AND** the click SHALL NOT open the vault detail

#### Scenario: O on a Linear row does nothing

- **GIVEN** a mirror issue row is selected in the panel
- **WHEN** the user presses `O`
- **THEN** nothing SHALL open

#### Scenario: A vault row shows the open-as-tab button

- **GIVEN** the switch is on and the vault row FRI-469 is listed next to a Linear row
- **WHEN** the user looks at the row's actions
- **THEN** the row SHALL show an "Open as tab (T)" icon button with the same icon, tooltip and placement as the Linear row's, next to the Obsidian icon

#### Scenario: Clicking the open-as-tab button opens the tab

- **GIVEN** the switch is on and the vault row FRI-469 is listed
- **WHEN** the user clicks the row's "Open as tab (T)" button
- **THEN** a right-panel tab for FRI-469 SHALL open and the vault detail SHALL NOT open

### Requirement: Vault issue detail

`Enter` on a vault row SHALL open a vault detail that shows the note's id, title, status, priority, milestone, estimate, labels and body, with the body rendered by the same safe markdown renderer as Linear descriptions. The vault detail SHALL use the same card size, resize behavior and layout as the Linear issue detail: the same header, the same place for status, priority, labels and the other properties, and the body below them. The detail SHALL read the note from disk when it opens, so it never shows a stale body. While the vault detail is open, the panel's list keys (arrows, `Enter`, `V`, `A`, `H`, `E`) SHALL NOT act. In view mode, the bare key `T` SHALL turn the vault detail into a right-panel tab, and the bare key `O` or the detail's Obsidian button (labeled with its `O` shortcut) SHALL open the note in Obsidian. The vault tab SHALL offer the same `O` and `M` behavior as the vault detail. The vault detail and the vault tab SHALL NOT offer the Linear issue verbs (send, worktree, pin, bind, reinject, close-out), any state change, or promote.

#### Scenario: Opening a closed vault issue

- **GIVEN** the switch is on and FRI-600 is a vault note with `linear_status: "Shipped"`
- **WHEN** the user selects it and presses `Enter`
- **THEN** a vault detail SHALL show FRI-600 with its body read-only
- **AND** pressing `S` SHALL do nothing

#### Scenario: The vault detail matches the Linear detail size

- **GIVEN** the Linear issue detail was resized to a width of 900 px
- **WHEN** the user opens the vault detail of FRI-469
- **THEN** the vault detail SHALL open at the same size and SHALL be resizable like the Linear detail

#### Scenario: T in the vault detail opens a tab

- **GIVEN** the vault detail of FRI-469 is open in view mode
- **WHEN** the user presses `T`
- **THEN** the detail SHALL close and a right-panel tab for FRI-469 SHALL open

#### Scenario: T and O do nothing while editing

- **GIVEN** the vault detail of FRI-469 is in edit mode with focus in the editor
- **WHEN** the user types `T` or `O`
- **THEN** the letter SHALL be inserted in the editor and no tab or Obsidian window SHALL open

#### Scenario: Arrow keys move a cursor over the vault detail's actions

- **GIVEN** the vault detail of an editable note FRI-469 is open in view mode with focus in the card, and its actionable elements are "Open as tab", "Open in Obsidian" and "Edit body" in that order
- **WHEN** the user presses `ArrowDown` twice, then `ArrowUp` once
- **THEN** the cursor SHALL sit on "Open as tab", then "Open in Obsidian" (first press selects the first element), then back on "Open as tab", marked with `data-nav-selected`
- **AND** at the first or last element the cursor SHALL stay put instead of wrapping

#### Scenario: Enter and Space activate the selected element

- **GIVEN** the cursor is on "Open in Obsidian" in the vault detail
- **WHEN** the user presses `Enter` or `Space`
- **THEN** Nergal SHALL ask Obsidian to open the note, exactly as the button does
- **AND** with the cursor on "Edit body" the same keys SHALL enter edit mode, and on a read-only note "Edit body" SHALL NOT be offered

#### Scenario: The vault tab has the same keyboard navigation

- **GIVEN** the vault tab of FRI-469 has focus in view mode
- **WHEN** the user presses `ArrowDown` then `Enter`
- **THEN** the first actionable element of the tab SHALL activate, and "Open as tab" SHALL NOT be offered inside the tab

#### Scenario: The cursor does not act while editing

- **GIVEN** the vault detail of FRI-469 is in edit mode with focus in the editor
- **WHEN** the user presses `ArrowDown`, `ArrowUp`, `Enter` or `Space`
- **THEN** the editor SHALL handle the key and the nav cursor SHALL NOT move or activate anything

#### Scenario: Esc out of edit mode keeps focus in the vault detail

- **GIVEN** the vault detail of FRI-469 is in edit mode with focus in the editor
- **WHEN** the user presses `Esc`
- **THEN** the detail SHALL show the body read-only and focus SHALL remain inside the detail card, so `ArrowDown`, `T`, `O`, `M` and a second `Esc` act on the detail without clicking it first

#### Scenario: The vault detail resizes from all four corners

- **GIVEN** the vault detail is open
- **WHEN** the user drags any of its four corners, including the bottom-left and bottom-right
- **THEN** the card SHALL resize, as the Linear detail does

### Requirement: Vault note body editing

A vault note SHALL be editable only when its `linear_status_type` is `backlog` or `triage` and it has no `promoted_to` value. In the vault detail of an editable note, the bare key `M` SHALL turn the body into a markdown editor and focus it; `Ctrl+S` inside the editor SHALL save. In edit mode, `Esc` with focus anywhere inside the detail SHALL leave edit mode without saving and SHALL NOT close the detail; the detail SHALL NOT consume `Esc` or `M` when focus is outside it (for example in the terminal). Saving SHALL replace only the body: the frontmatter block SHALL stay byte-identical. The backend SHALL re-check editability on save, SHALL refuse the save when the note's id is the identifier of a non-stale issue in the mirror, SHALL only write files under `<vault_root>/Projects/*/Linear/` named `FRI-<digits>.md` (resolved to their canonical path), SHALL refuse the save when the file changed since it was loaded, and SHALL write atomically. The detail of any other note SHALL NOT offer `M`.

#### Scenario: Editing a backlog note keeps the frontmatter

- **GIVEN** FRI-469 is a backlog note with no `promoted_to`
- **WHEN** the user presses `M`, replaces the body with "New scope", and presses `Ctrl+S`
- **THEN** the file SHALL hold the original frontmatter block byte-identical followed by "New scope"

#### Scenario: A promoted backlog note is read-only

- **GIVEN** a backlog note with `promoted_to: "[[FRI-640]]"`
- **WHEN** its vault detail is open
- **THEN** `M` SHALL do nothing
- **AND** a save request for it SHALL be refused by the backend

#### Scenario: A closed note cannot be written

- **GIVEN** a note with `linear_status_type: "completed"`
- **WHEN** a save request for its body reaches the backend
- **THEN** the backend SHALL refuse it and the file SHALL stay unchanged

#### Scenario: A path outside the Linear folders is refused

- **GIVEN** a save request whose identifier resolves outside `<vault_root>/Projects/*/Linear/`, such as `../../Wiki/Linear`
- **WHEN** it reaches the backend
- **THEN** the backend SHALL refuse it and write nothing

#### Scenario: Esc leaves edit mode and keeps the detail open

- **GIVEN** the vault detail of FRI-469 is in edit mode with unsaved text
- **WHEN** the user presses `Esc`
- **THEN** the detail SHALL show the saved body read-only and SHALL stay open

#### Scenario: Esc in the terminal is not taken by the detail

- **GIVEN** the vault detail of FRI-469 is open in edit mode and focus is in the session terminal
- **WHEN** the user presses `Esc` or `M`
- **THEN** the key SHALL reach the terminal and the detail SHALL keep its state

#### Scenario: A note of a live issue is refused

- **GIVEN** a backlog note `FRI-637.md` whose identifier FRI-637 is a non-stale issue in the mirror
- **WHEN** a save request for it reaches the backend
- **THEN** the backend SHALL refuse it and the file SHALL stay unchanged

#### Scenario: A note whose issue left Linear stays editable

- **GIVEN** a backlog note `FRI-469.md` and a mirror row with identifier FRI-469 marked stale
- **WHEN** a save request for its body reaches the backend
- **THEN** the backend SHALL write the new body

#### Scenario: A vault row shows no Linear controls

- **GIVEN** the switch is on and the vault row FRI-469 is rendered and selected
- **WHEN** the user hovers or selects it
- **THEN** it SHALL show no state picker and no send, worktree, pin, bind or open-as-tab button

#### Scenario: A note changed since it was loaded

- **GIVEN** the vault detail of FRI-469 is in edit mode and the file is changed on disk by another program
- **WHEN** the user presses `Ctrl+S`
- **THEN** the backend SHALL refuse the save, the file SHALL keep the other program's content, and the detail SHALL show "The note changed on disk. Reopen it to edit."
- **AND** closing and reopening the detail SHALL load the new content
