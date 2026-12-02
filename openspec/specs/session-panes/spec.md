# session-panes Specification

## Purpose
TBD - created by archiving change session-panes. Update Purpose after archive.

## Requirements

### Requirement: Pane layout model
The center area SHALL hold a pane layout: an ordered list of panes, left to right, and the index of the focused pane. Each pane SHALL have an id, a session id or none, and a width. The layout SHALL have this shape:

| Field | Type | Rule |
|---|---|---|
| `panes` | list of `Pane` | 1 or more entries, left to right |
| `panes[].id` | string | unique in the layout, never reused while the app runs |
| `panes[].sessionId` | string or `null` | `null` only when the layout has exactly 1 pane |
| `panes[].size` | number | percent of the pane row; the sizes add up to 100 |
| `focusedIndex` | integer | `0 <= focusedIndex < panes.length` |

A session id SHALL appear in at most one pane. Panes SHALL accept sessions from any workspace. At app start the layout SHALL hold one pane with no session, size 100, and `focusedIndex` 0. The ordered session ids, the sizes and `focusedIndex` SHALL describe the layout completely, so a later change can save and restore it.

#### Scenario: Start state
- **WHEN** the app starts
- **THEN** the layout holds 1 pane with `sessionId` `null` and size 100
- **AND** `focusedIndex` is 0

#### Scenario: Panes mix workspaces
- **GIVEN** session `a1` belongs to workspace `A`, session `b1` to workspace `B`, and the layout holds `[a1]`
- **WHEN** `b1` opens in a new pane
- **THEN** the layout holds `[a1, b1]`

### Requirement: The focused pane defines the active session
`activeSessionIdAtom` SHALL return the session id of the focused pane. Every reader of the active session SHALL follow the focused pane: the right panel, the quake overlay, the TopBar, the status bar and the layout preset.

#### Scenario: Reading the active session
- **GIVEN** the layout holds `[s1, s2]` and `focusedIndex` is 1
- **WHEN** a component reads `activeSessionIdAtom`
- **THEN** it reads `s2`

#### Scenario: The right panel mirrors the focused pane
- **GIVEN** the layout holds `[s1, s2]`, pane 1 is focused, and `s2` has a plan in review
- **WHEN** the user focuses pane 2
- **THEN** the right panel shows the session state of `s2`

### Requirement: Activating a session keeps the tab behavior
Writing a session id to `activeSessionIdAtom` SHALL follow these rules:

- When the session is in a pane, that pane SHALL become the focused pane. No pane changes its session.
- When the session is in no pane, it SHALL replace the session of the focused pane. The replaced session SHALL stay an open TopBar tab with a live PTY.
- Writing `null` with 1 pane SHALL clear that pane, and the pane SHALL show the empty state `Select or create a session`.
- Writing `null` with 2 or more panes SHALL change nothing.

This SHALL apply to every path that activates a session: the TopBar tabs, the sidebar, `Ctrl+1..9`, `Ctrl+Tab`, deep links, tracker bind flows and the worktree gate.

#### Scenario: A session in a pane gets focus
- **GIVEN** the layout holds `[s1, s2]` and `focusedIndex` is 0
- **WHEN** `activeSessionIdAtom` is set to `s2`
- **THEN** the layout holds `[s1, s2]` and `focusedIndex` is 1

#### Scenario: A session outside the panes replaces the focused pane
- **GIVEN** the layout holds `[s1, s2]`, `focusedIndex` is 0, and the TopBar tabs are `[s1, s2, s3]`
- **WHEN** `activeSessionIdAtom` is set to `s3`
- **THEN** the layout holds `[s3, s2]` and `focusedIndex` is 0
- **AND** the TopBar tabs still hold `s1`, and no `kill_session_pty` call is made for `s1`

#### Scenario: Null clears a single pane
- **GIVEN** the layout holds `[s1]`
- **WHEN** `activeSessionIdAtom` is set to `null`
- **THEN** the layout holds 1 pane with `sessionId` `null`
- **AND** the pane shows `Select or create a session`

#### Scenario: Null with two panes changes nothing
- **GIVEN** the layout holds `[s1, s2]` and `focusedIndex` is 1
- **WHEN** `activeSessionIdAtom` is set to `null`
- **THEN** the layout holds `[s1, s2]` and `focusedIndex` is 1

