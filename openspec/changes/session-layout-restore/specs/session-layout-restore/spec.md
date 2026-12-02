## ADDED Requirements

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
| `panes` | list of `{ session_id: string, size: number }` | left to right; 0 to 16; `size` finite, above 0; unique `session_id` |
| `focused_index` | integer | index into `panes`; `0` when `panes` is empty |
| `tabs` | list of string | TopBar tab order; at most 500 entries |

`save_session_layout` SHALL reject a layout that breaks a rule and SHALL keep the stored row.

#### Scenario: Serialize two panes and three tabs
- **GIVEN** the pane layout holds `[s1, s2]` with sizes `[60, 40]`, `focusedIndex` 1, and the TopBar tabs are `[s1, s2, s3]`
- **WHEN** the layout is serialized
- **THEN** it equals `{ "version": 1, "panes": [{ "session_id": "s1", "size": 60 }, { "session_id": "s2", "size": 40 }], "focused_index": 1, "tabs": ["s1", "s2", "s3"] }`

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
- **WHEN** the frontend calls `save_session_layout` with `panes` `[{ "session_id": "s2", "size": 50 }, { "session_id": "s2", "size": 50 }]`
- **THEN** the command returns an error and the stored `tabs` are still `["s1"]`

### Requirement: Save on change and on close
After the restore has run, every change to the pane layout or the TopBar tabs SHALL schedule a save 500 ms later. A newer change SHALL replace a scheduled save. A save SHALL be skipped when the serialized layout equals the last saved one. Saves SHALL run one after another. Closing the window SHALL finish a scheduled save and a save in flight before the window closes, in parallel with the pending deletes flush.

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

#### Scenario: Close saves a pending change
- **GIVEN** the user resized a pane 100 ms ago and the save is still scheduled
- **WHEN** the user closes the window
- **THEN** `save_session_layout` runs with the new sizes before the window closes

#### Scenario: Close waits for a save in flight
- **GIVEN** a `save_session_layout` call started and has not returned
- **WHEN** the user closes the window
- **THEN** the window closes only after that call returns

### Requirement: Saved widths are the user's widths
The saved pane sizes SHALL change only when the user resizes a pane, opens or closes a pane, or the restore sets them. A size change made by the layout library to respect the minimum pane width SHALL NOT change the saved sizes. The center area SHALL show the saved sizes again when the window has room for them.

#### Scenario: A small window keeps the saved widths
- **GIVEN** the saved layout has panes `[s1 70, s2 30]` and the window is too narrow for a 30 percent pane at the minimum pane width
- **WHEN** the layout is restored and the library shows the panes at `[55, 45]`
- **THEN** `save_session_layout` is not called with `[55, 45]`
- **AND** when the user then reorders a TopBar tab, the save stores sizes `[70, 30]`

#### Scenario: The saved widths come back when the window grows
- **GIVEN** the restored panes `[s1 70, s2 30]` show at `[55, 45]` in a narrow window
- **WHEN** the user maximizes the window
- **THEN** the panes show at `[70, 30]`

#### Scenario: A drag saves its sizes
- **GIVEN** the restore has run and the panes `[s1, s2]` show at `[50, 50]`
- **WHEN** the user drags the separator to `[65, 35]` and releases it
- **THEN** `save_session_layout` is called 500 ms later with sizes `[65, 35]`

### Requirement: Restore after the workspaces load
When `get_workspaces` resolves for the first time in an app run, the app SHALL read the saved layout and restore it. The restore SHALL set the TopBar tabs, the panes in order with their sizes, and the focused pane. It SHALL set the launch mode `continue` for every pane session and the focus zone `terminal` when a pane holds a session. When there is nothing to restore, the restore SHALL change nothing. When the read fails, the app SHALL start as if no layout was saved.

#### Scenario: A full restore
- **GIVEN** the saved layout has panes `[s1 60, s2 40]`, `focused_index` 1, tabs `[s1, s2, s3]`, and all three sessions exist and are idle
- **WHEN** the app starts and the workspaces load
- **THEN** the pane layout holds `[s1, s2]` with sizes `[60, 40]` and `focusedIndex` 1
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

### Requirement: The restore skips gone sessions
The restore SHALL skip a saved session that is missing from the workspaces, has status `completed`, or is pending a worktree delete. It SHALL skip it in the panes and in the tabs. It SHALL keep only the first copy of a session that appears twice. The remaining pane sizes SHALL be scaled to add up to 100. When the focused session is skipped, the nearest remaining pane on its left SHALL get focus, else the first pane. When no pane remains, the layout SHALL be one empty pane.

#### Scenario: A deleted pane session is skipped
- **GIVEN** the saved layout has panes `[s1 30, s2 30, s3 40]`, `focused_index` 2, and `s3` was deleted while the app was closed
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
- **GIVEN** a saved layout with panes `[s1 40, s2 30, s1 30]` and tabs `[s1, s2, s1]`
- **WHEN** the layout is restored
- **THEN** the pane layout holds `[s1, s2]` with sizes about `[57.14, 42.86]`, and the TopBar tabs are `[s1, s2]`

### Requirement: Restored panes start in a queue
The restore SHALL queue the pane sessions: the focused pane first, then the others from left to right. A queued pane SHALL call `start_claude_session` only after the previous queued session has settled. A session SHALL settle when its terminal first shows a non-blank cell, when its start fails at any step, or 8 seconds after `start_claude_session` returns. A session that is not queued SHALL start at once.

#### Scenario: Start order
- **GIVEN** the saved layout has panes `[s1, s2, s3]` and `focused_index` 1
- **WHEN** the layout is restored
- **THEN** `start_claude_session` is called first for `s2`, then for `s1`, then for `s3`

#### Scenario: The next start waits for output
- **GIVEN** the restore queued `[s2, s1]` and `start_claude_session` returned for `s2`
- **WHEN** 3 seconds pass with only blank cells in the terminal of `s2`
- **THEN** `start_claude_session` has not been called for `s1`
- **AND** it is called for `s1` right after the terminal of `s2` shows a non-blank cell

#### Scenario: A silent session times out
- **GIVEN** the restore queued `[s2, s1]` and the terminal of `s2` stays blank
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

### Requirement: A waiting pane shows its state
A pane whose session waits in the queue SHALL show the text `Waiting to resume` instead of a blank terminal. The text SHALL go away when the session gets its turn. A queued session that leaves its pane before its turn SHALL leave the queue and SHALL never start from the queue.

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
