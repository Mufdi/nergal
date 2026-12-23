---
status: archived
implemented: 2026-03-25
archived: 2026-04-04
files:
  - src/components/ui/TabBar.tsx
  - src/stores/rightPanel.ts
  - src/components/layout/TopBar.tsx
  - src/components/layout/RightPanel.tsx
  - src/components/layout/StatusBar.tsx
  - src/components/layout/Sidebar.tsx
---

## Purpose

Implement a session-scoped tab bar in the right panel with preview/pinned behavior, overflow handling, unsaved indicators, and TopBar icon integration.

## Implementation Notes

Core requirements implemented. Known deviations:
- **Preview tabs**: Mechanism exists (previewTabId, pinTabAction) but UI lacks italic styling and single-click trigger is not enforced in TabBar.
- **Pinned tabs**: pinTabAction exists but no double-click handler in TabBar. Auto-pin on edit not wired.
- **Status bar git metadata**: Shows branch name but not from tabs context.

## Requirements

### Requirement: Tab bar renders in right panel header
The right panel SHALL display a horizontal tab bar below the panel header showing all open tabs for the active session. Each tab SHALL display a type icon, title text, and close button.

#### Scenario: Tab bar with multiple tabs
- **WHEN** the active session has 3 open tabs (plan, diff, tasks)
- **THEN** the tab bar shows 3 tab items with appropriate icons and titles in order of opening

#### Scenario: Empty tab state
- **WHEN** the active session has no open tabs
- **THEN** the right panel shows an empty state message with hint text

### Requirement: Preview tab behavior (single-click)
Single-clicking an item in file list, spec list, or plan list SHALL open it as a preview tab. Preview tabs SHALL render with italic title text. Only one preview tab SHALL exist at a time per session — opening a new preview replaces the previous one.

#### Scenario: Open preview tab
- **WHEN** user single-clicks a file in the file sidebar
- **THEN** a preview tab opens with italic title, showing that file's content

#### Scenario: Preview replaces preview
- **WHEN** a preview tab for "auth.rs" is open and user single-clicks "main.rs"
- **THEN** the "auth.rs" preview tab is replaced by "main.rs" preview tab

#### Scenario: Preview does not replace pinned
- **WHEN** a pinned tab for "auth.rs" and a preview tab for "main.rs" exist, and user single-clicks "config.rs"
- **THEN** the "main.rs" preview is replaced by "config.rs", the "auth.rs" pinned tab remains

### Requirement: Pinned tab behavior (double-click)
Double-clicking an item SHALL open it as a pinned tab with normal (non-italic) title. Pinned tabs persist until explicitly closed. Editing content in a preview tab SHALL auto-pin it.

#### Scenario: Double-click pins tab
- **WHEN** user double-clicks a spec in the spec list
- **THEN** a pinned tab opens with normal title text

#### Scenario: Editing auto-pins
- **WHEN** a preview tab is open for a plan and user modifies the content
- **THEN** the tab becomes pinned (title changes from italic to normal)

### Requirement: Session-scoped tab state
Each session SHALL maintain its own independent set of open tabs. Switching the active session SHALL switch the tab bar to show that session's tabs without destroying the previous session's tab state.

#### Scenario: Switch session preserves tabs
- **WHEN** session A has tabs [plan, diff] and session B has tabs [spec, tasks], and user switches from A to B
- **THEN** tab bar shows [spec, tasks] and session A's tabs remain in memory

#### Scenario: New session starts with no tabs
- **WHEN** a new session is created
- **THEN** the tab bar is empty for that session

### Requirement: Tab types support mixed content
The tab bar SHALL support these content types in the same bar: plan, diff, spec, tasks, git, transcript, file, conflict. Each type SHALL have a distinct icon. Singleton types (tasks, git) SHALL have at most one tab per session. `conflict` tabs SHALL be singleton per `(session, file path)` pair — opening a conflict tab for an already-open file focuses the existing tab.