### Requirement: Open a session in a new pane
The pane store SHALL provide an action that opens a session in a new pane. The new pane SHALL go directly to the right of the focused pane and SHALL become the focused pane. After the open, every pane SHALL have the same size, `100 / N` percent for `N` panes. When the session is already in a pane, the action SHALL focus that pane and SHALL add no pane. When the layout holds 1 pane with no session, the action SHALL put the session in that pane. When the session has no terminal yet and is not a fresh session, its terminal SHALL start in `continue` mode, so the agent resumes its own conversation. When the pane capacity has no room for one more pane of the minimum width, where the capacity is computed from the width the pane row would have with the right panel closed (the row width plus the open right panel width plus the 8 px handle between them), the action SHALL add no pane and SHALL show an info toast `No room for another pane` with the description `Each pane needs at least 60 columns. Close a pane or widen the window.`

#### Scenario: Open beside the focused pane
- **GIVEN** the layout holds `[s1, s2]`, `focusedIndex` is 0, and the row has room for 3 panes
- **WHEN** `s3` opens in a new pane
- **THEN** the layout holds `[s1, s3, s2]` and `focusedIndex` is 1
- **AND** each pane has size `100 / 3`
- **AND** `activeSessionIdAtom` is `s3`

#### Scenario: Open a session that is already in a pane
- **GIVEN** the layout holds `[s1, s2]` and `focusedIndex` is 0
- **WHEN** `s2` opens in a new pane
- **THEN** the layout holds `[s1, s2]` and `focusedIndex` is 1

#### Scenario: Open into the empty single pane
- **GIVEN** the layout holds 1 pane with `sessionId` `null`
- **WHEN** `s1` opens in a new pane
- **THEN** the layout holds `[s1]` with size 100

#### Scenario: Open an idle session resumes it
- **GIVEN** session `s5` is idle, has no terminal, and is not in the fresh set
- **WHEN** `s5` opens in a new pane
- **THEN** `start_claude_session` is called for `s5` with `resume` `"continue"`

#### Scenario: No room refuses the open
- **GIVEN** the layout holds `[s1, s2]` and the row has room for 2 panes only
- **WHEN** `s3` opens in a new pane
- **THEN** the layout holds `[s1, s2]`
- **AND** an info toast reads `No room for another pane`

### Requirement: Minimum pane width
With 2 or more panes, each pane SHALL be at least as wide as 60 terminal columns plus its frame. The minimum width in pixels SHALL be `60 × cell width + 20`, where 20 px covers the frame border and padding. A row of width `W` SHALL have room for `N` panes when `N × minimum + (N − 1) × 8 <= W`, where 8 px is the width of a resize handle. The px minimum given to each pane SHALL be `min(minimum, floor((W − (N − 1) × 8) / N))`, so the minimums never add up to more than the row. A resize handle drag SHALL stop when a pane reaches its minimum. When the row shrinks below room for its panes, every pane SHALL shrink with the row, no pane SHALL extend past the center panel, and each terminal SHALL fit its smaller pane.

#### Scenario: Room for panes with 8 px cells
- **GIVEN** the cell width is 8 px, so the minimum pane width is 500 px
- **WHEN** the pane row is 1200 px wide
- **THEN** the row has room for 2 panes (1008 px) and no room for 3 panes (1516 px)

#### Scenario: A shrinking row squeezes the panes
- **GIVEN** the minimum pane width is 500 px, three panes fill a 1600 px row, and the right panel is closed
- **WHEN** the user presses `Ctrl+Shift+B` and the row shrinks to 1000 px
- **THEN** each pane is about 328 px wide and no pane extends past the right edge of the row
- **AND** each terminal sends `resize_session_terminal` with the columns that fit its pane

#### Scenario: The open right panel does not reduce the pane capacity
- **GIVEN** the minimum pane width is 500 px, the window is 2046 px wide for the pane row plus the right panel, and the right panel is 830 px wide
- **WHEN** the right panel is open, the pane row is 1200 px wide, and the user presses `leader i` with 2 panes
- **THEN** the capacity is 4, the row width plus the right panel width plus the 8 px handle between them, the same as with the right panel closed
- **AND** a third pane opens

