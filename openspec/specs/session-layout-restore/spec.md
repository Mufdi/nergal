# session-layout-restore Specification

## Purpose
TBD - created by archiving change session-layout-restore. Update Purpose after archive.

## Requirements

### Requirement: Saved layout storage
The app SHALL store one saved layout in the SQLite table `session_layout`, created by migration `034`:

| Column | Type | Rule |
|---|---|---|
| `id` | `INTEGER PRIMARY KEY` | always 1; `CHECK (id = 1)` |
| `layout` | `TEXT NOT NULL` | the saved layout as JSON |
| `updated_at` | `INTEGER NOT NULL` | Unix seconds of the last save |

`save_session_layout` SHALL replace that row. `get_session_layout` SHALL return the saved layout, or none when the row is missing or its JSON does not parse.

#### Scenario: First start has no saved layout
- **GIVEN** a database migrated to version 34 with no `session_layout` row
- **WHEN** the frontend calls `get_session_layout`
- **THEN** it receives `null`

#### Scenario: A save replaces the row
- **GIVEN** `session_layout` holds a row with `tabs` `["s1"]`
- **WHEN** the frontend calls `save_session_layout` with `tabs` `["s2", "s3"]`
- **THEN** the table holds exactly 1 row and its `tabs` are `["s2", "s3"]`

#### Scenario: A corrupt row reads as no layout
- **GIVEN** the `layout` column holds the text `{not json`
- **WHEN** the frontend calls `get_session_layout`
- **THEN** it receives `null` and the app starts with one empty pane

### Requirement: Saved layout shape
The saved layout SHALL be a JSON object with these fields:

| Field | Type | Rule |
|---|---|---|
| `version` | integer | `1` |
| `panes` | list of string | pane session ids, left to right; 0 to 16; no id twice; no sizes |
| `focused_index` | integer | index into `panes`; `0` when `panes` is empty |
| `tabs` | list of string | TopBar tab order; at most 500 entries |

`save_session_layout` SHALL reject a layout that breaks a rule and SHALL keep the stored row.

#### Scenario: Serialize two panes and three tabs
- **GIVEN** the pane layout holds `[s1, s2]` with sizes `[60, 40]`, `focusedIndex` 1, and the TopBar tabs are `[s1, s2, s3]`
- **WHEN** the layout is serialized
- **THEN** it equals `{ "version": 1, "panes": ["s1", "s2"], "focused_index": 1, "tabs": ["s1", "s2", "s3"] }`

#### Scenario: Serialize a single empty pane
- **GIVEN** the pane layout holds 1 pane with no session and the TopBar tabs are `[s4]`
- **WHEN** the layout is serialized
- **THEN** `panes` is empty, `focused_index` is 0, and `tabs` is `["s4"]`

#### Scenario: An invalid layout is rejected
- **GIVEN** the stored row holds `tabs` `["s1"]`
- **WHEN** the frontend calls `save_session_layout` with `version` 2
- **THEN** the command returns an error and the stored `tabs` are still `["s1"]`

#### Scenario: A duplicate pane session is rejected
- **GIVEN** the stored row holds `tabs` `["s1"]`
- **WHEN** the frontend calls `save_session_layout` with `panes` `["s2", "s2"]`
- **THEN** the command returns an error and the stored `tabs` are still `["s1"]`

### Requirement: Save on change
After the restore has run, every change to the pane layout or the TopBar tabs SHALL schedule a save 500 ms later. A newer change SHALL replace a scheduled save. A save SHALL be skipped when the serialized layout equals the last saved one. Saves SHALL run one after another.

#### Scenario: Two quick changes save once
- **GIVEN** the restore has run
- **WHEN** the user opens a pane and focuses another pane within 200 ms
- **THEN** `save_session_layout` is called once, 500 ms after the second change, with the final layout

#### Scenario: No save before the restore
- **GIVEN** the app started and `get_workspaces` has not resolved yet
- **WHEN** the start layout renders
- **THEN** `save_session_layout` is not called

#### Scenario: An unchanged layout is not saved again
- **GIVEN** the last save stored layout `L`
- **WHEN** a change leaves the serialized layout equal to `L`
- **THEN** `save_session_layout` is not called

### Requirement: Save on window close
Closing the window SHALL finish a scheduled save and a save in flight before the window closes, in parallel with the pending deletes flush. A save SHALL do nothing before the restore has run, also when a window close flushes it.