#### Scenario: Singleton tab reuse
- **WHEN** tasks tab is open and user triggers "open tasks" again
- **THEN** the existing tasks tab is focused, no duplicate created

#### Scenario: Multiple file tabs
- **WHEN** user opens diff for "auth.rs" and then pins diff for "main.rs"
- **THEN** both file-specific tabs coexist in the tab bar

#### Scenario: Conflict tab reuse per file
- **WHEN** a conflict tab for `src/foo.ts` is open and user clicks Resolve on the same file again
- **THEN** the existing conflict tab is focused; no duplicate created

#### Scenario: Multiple conflict tabs for different files
- **WHEN** session has conflicts in `src/a.ts` and `src/b.ts` and user clicks Resolve on both
- **THEN** two conflict tabs coexist in the tab bar, one per file

### Requirement: Tab overflow handling
When tabs exceed the available width, the tab bar SHALL scroll horizontally. Navigation arrows SHALL appear at bar edges. A dropdown button SHALL show all open tabs for quick selection.

#### Scenario: Overflow with scroll
- **WHEN** 8 tabs are open and only 5 fit visually
- **THEN** left/right scroll arrows appear and a "..." dropdown button shows all 8 tabs

### Requirement: Unsaved changes indicator
Tabs with unsaved modifications SHALL display a dot in the place of the close icon. The dot SHALL be a labelled close button and SHALL turn into the close icon under the pointer. A user close of a file tab SHALL save its pending text first. When that save succeeds the tab SHALL close without a question. When it fails, finds a conflict or does not end within 2 seconds, the tab SHALL stay open and a dialog SHALL ask `Discard unsaved changes?` with the file name in its body and the buttons `Discard` and `Cancel`. Plain Enter SHALL NOT confirm it. `Discard` SHALL close the tab and drop its text. A save that already runs when the user discards MAY still finish. `Cancel` SHALL keep both. The dialog SHALL act only on the session and the tab it opened for, and a repeated close request SHALL NOT open a second one. An agent close of a tab with unsaved changes SHALL be refused with the reason `tab_dirty`, without a dialog, unless it carries an explicit discard. An agent close of a tab without unsaved changes SHALL work as before.

#### Scenario: Plan with edits shows dot
- **WHEN** user modifies a plan in the editor
- **THEN** the plan tab shows a filled dot instead of the × close icon

#### Scenario: Close unsaved tab confirms
- **GIVEN** the tab `foo.ts` holds ` EDITX` and its save fails
- **WHEN** the user closes the tab and chooses `Cancel`
- **THEN** the tab SHALL stay open with ` EDITX`
- **AND** when the user closes it again and chooses `Discard`, the tab SHALL close

#### Scenario: Closing saves without asking
- **GIVEN** the user typed ` EDITX` in `foo.ts` 100 ms ago
- **WHEN** the user clicks the dot of the tab
- **THEN** the file SHALL hold ` EDITX`, the tab SHALL close, and no dialog SHALL open

#### Scenario: The dialog stays bound to its session
- **GIVEN** sessions `s1` and `s2` each have a tab for `src/foo.ts`, and the dialog is open for the tab of `s1`
- **WHEN** `s2` becomes active, the user requests the close once more and then chooses `Discard`
- **THEN** the tab of `s1` SHALL close, the tab of `s2` SHALL stay open, and no second dialog SHALL open

#### Scenario: An agent close never asks
- **GIVEN** the active tab `foo.ts` has unsaved changes
- **WHEN** an agent runs the `close-tab` action on the panel
- **THEN** no dialog SHALL open, the tab SHALL keep its text, and the result SHALL hold `effect: false` and the reason `tab_dirty`

#### Scenario: Agent closes that still work
- **GIVEN** the tab `a.ts` has no unsaved changes and the tab `b.ts` has them
- **WHEN** an agent runs the `close-tab` action on `a.ts`, and `tab.close` with `discard=true` on `b.ts`
- **THEN** both tabs SHALL close, and the file `b.ts` SHALL NOT receive the discarded text