#### Scenario: The no-room toast does not depend on the right panel
- **GIVEN** the layout holds `[s1, s2]`, there is no room for a third pane, and the right panel is open
- **WHEN** the user presses `leader i`
- **THEN** the info toast description reads `Each pane needs at least 60 columns. Close a pane or widen the window.`
- **AND** with the right panel closed it reads the same

#### Scenario: A drag stops at the minimum
- **GIVEN** the minimum pane width is 500 px and two panes are 600 px wide each
- **WHEN** the user drags the handle 200 px to the left
- **THEN** pane 1 stops at 500 px and pane 2 grows to 700 px

### Requirement: Pane widths follow the user
The center area SHALL draw a resize handle between two neighbor panes. A drag SHALL store the new sizes in the pane layout. Opening or closing a pane SHALL reset every pane to the same size.

#### Scenario: A drag stores the sizes
- **GIVEN** the layout holds `[s1, s2]` with sizes `[50, 50]`
- **WHEN** the user drags the handle until pane 1 covers 70 percent
- **THEN** the layout sizes are `[70, 30]`

#### Scenario: Closing a pane resets the sizes
- **GIVEN** the layout holds `[s1, s2, s3]` with sizes `[50, 25, 25]`
- **WHEN** pane 3 closes
- **THEN** the layout sizes are `[50, 50]`

### Requirement: Close a pane without closing its session
The pane store SHALL provide an action that closes a pane by index, and the shortcut `leader u` SHALL close the focused pane. Closing a pane SHALL NOT close its session: the session SHALL stay an open TopBar tab, and its PTY and terminal SHALL stay alive. When the closed pane was focused, the pane on its left SHALL become focused; when it was the first pane, the new first pane SHALL become focused. With 1 pane, closing SHALL change nothing.

#### Scenario: Close the focused middle pane
- **GIVEN** the layout holds `[s1, s2, s3]`, `focusedIndex` is 1, and the TopBar tabs are `[s1, s2, s3]`
- **WHEN** the user presses `leader u`
- **THEN** the layout holds `[s1, s3]` and `focusedIndex` is 0
- **AND** the TopBar tabs are still `[s1, s2, s3]`
- **AND** no `kill_session_pty` call is made

#### Scenario: Close the focused first pane
- **GIVEN** the layout holds `[s1, s2]` and `focusedIndex` is 0
- **WHEN** pane 1 closes
- **THEN** the layout holds `[s2]` and `focusedIndex` is 0

#### Scenario: Close a pane that is not focused
- **GIVEN** the layout holds `[s1, s2, s3]` and `focusedIndex` is 2
- **WHEN** pane 1 closes
- **THEN** the layout holds `[s2, s3]` and `focusedIndex` is 1

#### Scenario: One pane does not close
- **GIVEN** the layout holds `[s1]`
- **WHEN** the user presses `leader u`
- **THEN** the layout holds `[s1]`

### Requirement: A closed or deleted session leaves its pane
When a session leaves the TopBar tabs through a soft close or a delete, it SHALL leave its pane too. With 2 or more panes, its pane SHALL close by the rules of "Close a pane without closing its session", and no other session SHALL move into a pane. With 2 or more panes before the removal, the cleanup after a delete SHALL activate no session, even when the deleted session was in no pane, and its toast SHALL read `Session cleaned up` with the description `Session removed.` plus the existing archive and warning suffixes. With 1 pane, the existing fallback and copy SHALL apply: a soft close shows the rightmost remaining tab, and a delete shows the session it picks today, or the empty state.

Undoing a soft close of a session that was in a pane of a layout with 2 or more panes SHALL restore it this way: when the session is already in a pane, that pane SHALL get focus if it was focused at close time and no pane SHALL be added; when the layout is one empty pane, the session SHALL fill it; otherwise it SHALL reopen in a new pane at its old index, clamped to the current pane count, and SHALL get focus if it was focused at close time.

Undoing a delete with grace of a session that was in a pane of a layout with 2 or more panes SHALL restore it by the same rules, so the session returns to its pane and the session of another pane keeps its pane. The workspace delete undo SHALL restore each of its pane sessions this way.

#### Scenario: Soft close of a pane session
- **GIVEN** the layout holds `[s1, s2]`, `focusedIndex` is 1, and the TopBar tabs are `[s1, s2, s3]`
- **WHEN** the user soft-closes `s2`
- **THEN** the layout holds `[s1]` and `focusedIndex` is 0
- **AND** `activeSessionIdAtom` is `s1`, not `s3`

