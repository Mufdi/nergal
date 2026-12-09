# linear-task-panel Specification

## Purpose
TBD - created by archiving change linear-mirror. Update Purpose after archive.

## Requirements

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

### Requirement: Team scoping and organization

The panel SHALL present a persistent Team selector in its header offering "Todos" (all selected teams) plus each team, defaulting to "Todos". The panel SHALL let the user group issues by workflow state, project, or assignee, and filter to issues assigned to the viewer. Grouping and filtering SHALL be computed locally over the mirror without re-querying Linear.

#### Scenario: Team scope filters the list

- **WHEN** the user selects a specific team in the header selector
- **THEN** the panel SHALL show only that team's issues
- **AND** selecting "Todos" SHALL show issues from all selected teams

#### Scenario: Group-by recomputed locally

- **WHEN** the user changes the group-by mode
- **THEN** the panel SHALL regroup from the mirror
- **AND** SHALL NOT issue a Linear GraphQL call to do so

#### Scenario: Assigned-to-me filter

- **WHEN** the user enables the assigned-to-me filter
- **THEN** the panel SHALL show only issues whose assignee is the viewer
- **AND** the filter SHALL resolve the viewer from an id cached at key validation, not from a possibly-stale status event

### Requirement: Completed issues shown via the mirror window

The panel SHALL offer a show-completed toggle. Because completed issues within the rolling poll window are already in the mirror (tombstoned only when they age out of scope), the toggle SHALL reveal mirror issues whose workflow-state `type` is `completed` or `canceled` rather than issuing a separate fetch, and SHALL be subject to the same local filters (team scope, assigned-to-me, group-by). Issues that have aged out of the window SHALL NOT be resurrected by the toggle.

#### Scenario: Show-completed reveals in-window done issues

- **WHEN** the user enables show-completed
- **THEN** the panel SHALL include mirror issues whose state `type` is `completed`/`canceled`
- **AND** SHALL NOT issue a separate Linear fetch to do so

#### Scenario: Show-completed respects assigned-to-me

- **WHEN** show-completed and assigned-to-me are both active
- **THEN** the panel SHALL show only the viewer's own completed issues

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

### Requirement: Floating issue-detail module

The system SHALL render a selected issue's full detail in a floating module (not in the narrow panel), reusing the existing floating-module pattern. The module SHALL show the markdown description, the sub-issue tree, the comment thread, and labels/priority/project/cycle as chips; attachments SHALL render as chips — image attachments SHALL show a thumbnail and SHALL open the original in the browser on click; the system SHALL NOT store attachment binaries. The module SHALL be read-only in this capability. The issue's StatusIcon SHALL derive its open/in-progress/done class from the workflow state's native `type`, and the priority glyph SHALL derive from the issue's integer priority.

#### Scenario: Open full detail in the floating module

- **WHEN** the user opens an issue from the list
- **THEN** a floating module SHALL render the issue's description, sub-issues, comments, and label/priority chips
- **AND** the narrow panel SHALL NOT be used as the full-detail surface

#### Scenario: Attachment opens in browser without local storage

- **WHEN** the user clicks an attachment chip
- **THEN** the system SHALL open the attachment's original URL in the browser
- **AND** SHALL NOT have stored the attachment binary locally

### Requirement: Untrusted Linear content rendered safely

Linear issue descriptions and comments are multi-writer untrusted input rendered in a WebKitGTK webview. The system SHALL render markdown descriptions and comments through a sanitizing pipeline that strips raw HTML and script (no raw-HTML passthrough) and allow-lists link schemes to `http`/`https` (no `javascript:`/`data:`). Because markdown-native inline images (`![](url)`) otherwise auto-fetch on render — a tracking-pixel / presence-leak / SSRF surface — the renderer SHALL **gate remote inline images** (suppress auto-load behind a click-to-load affordance or an image-host allow-list) rather than emit a bare auto-loading `<img>`. Attachment image thumbnails SHALL load lazily only on detail open (never in list rows) and SHALL be gated so a non-image attachment URL cannot auto-load. Opening any attachment or link original SHALL be an explicit user action **and SHALL pass the untrusted URL through the backend `validate_url` http/https allow-list before opening**, not a raw hand-off to the OS opener.

#### Scenario: Description and comments are sanitized

- **WHEN** an issue description or comment contains raw HTML, a script, or a `javascript:`/`data:` link
- **THEN** the renderer SHALL strip the HTML/script and SHALL NOT resolve the dangerous link scheme

#### Scenario: Inline remote images do not auto-load

- **WHEN** a description or comment contains an inline markdown image with a remote URL
- **THEN** the renderer SHALL NOT auto-fetch it on detail open
- **AND** loading SHALL require an explicit user action (or pass an image-host allow-list)

#### Scenario: Opening an attachment validates the scheme

- **WHEN** the user clicks an attachment chip or a link
- **THEN** the system SHALL pass the URL through `validate_url` (http/https allow-list) before opening
- **AND** a non-http(s) scheme SHALL be refused

#### Scenario: Thumbnails load lazily and gated

- **WHEN** the issue list renders
- **THEN** no attachment thumbnail SHALL auto-load in a list row
- **AND** thumbnails SHALL load only on detail open, gated against non-image URLs

### Requirement: State visibility dropdown