#### Scenario: Close saves a pending change
- **GIVEN** the user reordered two TopBar tabs 100 ms ago and the save is still scheduled
- **WHEN** the user closes the window
- **THEN** `save_session_layout` runs with the new tab order before the window closes

#### Scenario: Close waits for a save in flight
- **GIVEN** a `save_session_layout` call started and has not returned
- **WHEN** the user closes the window
- **THEN** the window closes only after that call returns

#### Scenario: A close during the restore saves nothing
- **GIVEN** a session delete is pending and `get_session_layout` has not returned
- **WHEN** the user closes the window
- **THEN** `save_session_layout` is not called and the window closes

### Requirement: Restored panes get equal widths
The saved layout SHALL hold no pane sizes. Every restored pane SHALL get the width `100 / N` for `N` restored panes. A pane drag SHALL NOT change the saved layout.

#### Scenario: Three panes restore at equal widths
- **GIVEN** the saved layout has panes `[s1, s2, s3]`, and the user had dragged them to about `[50, 25, 25]` before the last quit
- **WHEN** the layout is restored
- **THEN** each pane has size `100 / 3`

#### Scenario: A drag is not saved
- **GIVEN** the restore has run, the last save stored panes `[s1, s2]`, and the panes show at `[50, 50]`
- **WHEN** the user drags the separator to `[65, 35]`
- **THEN** `save_session_layout` is not called

### Requirement: Restore after the workspaces load
When `get_workspaces` resolves for the first time in an app run, the app SHALL read the saved layout and restore it. The restore SHALL set the TopBar tabs, the panes in order at equal widths, and the focused pane. It SHALL set the launch mode `continue` for every pane session and the focus zone `terminal` when a pane holds a session. When there is nothing to restore, the restore SHALL change nothing. When the read or the restore fails, the app SHALL start as if no layout was saved.

#### Scenario: A full restore
- **GIVEN** the saved layout has panes `[s1, s2]`, `focused_index` 1, tabs `[s1, s2, s3]`, and all three sessions exist and are idle
- **WHEN** the app starts and the workspaces load
- **THEN** the pane layout holds `[s1, s2]` with sizes `[50, 50]` and `focusedIndex` 1
- **AND** the TopBar tabs are `[s1, s2, s3]`
- **AND** the focus zone is `terminal`
- **AND** `start_claude_session` is called for `s1` and `s2` with `resume` `"continue"`, and never for `s3`

#### Scenario: The restore runs once
- **GIVEN** the restore has run
- **WHEN** the sidebar collapses and expands again and `get_workspaces` resolves a second time
- **THEN** the pane layout and the TopBar tabs do not change

#### Scenario: A session opened before the restore wins
- **GIVEN** the user opened session `s7` before `get_session_layout` returned
- **WHEN** the saved layout arrives
- **THEN** the pane layout keeps `[s7]` and the saved layout is not applied
- **AND** `save_session_layout` is called 500 ms later with panes `[s7]`

#### Scenario: First start changes nothing
- **GIVEN** no saved layout
- **WHEN** the app starts and the workspaces load
- **THEN** the pane layout is still the start layout, with pane id `pane-0`
- **AND** the TopBar tabs are empty, the focus zone is `sidebar`, and `save_session_layout` is not called

#### Scenario: A failed read restores nothing
- **GIVEN** `get_session_layout` rejects with an error
- **WHEN** the app starts and the workspaces load
- **THEN** the pane layout is still the start layout, the TopBar tabs are empty, and no error reaches the caller
- **AND** a later change to the tabs is saved

#### Scenario: A restore error restores nothing
- **GIVEN** a saved layout whose restore throws an error while the plan is computed
- **WHEN** the app starts and the workspaces load
- **THEN** the pane layout is still the start layout, the TopBar tabs are empty, no queued start exists, and no error reaches the caller

### Requirement: The restore skips gone sessions
The restore SHALL skip a saved session that is missing from the workspaces, has status `completed`, or is pending a worktree delete. It SHALL skip it in the panes and in the tabs. It SHALL keep only the first copy of a session that appears twice. When the focused session is skipped, the nearest remaining pane on its left SHALL get focus, else the first pane. When no pane remains, the layout SHALL be one empty pane.

#### Scenario: A deleted pane session is skipped
- **GIVEN** the saved layout has panes `[s1, s2, s3]`, `focused_index` 2, and `s3` was deleted while the app was closed
- **WHEN** the layout is restored
- **THEN** the pane layout holds `[s1, s2]` with sizes `[50, 50]` and `focusedIndex` 1