#### Scenario: Soft close with one pane keeps today's fallback
- **GIVEN** the layout holds `[s1]` and the TopBar tabs are `[s1, s2, s3]`
- **WHEN** the user soft-closes `s1`
- **THEN** the layout holds `[s3]`

#### Scenario: Undo reopens the pane
- **GIVEN** the user soft-closed `s2` from pane 2 of `[s1, s2]` while pane 2 was focused
- **WHEN** the user presses `Ctrl+Shift+T` within 5 seconds
- **THEN** the layout holds `[s1, s2]` and `focusedIndex` is 1

#### Scenario: Undo of a session that is already back in a pane
- **GIVEN** the user soft-closed `s2` from pane 2 of `[s1, s2]` while pane 2 was focused, and then activated `s2` from the sidebar, so the layout is `[s2]`
- **WHEN** the user presses Undo on the toast within 5 seconds
- **THEN** the layout holds `[s2]`, one pane only

#### Scenario: Undo into a single empty pane
- **GIVEN** the user soft-closed `s2` from `[s1, s2]`, then soft-closed `s1` with no other tab, so the layout is one empty pane
- **WHEN** the user presses Undo on the toast of `s2`
- **THEN** the layout holds `[s2]` and no pane holds `null`

#### Scenario: Cleanup with two panes does not switch sessions
- **GIVEN** the layout holds `[s1, s2]`, `focusedIndex` is 0, and the deleted session `s5` is in no pane while its workspace also holds `s4`
- **WHEN** the delete of `s5` finishes its cleanup
- **THEN** the layout holds `[s1, s2]` and `focusedIndex` is 0
- **AND** the toast description starts with `Session removed.`

#### Scenario: Delete of the focused pane session keeps the other pane
- **GIVEN** the layout holds `[s1, s2]` and `focusedIndex` is 1
- **WHEN** the user deletes `s2`
- **THEN** the layout holds `[s1]` and `activeSessionIdAtom` is `s1`

#### Scenario: Undo of a delete restores its pane
- **GIVEN** the layout holds `[s1, s2]`, `focusedIndex` is 1, and the user deleted `s2` with grace, so the layout holds `[s1]`
- **WHEN** the user presses Undo on the toast within the grace window
- **THEN** the layout holds `[s1, s2]` with `s2` at index 1 and focused
- **AND** pane 1 still shows `s1`

#### Scenario: Workspace delete keeps the panes of other workspaces
- **GIVEN** the layout holds `[a1, b1]`, `a1` belongs to workspace `A`, `b1` to workspace `B`, and `focusedIndex` is 0
- **WHEN** the user deletes workspace `A`
- **THEN** the layout holds `[b1]` and `activeSessionIdAtom` is `b1`

#### Scenario: Delete of a pane session
- **GIVEN** the layout holds `[s1, s2]`, `focusedIndex` is 0, and the workspace of `s2` also holds `s4`
- **WHEN** the delete of `s2` finishes its cleanup
- **THEN** the layout holds `[s1]`
- **AND** `s4` is in no pane

### Requirement: Each pane renders and fits its own terminal
Each pane with a session SHALL show the live canvas terminal of that session. Every pane terminal SHALL keep painting its grid updates, focused or not. When a pane changes size, its terminal SHALL fit the new size and SHALL send `resize_session_terminal` with its own session id. A session that leaves a pane SHALL keep its PTY and its terminal. Showing that session again in any pane SHALL reuse the same terminal: no new PTY and no second `terminal_attach`. A pane whose session is waiting for a worktree delete SHALL show the existing delete card instead of the terminal, and the card's Delete button SHALL take keyboard focus only in the focused pane. A pane whose session is `completed` SHALL show no terminal. A terminal that is still spawning SHALL land in the pane that holds its session when the spawn ends, at the size of that pane.

#### Scenario: Each pane gets its own size
- **GIVEN** the layout holds `[s1, s2]` and each pane fits 120 columns
- **WHEN** the user drags the handle so pane 1 fits 150 columns and pane 2 fits 90 columns
- **THEN** `resize_session_terminal` receives `cols = 150` for `s1` and `cols = 90` for `s2`

#### Scenario: A pane that is not focused keeps painting
- **GIVEN** the layout holds `[s1, s2]` and pane 1 is focused
- **WHEN** `s2` receives a grid update that writes `done` on row 3
- **THEN** the canvas of `s2` shows `done` on row 3 without a focus change