The panel header SHALL offer a multi-select dropdown that folds or unfolds issues by workflow state name. The dropdown SHALL list the state names present in the current pool (team scope and assigned-to-me applied), deduplicated case-insensitively and ordered by the name-first state rank. A hidden state SHALL fold, not disappear: its group in the State and My issues views, and its sub-group in the Project, Assignee and Cycle views, SHALL keep the header with glyph, name and issue count and list no issues. The fold SHALL be computed locally over the mirror without a Linear call. Sub-issue trees under a parent SHALL list every child, whatever its state and whatever the show-completed control says; expanding the parent is the fold for its tree. The selection SHALL be keyed by state name, so one choice applies to every team that has a state with that name. The selection SHALL persist in Nergal's config (`linear_hidden_states`), not in browser storage, so it survives closing the panel and restarting the app even when the app quits right after the change. Each option SHALL render as a full-width row that matches a State-tab group header: the state glyph followed by the state name, with no trailing check mark. A hidden state SHALL render dimmed, and the trigger tooltip SHALL count the folded states. The dropdown SHALL follow the keyboard mechanics of the label filter popover: Arrow Down on the trigger opens it and focuses the first option, Arrow Up and Arrow Down move between options, Space and Enter toggle the focused option without closing, and Escape closes it and returns focus to the trigger.

A group folded by the dropdown or by the show-completed control SHALL unfold for the current app session when the user clicks its header or presses Arrow Right on it, and fold again with a second click or Arrow Left. This peek SHALL NOT persist. Hiding or showing that state again, or toggling the show-completed control for a closed state, SHALL clear its peek so the group folds again.

#### Scenario: Hiding a state folds its issues
- **WHEN** the user hides "Done" in the dropdown in the State view
- **THEN** the "Done" group header SHALL stay visible with its issue count
- **AND** the panel SHALL NOT list issues whose state name is "Done"
- **AND** issues in other states SHALL stay listed

#### Scenario: Options follow the state rank
- **WHEN** the pool holds issues in Backlog, In Review and Canceled
- **THEN** the dropdown SHALL list In Review, Backlog, Canceled in that order

#### Scenario: Selection survives reopening the panel
- **WHEN** the user hides "Backlog", closes the panel and opens it again
- **THEN** the "Backlog" group SHALL still be folded

#### Scenario: Hidden option is dimmed
- **WHEN** "Done" is hidden
- **THEN** the "Done" row SHALL render dimmed and the other rows SHALL render at full opacity

#### Scenario: Selection survives an app restart
- **WHEN** the user hides "Backlog" and restarts the app
- **THEN** the "Backlog" group SHALL still be folded

#### Scenario: Unfold all restores every state
- **WHEN** the user picks "Unfold all" in the dropdown
- **THEN** no state SHALL be hidden

#### Scenario: Peek unfolds a hidden state for the session
- **WHEN** "Done" is hidden and the user presses Arrow Right on the "Done" group header
- **THEN** the "Done" group SHALL list its issues
- **AND** after an app restart the "Done" group SHALL be folded again

#### Scenario: Re-hiding clears the peek
- **WHEN** the user peeked the hidden "Done" group, then shows "Done" and hides it again in the dropdown
- **THEN** the "Done" group SHALL be folded

#### Scenario: Sub-issue trees ignore folded states
- **WHEN** "Done" is hidden, show-completed is off and the user expands a parent issue with a child in Done
- **THEN** the child in Done SHALL be listed under the parent

### Requirement: State sub-groups in Project, Assignee and Cycle views

In the Project, Assignee and Cycle views, each section SHALL split its issues into collapsible sub-groups by state name. A sub-header SHALL reuse the State-tab group header: chevron, state glyph, state name and issue count in a full-width row. Sub-groups SHALL follow the name-first state order, with closed states last, and issues without a state SHALL form a trailing "No state" sub-group. Clicking a sub-header, or pressing Arrow Left or Arrow Right on it, SHALL fold or unfold it through the same collapsed set as the section headers, unless the dropdown or the show-completed control folds that state (then it peeks, as in "State visibility dropdown"). A collapsed key SHALL combine the section key and the state name, so folding a state in one section SHALL NOT fold it in another. The hidden-state fold SHALL apply in every view. Sub-issue trees under a parent SHALL stay unchanged.

#### Scenario: Sub-groups follow the state order
- **WHEN** a project section holds issues in Done, Todo and In Review
- **THEN** the section SHALL show sub-groups In Review, Todo, Done in that order, each with its issue count

#### Scenario: Folding is per section
- **WHEN** the user folds "Todo" inside project A
- **THEN** the "Todo" sub-group inside project B SHALL stay expanded

#### Scenario: Hidden states fold sub-groups
- **WHEN** "Done" is hidden and the Assignee view is active
- **THEN** every section SHALL show its "Done" sub-group header with the issue count and list no "Done" issues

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

### Requirement: Show-completed choice persists across restarts

The show-completed control (H) SHALL persist in Nergal's config (`linear_show_completed`), not in memory or browser storage, so folding closed issues survives restarting the app. A config written before the field existed SHALL read as true, so closed issues keep showing unfolded by default.

#### Scenario: Folded closed issues stay folded after restart
- **WHEN** the user turns show-completed off and restarts the app
- **THEN** the panel SHALL open with the closed state groups folded

#### Scenario: Config without the field shows closed issues
- **WHEN** the config on disk has no `linear_show_completed`
- **THEN** the panel SHALL list closed issues unfolded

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