#### Scenario: Asks after at most 2 s, keeps the tab on Cancel and closes it on Discard

- **GIVEN** the save of the tab `foo.ts` never returns
- **WHEN** the user closes the tab and 2 seconds pass
- **THEN** the dialog SHALL open, `Cancel` SHALL keep the tab with its text, and `Discard` SHALL close it

### Requirement: TopBar icon buttons open panel tabs
The TopBar SHALL display icon buttons for panel types (Plan, Files, Diff, Spec, Tasks, Git). Clicking an icon SHALL open or focus a tab of that type in the right panel. If the right panel is collapsed, it SHALL expand.

#### Scenario: Icon opens new tab
- **WHEN** no plan tab is open and user clicks the Plan icon in TopBar
- **THEN** a new Plan tab opens in the right panel and becomes active

#### Scenario: Icon focuses existing tab
- **WHEN** a plan tab is already open and user clicks the Plan icon
- **THEN** the existing plan tab becomes active (focused)

#### Scenario: Icon expands collapsed panel
- **WHEN** the right panel is collapsed and user clicks any TopBar icon
- **THEN** the right panel expands and the corresponding tab opens

### Requirement: File sidebar within right panel
When a Files or Diff tab is active, a narrow sidebar SHALL appear on the right edge of the panel listing modified files for the active session. Clicking a file SHALL open its diff as a preview tab.

#### Scenario: File sidebar appears for file-related tabs
- **WHEN** user opens a Files tab
- **THEN** a narrow sidebar appears listing files from the active session's modified files atom

#### Scenario: File sidebar hidden for non-file tabs
- **WHEN** user switches to a Tasks or Plan tab
- **THEN** the file sidebar is hidden

### Requirement: Status bar shows git metadata
The status bar SHALL display the active session's git branch name, dirty indicator (dot), and commits-ahead count. This data SHALL refresh on session switch and after tool-use hook events.

#### Scenario: Status bar shows branch info
- **WHEN** active session is on branch "nergal/fix-auth" with uncommitted changes and 3 commits ahead
- **THEN** status bar shows "⎇ nergal/fix-auth ● +3"

#### Scenario: Main branch session shows no worktree info
- **WHEN** active session has no worktree (first session, uses repo root)
- **THEN** status bar shows "⎇ main" with no dirty or ahead indicators

### Requirement: Sidebar shows only workspaces and sessions
The left sidebar SHALL contain only the workspace/session tree. Tasks and Git tabs SHALL be removed from the sidebar. The sidebar header SHALL have no tab switcher.

#### Scenario: Sidebar has no tabs
- **WHEN** the app loads
- **THEN** the sidebar shows only the workspaces tree with expandable sessions, no tab bar at top

### Requirement: TabType union no longer includes pr or conflicts
The `TabType` union SHALL be `"plan" | "diff" | "spec" | "tasks" | "git" | "transcript" | "file"`. The `pr` and `conflicts` values are removed because both surfaces moved into the GitPanel chip system and no longer materialize as document tabs.

#### Scenario: Type union audit
- **WHEN** any code attempts to set `tab.type = "pr"` or `"conflicts"`
- **THEN** TypeScript rejects it (compile-time safety)

#### Scenario: PANEL_CATEGORY_MAP audit
- **WHEN** the panel category map is queried for any TabType
- **THEN** it returns `"document"` or `"tool"` for the 7 remaining types; `pr` and `conflicts` are absent

### Requirement: SINGLETON_TYPES no longer includes conflicts
`SINGLETON_TYPES` SHALL be `["tasks", "git"]`. `conflicts` is removed; the chip is intrinsically singleton-by-construction (per workspace, persisted in `gitChipModeAtom`).