#### Scenario: Completed and pending-delete sessions are skipped
- **GIVEN** the saved tabs are `[s1, s2, s3]`, `s2` has status `completed`, and `s3` is pending a worktree delete
- **WHEN** the layout is restored
- **THEN** the TopBar tabs are `[s1]`

#### Scenario: Nothing left to show
- **GIVEN** the saved layout has panes `[s1]` and tabs `[s1]`, and `s1` was deleted
- **WHEN** the layout is restored
- **THEN** the pane layout holds 1 pane with no session and the TopBar tabs are empty

#### Scenario: A duplicate session is restored once
- **GIVEN** a saved layout with panes `[s1, s2, s1]` and tabs `[s1, s2, s1]`
- **WHEN** the layout is restored
- **THEN** the pane layout holds `[s1, s2]` with sizes `[50, 50]`, and the TopBar tabs are `[s1, s2]`

### Requirement: Restored panes start in a queue
The restore SHALL queue the pane sessions: the focused pane first, then the others from left to right. A queued pane SHALL call `start_claude_session` only after the previous queued session has settled. A session SHALL settle when the agent of that Nergal session sends its first hook event (Claude Code `SessionStart`), when the first `agent:status-update` event of that Nergal session arrives (a resumed Codex session sends no `SessionStart`), when its start fails at any step, or 8 seconds after `start_claude_session` returns, whichever comes first. Terminal output, including the shell prompt and the echoed launch line, SHALL NOT settle a session. A queued session that is dropped while its start is in progress SHALL keep the queue held until that start resolves. A session that is not queued SHALL start at once.

#### Scenario: Start order
- **GIVEN** the saved layout has panes `[s1, s2, s3]` and `focused_index` 1
- **WHEN** the layout is restored
- **THEN** `start_claude_session` is called first for `s2`, then for `s1`, then for `s3`

#### Scenario: The next start waits for the agent
- **GIVEN** the restore queued `[s2, s1]` and `start_claude_session` returned for `s2`
- **WHEN** 3 seconds pass with no hook event for `s2`
- **THEN** `start_claude_session` has not been called for `s1`
- **AND** it is called for `s1` right after the first hook event of `s2` (`session_start`)

#### Scenario: A status update settles a session without hooks
- **GIVEN** the restore queued `[s2, s1]` and `start_claude_session` returned for `s2`
- **WHEN** an `agent:status-update` event with `session_id` `s2` arrives after 2 seconds
- **THEN** `start_claude_session` is called for `s1` right after that event, without waiting for the 8 seconds

#### Scenario: A status update of another session does not settle
- **GIVEN** the restore queued `[s2, s1]` and `start_claude_session` returned for `s2`
- **WHEN** an `agent:status-update` event with `session_id` `s1` arrives
- **THEN** `start_claude_session` has not been called for `s1`

#### Scenario: Terminal output does not settle a session
- **GIVEN** the restore queued `[s2, s1]` and `start_claude_session` returned for `s2`
- **WHEN** the terminal of `s2` shows the shell prompt and the echoed launch line
- **THEN** `start_claude_session` has not been called for `s1`

#### Scenario: A hook event of another session or another type does not settle
- **GIVEN** the restore queued `[s2, s1]` and `start_claude_session` returned for `s2`
- **WHEN** a `session_start` event arrives for `s1`, or a `pre_tool_use` event arrives for `s2`
- **THEN** `start_claude_session` has not been called for `s1`

#### Scenario: A session without hooks times out
- **GIVEN** the restore queued `[s2, s1]` and `s2` sends no hook event
- **WHEN** 8 seconds pass after `start_claude_session` returned for `s2`
- **THEN** `start_claude_session` is called for `s1`

#### Scenario: A failed start does not block the queue
- **GIVEN** the restore queued `[s2, s1]`
- **WHEN** `start_claude_session` for `s2` fails
- **THEN** `start_claude_session` is called for `s1` right away

#### Scenario: A failure before the start does not block the queue
- **GIVEN** the restore queued `[s2, s1]` and `s2` got its turn
- **WHEN** the terminal of `s2` fails to build before `start_claude_session` is called
- **THEN** `start_claude_session` is called for `s1` right away

#### Scenario: A drop after the turn does not start the session
- **GIVEN** the restore queued `[s2, s1]`, `s2` got its turn, and its terminal is still being built
- **WHEN** the user closes the pane of `s2` before `start_claude_session` is called for it
- **THEN** `start_claude_session` is never called for `s2` from this spawn, and it is called for `s1`