#### Scenario: A completed session clears its pane
- **GIVEN** pane 1 of `[s1, s2]` shows `s1`, and session `s6` has status `completed`
- **WHEN** `s6` replaces the session of pane 1
- **THEN** pane 1 shows no terminal, and the container of `s1` is hidden

#### Scenario: A spawn ends at its pane's size
- **GIVEN** `s3` opens in a new pane and its terminal is still spawning when the panes reset to equal sizes
- **WHEN** the spawn ends
- **THEN** `resize_session_terminal` for `s3` receives the columns that fit its final pane width

#### Scenario: The pending-delete button takes focus only in the focused pane
- **GIVEN** the layout holds `[s1, s2]` with pane 1 focused, and `s2` waits for a worktree delete
- **WHEN** the delete card of `s2` appears in pane 2
- **THEN** its Delete button does not take keyboard focus
- **AND** when pane 2 gets focus, the Delete button takes keyboard focus

#### Scenario: Moving a session reuses its terminal
- **GIVEN** `s2` is attached and shown in pane 2 of `[s1, s2]`
- **WHEN** pane 2 closes and `s2` later opens in a new pane
- **THEN** no `start_claude_session` spawns a new PTY for `s2` and `terminal_attach` is not called again for `s2`

### Requirement: Pane focus and halo
A mouse down anywhere inside a pane SHALL make it the focused pane, set the focus zone to `terminal`, and give keyboard focus to its terminal. Keyboard focus that reaches the input of a pane terminal by any path SHALL also make that pane the focused pane. Keys that the app forwards to "the active terminal" (`Tab`, `Shift+Tab` and the `leader .` passthrough) SHALL go to the terminal of the focused pane. When the terminal zone has focus, the focused pane frame SHALL show the focus halo (`border-primary` with the panel glow and pulse settings) and every other pane frame SHALL show `border-border`. When another zone has focus, every pane frame SHALL show `border-border`. Moving focus from one pane to another SHALL report `terminal_focus` false for the old session and true for the new one. A terminal that finishes spawning SHALL take keyboard focus only when its pane is the focused pane at that moment. When the focused pane has no live terminal (spawning, empty or `completed`), no pane terminal SHALL hold keyboard focus, and every pane terminal SHALL report `terminal_focus` false.

#### Scenario: A click focuses a pane
- **GIVEN** the layout holds `[s1, s2]`, pane 1 is focused, and the panel zone has focus
- **WHEN** the user clicks inside pane 2
- **THEN** `focusedIndex` is 1, `focusZoneAtom` is `"terminal"`, and the input of `s2` holds keyboard focus

#### Scenario: A click on the frame padding focuses a pane
- **GIVEN** the layout holds `[s1, s2]`, pane 1 is focused, and the input of `s1` holds keyboard focus
- **WHEN** the user clicks the padding of the frame of pane 2, outside its canvas
- **THEN** `focusedIndex` is 1 and the input of `s2` holds keyboard focus

#### Scenario: A finished spawn does not steal the focus
- **GIVEN** `s3` opened in pane 2 of `[s1, s3]` and is still spawning, and the user then clicked pane 1
- **WHEN** the spawn of `s3` ends
- **THEN** `focusedIndex` is 0 and the input of `s1` still holds keyboard focus

#### Scenario: Keys never reach a pane that is not focused
- **GIVEN** the layout holds `[s1]`, the input of `s1` holds keyboard focus, and `s3` has no terminal yet
- **WHEN** `s3` opens in a new pane and the user types `ls` while `s3` is still spawning
- **THEN** `terminal_input` receives no key for `s1`
- **AND** `terminal_focus` receives `focused = false` for `s1`

#### Scenario: Only the focused pane shows the halo
- **GIVEN** the layout holds `[s1, s2, s3]`, pane 2 is focused, and the terminal zone has focus
- **WHEN** the center area renders
- **THEN** the frame of pane 2 has `border-primary`
- **AND** the frames of panes 1 and 3 have `border-border`

#### Scenario: Tab goes to the focused pane
- **GIVEN** the layout holds `[s1, s2]`, pane 2 is focused, and the terminal zone has focus
- **WHEN** the user presses `Tab`
- **THEN** `terminal_input` receives `Tab` for `s2`