#### Scenario: openTabAction singleton check
- **WHEN** `openTabAction` is invoked with `tab.type = "tasks"` or `"git"` and a tab of that type already exists
- **THEN** the existing tab is focused (no duplicate)
- **AND** the `conflicts` branch in the singleton check is gone — there is no tab of that type to deduplicate

### Requirement: Session-scoped state is reclaimed on permanent close

When a session is permanently destroyed (soft-close finalize, or grace-window delete), the system SHALL remove that session's entries from every registered session-keyed store map. Session-keyed map atoms SHALL be created through the registering factory so new ones participate automatically. State MUST survive the soft-close/grace window itself (restore keeps full panel state). When a soft-closed session is open again in a TopBar tab or in a pane, its pending close SHALL be dropped at once: its finalize timer cleared and its "Undo" toast dismissed. Finalize SHALL also skip a session that is open in a tab or a pane. Soft-closing a session that already has a pending close SHALL replace that close, so a session has at most one pending close. The "Undo" toast button SHALL name the current "reopen-tab" binding, for example `Undo (Ctrl+Shift+T)`. With the panel zone focused, the "reopen-tab" binding SHALL reopen the last closed panel tab, or restore the pending session close when no panel tab is waiting.

#### Scenario: finalize prunes the maps

- **GIVEN** a session with populated activity, git, plan, and panel state
- **WHEN** its soft-close window elapses and finalize runs
- **THEN** no registered store map retains an entry under that session id

#### Scenario: restore within the window keeps state

- **WHEN** the user undoes a session close within the soft-close window
- **THEN** the session's panel state is intact (prune did not run)

#### Scenario: grace-window delete prunes too

- **WHEN** a session (or its workspace) is deleted via the grace-delete path and the grace timer fires
- **THEN** the session's entries are removed from all registered maps

#### Scenario: A session reopened during the window survives finalize

- **GIVEN** session `s1` soft-closed at time 0
- **WHEN** the user opens `s1` again from the sidebar at time 2 s, and the 5 s window elapses
- **THEN** `s1`'s terminal is not destroyed, its PTY is not killed, its state is not pruned, and it has no pending close

#### Scenario: A session reopened only in a pane survives finalize

- **GIVEN** session `s1` soft-closed at time 0
- **WHEN** `s1` is placed in a pane at time 2 s without a TopBar tab, and the 5 s window elapses
- **THEN** `s1`'s terminal is not destroyed

#### Scenario: A reopen drops the pending close at once

- **GIVEN** session `s1` soft-closed at time 0
- **WHEN** the user opens `s1` again at time 2 s
- **THEN** `s1` has no pending close and its "Undo" toast is dismissed at time 2 s

#### Scenario: Reopen-last skips a session that is open again

- **GIVEN** sessions `s1` and `s2` soft-closed in that order, and `s2` opened again
- **WHEN** the user presses the "reopen-tab" binding
- **THEN** `s1` is restored

#### Scenario: Closing again replaces the pending close

- **GIVEN** session `s1` soft-closed at time 0 and opened again at time 1 s
- **WHEN** the user soft-closes `s1` again at time 2 s
- **THEN** `s1` has one pending close, and its terminal is destroyed at time 7 s

#### Scenario: The Undo button names the binding

- **GIVEN** the "reopen-tab" binding is `ctrl+shift+t`
- **WHEN** a session is soft-closed
- **THEN** the toast button reads `Undo (Ctrl+Shift+T)`

#### Scenario: The panel zone falls back to the session

- **GIVEN** the panel zone focused, no closed panel tab waiting, and session `s1` soft-closed
- **WHEN** the user presses the "reopen-tab" binding
- **THEN** `s1` is restored

### Requirement: File tabs save by themselves