#### Scenario: A drop during the start holds the queue
- **GIVEN** the restore queued `[s2, s1]`, `s2` got its turn, and `checkLive` passed so `start_claude_session` is in progress for `s2`
- **WHEN** the user closes the pane of `s2` before `start_claude_session` returns
- **THEN** `start_claude_session` has not been called for `s1`
- **AND** it is called for `s1` once the start of `s2` has resolved

#### Scenario: A stale request for a claimed id keeps the id
- **GIVEN** a spawn of `s1` is waiting for its turn and another caller claims `s1` through `claimNow`
- **WHEN** the waiting spawn resolves with `false` while `s1` is still queued
- **THEN** it stops with no toast and does not drop `s1`, so the claimed `s1` stays in flight and the next id waits

#### Scenario: A session opened by the user skips the queue
- **GIVEN** the restore queued `[s1, s2]`, `s1` is still starting, and tab `s3` is in no pane
- **WHEN** the user opens `s3` beside
- **THEN** `start_claude_session` is called for `s3` before the queue reaches `s2`

### Requirement: A late restored start keeps the user's focus
A restored pane session that starts from the queue SHALL take the keyboard focus only when the focus zone is `terminal` and no dialog is open at that moment.

#### Scenario: A late start does not steal the focus
- **GIVEN** the restore queued `[s2, s1]`, the user focused the pane of `s1`, and then opened the command palette
- **WHEN** `s1` gets its turn and its terminal starts
- **THEN** the keyboard focus stays in the command palette

#### Scenario: A slow restore does not move the zone under an open dialog
- **GIVEN** a saved layout with a pane session and a dialog (`[data-slot="dialog-content"]` or `[role="dialog"]`) opened before `get_session_layout` resolves
- **WHEN** the restore applies the layout
- **THEN** the layout is restored and the focus zone does not change to `terminal`

### Requirement: A restore focuses the focused restored pane
When a restore brings back panes, the focus SHALL end in the terminal of the focused restored pane: the focus zone SHALL be `terminal` and the DOM focus SHALL leave the sidebar. The restore SHALL hold a focus claim for the focused pane session and honor it once, when that session's terminal is ready. The claim SHALL be cancelled by user input (pointer or key) before the terminal is ready, and SHALL be dropped without focusing when a dialog is open at that moment.

#### Scenario: The focused restored pane gets the focus
- **GIVEN** a restore of `[s1, s2]` with `focused_index` 1 and the sidebar holding the focus
- **WHEN** the terminal of `s2` is ready
- **THEN** the focus zone is `terminal` and the keyboard focus is in the terminal of `s2`

#### Scenario: User input cancels the claim
- **GIVEN** a restore holds a focus claim for `s2`
- **WHEN** the user clicks the sidebar or presses a key before the terminal of `s2` is ready
- **THEN** the terminal of `s2` does not take the focus when it becomes ready

#### Scenario: A dialog drops the claim
- **GIVEN** a restore holds a focus claim for `s2` and a dialog is open when the terminal of `s2` is ready
- **WHEN** the terminal becomes ready
- **THEN** the focus zone and the keyboard focus do not change

### Requirement: A waiting pane shows its state
A pane whose session waits in the queue SHALL show the text `Waiting to resume`, with a pulse indicator, instead of a blank terminal. The placeholder SHALL be announced to assistive technology as a polite status (`role="status"`) and SHALL use the terminal foreground color family. The text SHALL go away when the session gets its turn. A queued session that leaves its pane before its turn SHALL leave the queue and SHALL never start from the queue.

#### Scenario: The placeholder while waiting
- **GIVEN** the restore queued `[s2, s1]` and `s2` is still starting
- **WHEN** the center area renders
- **THEN** the pane of `s1` shows `Waiting to resume`

#### Scenario: A closed tab leaves the queue
- **GIVEN** the restore queued `[s2, s1, s3]` and `s2` is still starting
- **WHEN** the user closes the tab of `s1`, and `s2` then settles
- **THEN** `start_claude_session` is called for `s3` next, and never for `s1` while its tab stays closed

#### Scenario: A replaced pane leaves the queue
- **GIVEN** the restore queued `[s2, s1]`, `s2` is still starting, and the user focused the pane of `s1`
- **WHEN** the user clicks session `s4` in the sidebar, which replaces `s1` in that pane, and `s2` then settles
- **THEN** `start_claude_session` is never called for `s1`, and `s1` stays in the TopBar tabs