#### Scenario: Focus moves between panes
- **GIVEN** the layout holds `[s1, s2]` and the input of `s1` holds keyboard focus
- **WHEN** the user clicks inside pane 2
- **THEN** `terminal_focus` receives `focused = false` for `s1` and `focused = true` for `s2`

### Requirement: One pane looks and behaves as today
With exactly 1 pane, the center area SHALL render one frame with the same border, padding, radius and halo as before this change, no resize handle, and no TopBar pane marker. In fullscreen (`Ctrl+Enter`) the pane row SHALL fill the window. With 1 pane the fullscreen frame SHALL show no border, as before. With 2 or more panes, fullscreen SHALL show only the focused pane, filling the window with its frame kept; the other panes SHALL stay mounted and keep their terminals alive (no PTY restart, no unmount), and SHALL come back when fullscreen ends. Moving the pane focus during fullscreen SHALL show the newly focused pane.

#### Scenario: Single pane frame
- **GIVEN** the layout holds `[s1]` and the terminal zone has focus
- **WHEN** the center area renders
- **THEN** it renders 1 frame with classes `rounded-lg border-2 border-primary bg-terminal-surface p-2 nergal-panel-focus` and no resize handle

#### Scenario: Fullscreen with two panes
- **GIVEN** the layout holds `[s1, s2]` and pane 2 is focused
- **WHEN** the user presses `Ctrl+Enter`
- **THEN** pane 2 fills the window with `border-primary` and pane 1 is hidden but still mounted, with its terminal and PTY untouched

#### Scenario: Fullscreen follows the pane focus
- **GIVEN** the layout holds `[s1, s2, s3]`, pane 1 is focused and fullscreen is on
- **WHEN** the user moves the focus to pane 3
- **THEN** pane 3 is the only pane shown and panes 1 and 2 stay mounted and hidden

#### Scenario: Leaving fullscreen brings the panes back
- **GIVEN** the layout holds `[s1, s2]` and fullscreen shows only pane 2
- **WHEN** the user presses `Ctrl+Enter` again
- **THEN** both panes are shown side by side again with no terminal restarted

#### Scenario: Ctrl+Tab skips sessions in other panes
- **GIVEN** the TopBar tabs are `[s1, s2, s3, s4]`, the layout holds `[s1, s2]`, and `focusedIndex` is 0
- **WHEN** the user presses `Ctrl+Tab` twice
- **THEN** the layout holds `[s4, s2]` after the second press, with `[s3, s2]` after the first
- **AND** pane 2 keeps `s2` the whole time

#### Scenario: Ctrl+Tab with every tab in a pane
- **GIVEN** the TopBar tabs are `[s1, s2]` and the layout holds `[s1, s2]`
- **WHEN** the user presses `Ctrl+Tab`
- **THEN** the layout holds `[s1, s2]` and `focusedIndex` is unchanged

#### Scenario: Ctrl+number focuses a pane session
- **GIVEN** the target workspace lists `s1`, `s2` and `s3`, and the layout holds `[s1, s2]` with `focusedIndex` 0
- **WHEN** the user presses `Ctrl+2`
- **THEN** `focusedIndex` is 1 and the layout holds `[s1, s2]`

### Requirement: Opening or closing a pane never throws
Opening or closing a pane SHALL NOT raise an error, and the panes SHALL end at equal widths once the pane group has registered the new panel set. The equal layout SHALL be applied only when the panel ids the group knows match the pane ids; while they differ the apply SHALL be skipped and retried when the group registers its panels, never forced.

#### Scenario: Opening a pane before the group knows it
- **GIVEN** the group has registered `[pane-0]` and the layout now holds `[pane-0, pane-1]`
- **WHEN** the equal layout is requested
- **THEN** no error is raised and no layout is applied yet

#### Scenario: Closing a pane before the group drops it
- **GIVEN** the group has registered `[pane-0, pane-1, pane-2]` and the layout now holds `[pane-0, pane-1]`
- **WHEN** the equal layout is requested
- **THEN** no error is raised and no layout is applied yet

#### Scenario: Equal widths once the group knows the panels
- **GIVEN** the group has registered `[pane-0, pane-1, pane-2]` and the layout holds the same ids
- **WHEN** the equal layout is requested
- **THEN** every pane gets `100 / 3` percent