An editable file tab SHALL write its text to disk 1 second after the last change, and at once when the user presses Ctrl+S, when the tab is hidden for any reason (another tab, a tool panel, a collapsed panel, another session), when the user closes the tab, and when the app quits or restarts. The tab SHALL be marked unsaved exactly while its text differs from its disk reference: the text last read from disk into the tab or last written to disk by a save of the tab. Text typed while a save runs SHALL be saved by a later save. The saves of one tab SHALL run one at a time. A save SHALL reach the file of the session that owns the tab, also when another session is active. A save SHALL keep the line ending that the file uses most. Opening and hiding a tab without a change SHALL NOT write the file.

#### Scenario: A pause saves the change

- **GIVEN** the tab `foo.ts` is open and unchanged
- **WHEN** the user types ` EDITX` and 1 second passes
- **THEN** the file SHALL hold ` EDITX` and the tab SHALL NOT be marked unsaved

#### Scenario: Hiding the tab saves at once

- **GIVEN** the user typed ` EDITX` in `foo.ts` 100 ms ago
- **WHEN** the user shows another tab and returns
- **THEN** the file SHALL hold ` EDITX`, and the editor SHALL show ` EDITX`

#### Scenario: A session switch saves in the right session

- **GIVEN** sessions `s1` and `s2` each have a tab for `src/foo.ts`, and the user typed ` EDITX` in the tab of `s1` 100 ms ago
- **WHEN** the user switches to `s2`
- **THEN** the file of `s1` SHALL hold ` EDITX`, and the file and the tab of `s2` SHALL NOT change

#### Scenario: Text typed during a save is saved too

- **GIVEN** a save of ` EDITX` is running
- **WHEN** the user types ` MORE`, or restores the original text, and shows another tab before the save ends
- **THEN** once all saves end, the file SHALL hold exactly the last text of the tab, and the tab SHALL NOT be marked unsaved

#### Scenario: Quitting saves pending text

- **GIVEN** the user typed ` EDITX` in `foo.ts` 100 ms ago
- **WHEN** the user closes the app window
- **THEN** the file SHALL hold ` EDITX` before the app ends

#### Scenario: Restarting saves pending text

- **GIVEN** the user typed ` EDITX` in `foo.ts` 100 ms ago
- **WHEN** the app restarts, from Settings or by an agent or an update
- **THEN** the file SHALL hold ` EDITX` before the restart

#### Scenario: Windows line endings survive a save

- **GIVEN** the file holds `a\r\nb\r\n`
- **WHEN** the user types `X` after `a` and the tab saves
- **THEN** the file SHALL hold `aX\r\nb\r\n`

#### Scenario: Looking at a file does not write it

- **WHEN** the user opens `foo.ts`, waits 2 seconds and shows another tab
- **THEN** Nergal SHALL NOT write `foo.ts`

### Requirement: Autosave never overwrites another version

A save SHALL compare the file on disk with the disk reference of the tab in the same backend operation that writes, and SHALL write only when they are equal. When they differ, or the file no longer exists, the save SHALL write nothing and the tab SHALL enter conflict: it SHALL keep the user's text, stay marked unsaved, stop saving by itself, and show a notice above the text. The notice SHALL read `This file changed on disk. Autosave is paused.` with the buttons `Keep mine` and `Load disk version`, or `This file was deleted. Autosave is paused.` with the button `Keep mine`. `Keep mine` SHALL write the user's text over the version the notice reported; a newer version SHALL raise the conflict again. `Keep mine` on a deleted file SHALL create the file; when a file is there again, the conflict SHALL return as a changed file, and when its folder is gone the save SHALL fail with an error. `Load disk version` SHALL replace the text of the tab with the file. Either one SHALL end the conflict and give the editor the focus. When the disk version cannot be read, the text and the conflict SHALL stay and a notice SHALL read `Could not load the disk version: ` followed by the error. Ctrl+S during a conflict SHALL NOT write. The text and the conflict SHALL survive hiding the tab.

#### Scenario: An agent changed the file under the edit

