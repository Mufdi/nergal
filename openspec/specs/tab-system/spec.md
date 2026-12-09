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
- **Unsaved confirmation dialog**: closeTabAction blocks closure but no modal dialog shown — tab just stays open.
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
Tabs with unsaved modifications SHALL display a dot indicator replacing the close button icon. Attempting to close a tab with unsaved changes SHALL show a confirmation dialog.

#### Scenario: Plan with edits shows dot
- **WHEN** user modifies a plan in the editor
- **THEN** the plan tab shows a filled dot instead of the × close icon

#### Scenario: Close unsaved tab confirms
- **WHEN** user clicks close on a tab with unsaved changes
- **THEN** a confirmation dialog appears with Save/Discard/Cancel options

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