- **GIVEN** the tab `foo.ts` was read as `A`, the user typed ` EDITX`, and an agent then wrote `B` to the file
- **WHEN** the tab saves
- **THEN** the file SHALL still hold `B`, the tab SHALL show `A EDITX`, be marked unsaved, and show `This file changed on disk. Autosave is paused.`

#### Scenario: Keep mine writes the user's text

- **GIVEN** that conflict
- **WHEN** the user chooses `Keep mine`
- **THEN** the file SHALL hold `A EDITX`, the notice SHALL go away, and the tab SHALL NOT be marked unsaved

#### Scenario: Load disk version drops the user's text

- **GIVEN** that conflict
- **WHEN** the user chooses `Load disk version`
- **THEN** the tab SHALL show `B`, the notice SHALL go away, and the tab SHALL NOT be marked unsaved

#### Scenario: A conflict survives hiding the tab

- **GIVEN** that conflict
- **WHEN** the user presses Ctrl+S, shows another tab, waits 2 seconds and returns
- **THEN** the file SHALL still hold `B`, and the tab SHALL show `A EDITX` and the notice

#### Scenario: A deleted file is not created again by itself

- **GIVEN** the user typed ` EDITX` in `foo.ts`, and the file is deleted before the save
- **WHEN** the tab saves
- **THEN** the file SHALL NOT exist, and the notice SHALL read `This file was deleted. Autosave is paused.`

#### Scenario: Keep mine creates a deleted file

- **GIVEN** the tab shows `This file was deleted. Autosave is paused.` and holds `A EDITX`
- **WHEN** the user chooses `Keep mine`
- **THEN** the file SHALL hold `A EDITX` and the notice SHALL go away

#### Scenario: A deleted file that came back

- **GIVEN** the tab shows the deleted notice, and an agent then creates the file with `C`
- **WHEN** the user chooses `Keep mine`
- **THEN** the file SHALL still hold `C`, and the notice SHALL read `This file changed on disk. Autosave is paused.`

#### Scenario: Says that the load failed, keeps text and conflict

- **GIVEN** the tab shows the changed notice and holds `A EDITX`, and the file cannot be read
- **WHEN** the user chooses `Load disk version`
- **THEN** a notice SHALL start with `Could not load the disk version: `, the tab SHALL still show `A EDITX` and the changed notice, and no notice SHALL start with `Not saved: `

### Requirement: Text that cannot be saved goes to a recovery copy

When the app quits or restarts, or a session is permanently closed (its tab was closed, or the session or its workspace was deleted, also by the cleanup after a merge), each file tab whose text could not be saved (a conflict, a failed save, or a save that did not end within 2 seconds of the exit) SHALL be written to a recovery copy in the app's own data folder, outside every repository, readable only by the user. A copy SHALL NOT replace an earlier copy. The exit SHALL NOT wait for an answer from the user. After a session close, a toast SHALL show the title `Unsaved text recovered`, the file path below it and a button `Show copy`. After a quit or a restart, the next launch SHALL show the same toast once for the copies of that exit; with more than one copy the text below the title SHALL read `N files: ` followed by the paths. `Show copy` SHALL open the recovery folder in the system file manager, for one copy or more, and SHALL NOT open the copy itself. Text the user discarded SHALL NOT get a copy, and one exit SHALL make one copy of each unsaved text, also when the delete of its session is pending. A recovery toast SHALL also count the files of the same toast when it is still showing. Closing a recovery toast without pressing its button SHALL reset its count, so the next one lists only newer files. At launch, copies announced more than 30 days ago SHALL be deleted. When a copy cannot be written outside an exit, the close or delete SHALL still complete, and an error toast SHALL show the title `Could not save a recovery copy`, the file path below it and a button `Copy text` that puts the text on the clipboard. With more than one such file, the text below the title SHALL read `N files: ` followed by the paths, and `Copy text` SHALL copy every listed text, each under a line with its file path. Closing the toast without pressing `Copy text` SHALL NOT drop the text: the app SHALL still try to save it at exit. After the text is on the clipboard, a `Copied` toast SHALL show. Both recovery toasts SHALL stay until the user acts on them or dismisses them, and no other toast SHALL replace them. At exit, a copy that cannot be written SHALL NOT hold the exit or stop the other copies. When a restart does not happen after all, the tabs SHALL keep their text and their notices.

#### Scenario: Quitting with a conflict leaves a copy

- **GIVEN** the tab `foo.ts` holds `A EDITX` in conflict with the disk text `B`
- **WHEN** the user quits the app and opens it again
- **THEN** the file SHALL hold `B`, one recovery copy SHALL hold `A EDITX`, and one toast SHALL show the title `Unsaved text recovered` with the path of `foo.ts`

#### Scenario: Restarting with a failed save leaves a copy

- **GIVEN** `foo.ts` is read-only and its tab holds ` EDITX`
- **WHEN** the app restarts
- **THEN** one recovery copy SHALL hold the text with ` EDITX`

#### Scenario: Closing the session leaves a copy

- **GIVEN** the tab `foo.ts` of session `s1` is in conflict, and `s1` was closed
- **WHEN** the undo time of the close ends
- **THEN** one recovery copy SHALL hold the text of the tab, and the toast SHALL show at once
- **AND** when the user undoes the close in time instead, no copy SHALL exist and the tab SHALL keep its text and its notice

#### Scenario: Quitting during a pending session delete

- **GIVEN** session `s1` was deleted, its undo time has not ended, and its tab `foo.ts` is in conflict
- **WHEN** the user quits the app
- **THEN** exactly one recovery copy SHALL hold the text of the tab, and the next launch SHALL announce it with a toast that names `foo.ts`

#### Scenario: A stuck save does not cost the copy

- **GIVEN** the save of `a.ts` never returns and the tab `b.ts` is in conflict
- **WHEN** the user quits the app
- **THEN** a recovery copy of each tab SHALL exist before the app ends, within 5 seconds

#### Scenario: A recovery copy that fails offers the text

- **GIVEN** the tab `foo.ts` of `s1` is in conflict with the text `A EDITX`, and the recovery folder cannot be written
- **WHEN** `s1` is deleted and its undo time ends
- **THEN** the session SHALL be deleted, an error toast SHALL show the title `Could not save a recovery copy` with the path of `foo.ts`, and `Copy text` SHALL put `A EDITX` on the clipboard

#### Scenario: Recovery toasts are not replaced

- **GIVEN** `s1` has two tabs, `a.ts` with `TA` and `b.ts` with `TB`, whose recovery copies fail, and its delete also reports `Branch deleted`
- **WHEN** the undo time of the delete ends and 10 seconds pass
- **THEN** the error toast SHALL still show with a text that starts `2 files: `, and `Copy text` SHALL put both `TA` and `TB` on the clipboard, each under its file path

#### Scenario: A failed restart keeps the tabs

- **GIVEN** the tab `foo.ts` is in conflict
- **WHEN** the user restarts from Settings and the relaunch fails
- **THEN** the tab SHALL still show its text and its notice

#### Scenario: Show copy opens the folder

- **GIVEN** the toast names one recovered file `page.html`
- **WHEN** the user presses `Show copy`
- **THEN** the system file manager SHALL be asked to open the recovery folder, and nothing SHALL open `page.html`

#### Scenario: An old copy the user never saw is kept

- **GIVEN** two copies that are 40 days old, one announced 5 days ago and one never announced
- **WHEN** the app launches twice
- **THEN** the first launch SHALL keep both and announce the second one, and both SHALL still exist after the second launch
- **AND** a copy announced 31 days ago SHALL be deleted at launch

#### Scenario: No copy without unsaved text

- **GIVEN** the tab `a.ts` is saved and the user discarded the tab `b.ts`
- **WHEN** the user quits the app
- **THEN** no recovery copy SHALL exist

#### Scenario: Saves pending text before the cleanup

- **GIVEN** the user typed ` EDITX` 100 ms ago in a tab of a session whose pull request was merged
- **WHEN** the user cleans the session up, from the Git panel or from the PR viewer
- **THEN** the file SHALL hold ` EDITX` before the worktree is removed

#### Scenario: Leaves one copy of a tab in conflict

- **GIVEN** the tab `foo.ts` of a merged session is in conflict with the text `A EDITX`
- **WHEN** the session is cleaned up
- **THEN** one recovery copy SHALL hold `A EDITX`, and the toast SHALL name `foo.ts`
- **AND** when the cleanup is refused, no copy SHALL exist and the tab SHALL keep its text and its notice

#### Scenario: A copy that fails while Copy text runs stays listed

- **GIVEN** the error toast lists `/p/a.ts`, and the user pressed `Copy text` but the clipboard has not answered
- **WHEN** the copy of `/p/b.ts` fails, and the clipboard then answers
- **THEN** the toast SHALL list only `/p/b.ts`, and `Copy text` SHALL put only the text of `b.ts` on the clipboard

#### Scenario: Closing the recovery toast resets its count

- **GIVEN** the toast lists `/p/a.ts`, and the user presses its close button
- **WHEN** a copy of `/p/b.ts` is then announced
- **THEN** the toast SHALL list only `/p/b.ts`, with no `2 files: ` text

#### Scenario: Closing the failed-copy toast keeps the text for the exit

- **GIVEN** the copy of `/p/a.ts` with the text `TA` failed, the user closed that toast, and then the copy of `/p/b.ts` with `TB` fails
- **WHEN** the user presses `Copy text`, and later quits with the recovery folder writable again
- **THEN** the clipboard SHALL hold `TB` only, and a recovery copy SHALL hold `TA`

### Requirement: A failed save keeps the text

A failed write SHALL leave the previous content of the file whole. When the disk refuses a save, the editor SHALL stay on screen with the user's text, the tab SHALL stay marked unsaved, and a notice above the text SHALL read `Not saved: ` followed by the error. The next change, Ctrl+S or hide SHALL try again. A save that succeeds SHALL remove the notice.

#### Scenario: A failed save keeps the text on screen

- **GIVEN** the file `foo.ts` is read-only on disk
- **WHEN** the user types ` EDITX` and 1 second passes
- **THEN** the editor SHALL show ` EDITX`, the tab SHALL be marked unsaved, and the notice SHALL start with `Not saved: `
- **AND** the file on disk SHALL keep its content and its permissions
- **AND** when the file becomes writable and the user presses Ctrl+S, the file SHALL hold ` EDITX` and the notice SHALL go away

### Requirement: A clean file tab follows the disk

A file tab without unsaved changes SHALL read the file each time it shows. While it shows, it SHALL read the file again when an agent reports an edit of that file, with an absolute path or a path relative to the root of the session whose file the tab shows, and SHALL replace its text when it differs, keeping the cursor line and the scroll position when those lines still exist. Text the user types while that read runs SHALL NOT be replaced, and the disk reference SHALL then stay as it was.

#### Scenario: A visible clean tab shows an agent change

- **GIVEN** the tab `foo.ts` shows `A` without unsaved changes
- **WHEN** an agent writes `B` to the file and the change is reported with the absolute path `/work/proj/foo.ts`, while the tab holds the relative path `foo.ts`
- **THEN** the tab SHALL show `B` and SHALL NOT be marked unsaved

#### Scenario: Typing during a refresh wins

- **GIVEN** the tab `foo.ts` shows `A`, and a refresh that will return `B` is running
- **WHEN** the user types ` EDITX` before it returns
- **THEN** the tab SHALL show `A EDITX`
- **AND** when the tab saves, the file SHALL still hold `B` and the conflict notice SHALL show
