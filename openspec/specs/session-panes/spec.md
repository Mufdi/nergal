# session-panes Specification

## Purpose
TBD - created by archiving change session-panes. Update Purpose after archive.

## Requirements

### Requirement: Pane layout model
The center area SHALL hold a pane layout: an ordered list of panes, left to right, and the index of the focused pane. A pane SHALL be a session pane or a shell pane. A session pane SHALL have an id, a session id or none, and a width. A shell pane SHALL have an id, a shell id, no session id and a width. The layout SHALL have this shape:

| Field | Type | Rule |
|---|---|---|
| `panes` | list of `Pane` | 1 or more entries, left to right |
| `panes[].id` | string | unique in the layout, never reused while the app runs |
| `panes[].sessionId` | string or `null` | `null` for a shell pane, and for an empty session pane; an empty session pane exists only when the layout has exactly 1 session pane |
| `panes[].shellId` | string or absent | present only on a shell pane; unique in the layout |
| `panes[].size` | number | percent of the pane row; the sizes add up to 100 |
| `focusedIndex` | integer | `0 <= focusedIndex < panes.length` |
| `lastSessionPaneId` | string or absent | id of the session pane that was focused last |

The layout SHALL always hold at least 1 session pane. A session id SHALL appear in at most one pane. Panes SHALL accept sessions from any workspace. At app start the layout SHALL hold one pane with no session, size 100, and `focusedIndex` 0. The ordered session ids, the sizes and `focusedIndex` SHALL describe the saved layout completely, so a later change can save and restore it. Shell panes SHALL NOT be part of that description.

#### Scenario: Start state
- **WHEN** the app starts
- **THEN** the layout holds 1 pane with `sessionId` `null` and size 100
- **AND** `focusedIndex` is 0

#### Scenario: Panes mix workspaces
- **GIVEN** session `a1` belongs to workspace `A`, session `b1` to workspace `B`, and the layout holds `[a1]`
- **WHEN** `b1` opens in a new pane
- **THEN** the layout holds `[a1, b1]`

#### Scenario: A shell pane is not an empty pane
- **GIVEN** the layout holds `[s1]` and `s1` is focused
- **WHEN** a shell pane with shell id `x1` opens
- **THEN** the layout holds `[s1, shell:x1]`
- **AND** the shell pane has `sessionId` `null` and `shellId` `x1`
- **AND** the shell pane is not counted as a session pane

### Requirement: The focused pane defines the active session
`activeSessionIdAtom` SHALL return the session id of the focused pane. When the focused pane is a shell pane, it SHALL return the session id of the last focused session pane. When that pane no longer exists, it SHALL return the session id of the nearest session pane to the left of the focused pane, else the nearest to the right. Every reader of the active session SHALL follow this value: the right panel, the quake overlay, the TopBar, the status bar and the layout preset.

#### Scenario: Reading the active session
- **GIVEN** the layout holds `[s1, s2]` and `focusedIndex` is 1
- **WHEN** a component reads `activeSessionIdAtom`
- **THEN** it reads `s2`

#### Scenario: The right panel mirrors the focused pane
- **GIVEN** the layout holds `[s1, s2]`, pane 1 is focused, and `s2` has a plan in review
- **WHEN** the user focuses pane 2
- **THEN** the right panel shows the session state of `s2`

#### Scenario: A focused shell pane keeps the last session
- **GIVEN** the layout holds `[s1, s2, shell:x1]` and the user focused pane 2 last among the session panes
- **WHEN** the user focuses the shell pane
- **THEN** `activeSessionIdAtom` is `s2`
- **AND** the right panel still shows the session state of `s2`

#### Scenario: The last session pane is gone
- **GIVEN** the layout holds `[s1, shell:x1, s2]`, the shell pane is focused, and `s2` was the last focused session pane
- **WHEN** the user closes pane 3 with `s2`
- **THEN** `activeSessionIdAtom` is `s1`

### Requirement: Activating a session keeps the tab behavior
Writing a session id to `activeSessionIdAtom` SHALL follow these rules:

- When the session is in a pane, that pane SHALL become the focused pane. No pane changes its session.
- When the session is in no pane, it SHALL replace the session of the focused pane. The replaced session SHALL stay an open TopBar tab with a live PTY. When the focused pane is a shell pane, the session SHALL replace the session of the last focused session pane instead, that pane SHALL become the focused pane, and the shell pane SHALL stay.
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

#### Scenario: A session outside the panes never replaces a shell pane
- **GIVEN** the layout holds `[s1, shell:x1]`, the shell pane is focused, `s1` was the last focused session pane, and the TopBar tabs are `[s1, s3]`
- **WHEN** `activeSessionIdAtom` is set to `s3`
- **THEN** the layout holds `[s3, shell:x1]` and `focusedIndex` is 0
- **AND** the shell pane keeps its `shellId` `x1`

#### Scenario: A session in a pane gets focus from a shell pane
- **GIVEN** the layout holds `[s1, shell:x1, s2]` and the shell pane is focused
- **WHEN** `activeSessionIdAtom` is set to `s2`
- **THEN** `focusedIndex` is 2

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
The pane store SHALL provide an action that opens a session in a new pane. The new pane SHALL go directly to the right of the focused pane and SHALL become the focused pane. After the open, every pane SHALL have the same size, `100 / N` percent for `N` panes. When the session is already in a pane, the action SHALL focus that pane and SHALL add no pane. When the only session pane is empty, the action SHALL put the session in that pane and SHALL focus it, even when shell panes exist. When the session has no terminal yet and is not a fresh session, its terminal SHALL start in `continue` mode, so the agent resumes its own conversation. When the pane capacity has no room for one more pane of the minimum width, where the capacity is computed from the width the pane row would have with the right panel closed (the row width plus the open right panel width plus the 8 px handle between them), the action SHALL add no pane and SHALL show an info toast `No room for another pane` with the description `Each pane needs at least 60 columns. Close a pane or widen the window.`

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
The pane store SHALL provide an action that closes a pane by index, and the shortcut `leader u` SHALL close the focused pane. Closing a pane SHALL NOT close its session: the session SHALL stay an open TopBar tab, and its PTY and terminal SHALL stay alive. When the closed pane was focused, the pane on its left SHALL become focused; when it was the first pane, the new first pane SHALL become focused. With 1 pane, closing SHALL change nothing. The last session pane SHALL NOT close while a shell pane exists, and closing it SHALL change nothing.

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

#### Scenario: The last session pane does not close beside a shell
- **GIVEN** the layout holds `[s1, shell:x1]`
- **WHEN** pane 1 closes
- **THEN** the layout holds `[s1, shell:x1]`

### Requirement: A closed or deleted session leaves its pane
When a session leaves the TopBar tabs through a soft close or a delete, it SHALL leave its pane too. With 2 or more session panes, its pane SHALL close by the rules of "Close a pane without closing its session", and no other session SHALL move into a pane. With 2 or more session panes before the removal, the cleanup after a delete SHALL activate no session, even when the deleted session was in no pane, and its toast SHALL read `Session cleaned up` with the description `Session removed.` plus the existing archive and warning suffixes. With 1 session pane, the existing fallback and copy SHALL apply: a soft close shows the rightmost remaining tab, and a delete shows the session it picks today, or the empty state.

Undoing a soft close of a session that was in a pane of a layout with 2 or more session panes SHALL restore it this way: when the session is already in a pane, that pane SHALL get focus if it was focused at close time and no pane SHALL be added; when the only session pane is empty, the session SHALL fill it; otherwise it SHALL reopen in a new pane at its old index, clamped to the current pane count, and SHALL get focus if it was focused at close time.

Undoing a delete with grace of a session that was in a pane of a layout with 2 or more session panes SHALL restore it by the same rules, so the session returns to its pane and the session of another pane keeps its pane. The workspace delete undo SHALL restore each of its pane sessions this way. Shell panes SHALL NOT count as session panes in these rules. A reopen with `focus` false SHALL leave the focused pane unchanged, so a focused shell pane stays focused and the last focused session pane stays the same.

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

#### Scenario: Cleanup beside a shell acts as with one pane
- **GIVEN** the layout holds `[s1, shell:x1]`, and the workspace of `s1` also holds `s4`
- **WHEN** the delete of `s1` finishes its cleanup
- **THEN** the layout holds `[s4, shell:x1]` and the one-pane toast copy applies

#### Scenario: Undo with a shell focused keeps the last session
- **GIVEN** the layout holds `[s1, shell:x1, s2]`, the shell pane is focused, and `s2` was the last focused session pane
- **WHEN** an undo reopens a soft-closed `s3` at index 0 without focus
- **THEN** `activeSessionIdAtom` is still `s2`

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
With exactly 1 pane, the center area SHALL render one frame with the same border, radius and halo as before this change, no resize handle, and no TopBar pane marker. The frame top padding SHALL be 16px and the other sides 8px, so the pane session label fits on the top border. A single pane that draws its border SHALL show the pane session label. In fullscreen (`Ctrl+Enter`) the pane row SHALL fill the window. With 1 pane the fullscreen frame SHALL show no border and no label, as before. With 2 or more panes, fullscreen SHALL show only the focused pane, filling the window with its frame kept; the other panes SHALL stay mounted and keep their terminals alive (no PTY restart, no unmount), and SHALL come back when fullscreen ends. Moving the pane focus during fullscreen SHALL show the newly focused pane.

#### Scenario: Single pane frame
- **GIVEN** the layout holds `[s1]` and the terminal zone has focus
- **WHEN** the center area renders
- **THEN** it renders 1 frame with classes `rounded-lg border-2 border-primary bg-terminal-surface px-2 pb-2 pt-4 nergal-panel-focus` and no resize handle
- **AND** the pane shows its session label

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

### Requirement: Pane session label
Each pane that draws its frame border SHALL show a label on its top border, centered horizontally. The label SHALL hold the session status dot (`SessionIndicator` size `xs`) and the session name. A pane with no session, or with no border (single pane in fullscreen), SHALL show no label. The label SHALL be a filled tab hanging from the top border: on the accent border its background SHALL be the primary color and its text the primary foreground color; otherwise its background SHALL be the opaque secondary color and its text the foreground color. The status dot SHALL sit on a terminal-surface backdrop so it stays visible on the primary tab in every state. A long name SHALL truncate with an ellipsis and show in full in a tooltip. When the program in a session pane has set a title (`OSC 0` or `OSC 2`; an `OSC 1` icon title takes precedence while set, as wezterm reports it), the label SHALL show that title after the name as secondary text: smaller, muted, separated from the name by a gap. The title SHALL never replace the session name and SHALL NOT show when it is empty or equal to the session name. Control characters and the bidirectional controls U+061C, U+200E, U+200F, U+202A to U+202E and U+2066 to U+2069 SHALL be removed from the title, and its length SHALL be capped at 200 Unicode code points without splitting a surrogate pair. The title SHALL give up width before the name: a name that fits the label SHALL NOT be truncated because of the title, and the title SHALL truncate with an ellipsis first and show in full in its own tooltip. A shell pane SHALL show no program title.

#### Scenario: Label shows on every pane of a split
- **GIVEN** the layout holds `[s1, s2, s3]` with names `api`, `web`, `docs`
- **WHEN** the center area renders
- **THEN** pane 1 shows `api`, pane 2 shows `web`, pane 3 shows `docs`, each centered on its top border

#### Scenario: Label shows on a single pane
- **GIVEN** the layout holds `[s1]`, `s1` is named `api`, and fullscreen is off
- **WHEN** the center area renders
- **THEN** the pane shows the label `api`

#### Scenario: Focus moves the primary label
- **GIVEN** the layout holds `[s1, s2]`, pane 1 is focused, the terminal zone has focus, and the pulse setting is off
- **WHEN** the user moves the focus to pane 2
- **THEN** the label of pane 2 has the primary background with primary foreground text, and the label of pane 1 has the secondary background with foreground text

#### Scenario: Label is muted when another zone has focus
- **GIVEN** the layout holds `[s1, s2]` and the file panel has focus
- **WHEN** the center area renders
- **THEN** both labels have the secondary background with foreground text

#### Scenario: Rename updates the label
- **GIVEN** the layout holds `[s1]` and `s1` is named `api`
- **WHEN** the user renames `s1` to `api-v2`
- **THEN** the label shows `api-v2` without a reload

#### Scenario: Fullscreen single pane hides the label
- **GIVEN** the layout holds `[s1]` and the user presses `Ctrl+Enter`
- **WHEN** the single pane fills the window with no border
- **THEN** the pane shows no label

#### Scenario: Fullscreen with two panes keeps the label
- **GIVEN** the layout holds `[s1, s2]`, pane 2 is focused and fullscreen is on
- **WHEN** pane 2 fills the window with its frame kept
- **THEN** pane 2 shows its label

#### Scenario: Empty pane shows no label
- **GIVEN** the layout holds one pane with no session and fullscreen is off
- **WHEN** the center area renders
- **THEN** the pane shows no label

#### Scenario: Long name truncates
- **GIVEN** a pane narrower than its session name
- **WHEN** the center area renders
- **THEN** the label text ends with an ellipsis inside the pane width, and hovering it shows a tooltip with the full name

#### Scenario: Terminal rows are not hidden
- **GIVEN** a pane with a label
- **WHEN** the frame renders
- **THEN** the frame top padding is 16px and the first terminal row starts below the label box

#### Scenario: Program title shows after the name
- **GIVEN** the layout holds `[s1]`, `s1` is named `api`, and the program set the title `✳ Fix login`
- **WHEN** the center area renders
- **THEN** the label shows `api` followed by the muted text `✳ Fix login`

#### Scenario: Title never replaces the name
- **GIVEN** the layout holds `[s1]`, `s1` is named `api`, and the program set the title `vim`
- **WHEN** the user renames `s1` to `api-v2`
- **THEN** the label shows `api-v2` followed by `vim`

#### Scenario: Empty or equal title is hidden
- **GIVEN** `s1` is named `api`
- **WHEN** the program sets the title `api` or an empty title
- **THEN** the label shows only `api`

#### Scenario: Title is sanitized and capped
- **GIVEN** the program sets a title of `a` + ESC + `[31mb`, then a right-to-left override U+202E, then 300 `x` characters
- **WHEN** the label parts are computed
- **THEN** the control characters and U+202E are removed and the title holds at most 200 code points

#### Scenario: A title of emoji is not split
- **GIVEN** the program sets a title of 150 `😀` characters (each two UTF-16 units)
- **WHEN** the label parts are computed
- **THEN** the title holds 150 whole code points and no lone surrogate

#### Scenario: Icon title wins until cleared
- **GIVEN** the program sets `OSC 1` to `foo` and then `OSC 2` to `bar`
- **WHEN** the label parts are computed from the title the snapshot reports
- **THEN** the title is `foo`; after `OSC 0` sets `bar` it is `bar`

#### Scenario: Shell pane shows no title
- **GIVEN** the layout holds `[s1, shell:x1]` and the shell sets the title `user@host: ~`
- **WHEN** the center area renders the shell pane
- **THEN** its label reads `Shell` and shows no program title

### Requirement: Plain shell pane
The shortcut `Alt+}` SHALL open a shell pane directly to the right of the focused pane. The shell pane SHALL become the focused pane, and after the open every pane SHALL have the same size, `100 / N` percent for `N` panes. A new shell SHALL start in the user's home directory and SHALL use the shell configured as the default shell. When a live shell waits without a pane, the pane SHALL show that shell, with its own process and directory, instead of a new one. The shell pane SHALL NOT be a session: it SHALL have no database row and no TopBar tab. The app SHALL NOT save it in the saved layout. The app SHALL NOT restore it from the saved layout or after a full restart. Several shell panes MAY exist at once. When the pane capacity has no room for one more pane, the action SHALL add no pane and SHALL show the same info toast as "Open a session in a new pane".

#### Scenario: Alt+} opens a shell pane beside the focused pane
- **GIVEN** the layout holds `[s1, s2]`, `focusedIndex` is 0, and the row has room for 3 panes
- **WHEN** the user presses `Alt+}`
- **THEN** the layout holds `[s1, shell:x1, s2]` and `focusedIndex` is 1
- **AND** each pane has size `100 / 3`
- **AND** `spawn_aux_shell` is called with `sessionId` `free`, `shellId` `x1` and `shellCwd` `~`

#### Scenario: The shell pane never saves
- **GIVEN** the layout holds `[s1, shell:x1]` and the TopBar tabs are `[s1]`
- **WHEN** the layout is serialized
- **THEN** the saved layout holds `panes` `["s1"]` and `focused_index` 0

#### Scenario: Several shell panes coexist
- **GIVEN** the layout holds `[s1, shell:x1]` and the row has room for 3 panes
- **WHEN** the user presses `Alt+}` again
- **THEN** the layout holds `[s1, shell:x1, shell:x2]` with two different shell ids

#### Scenario: No room refuses the shell pane
- **GIVEN** the layout holds `[s1, s2]` and the row has room for 2 panes only
- **WHEN** the user presses `Alt+}`
- **THEN** the layout holds `[s1, s2]`
- **AND** an info toast reads `No room for another pane`
- **AND** `spawn_aux_shell` is not called

### Requirement: Open shell pane key match
The shortcut SHALL match only when the Alt key is down and the Control and Meta keys are up, and the typed character is `}`. A `}` typed with AltGr, which reports no Alt key, SHALL NOT match. The action SHALL have the id `open-shell-pane` and SHALL be rebindable like `toggle-quake`.

#### Scenario: Alt+} matches a real Alt key
- **GIVEN** an event with `key` `}`, `altKey` true, `ctrlKey` false and `metaKey` false
- **WHEN** the shortcut matcher runs
- **THEN** it matches

#### Scenario: Alt+Shift+BracketRight matches by code
- **GIVEN** an event with `key` `]`, `code` `BracketRight`, `shiftKey` true, `altKey` true and `ctrlKey` false
- **WHEN** the shortcut matcher runs
- **THEN** it matches

#### Scenario: AltGr typing of } does not match
- **GIVEN** an event with `key` `}`, `altKey` false and `ctrlKey` false
- **WHEN** the shortcut matcher runs
- **THEN** it does not match

#### Scenario: Ctrl+Alt reports of AltGr do not match
- **GIVEN** an event with `key` `}`, `altKey` true and `ctrlKey` true
- **WHEN** the shortcut matcher runs
- **THEN** it does not match

### Requirement: Shell pane lifecycle
Closing a shell pane by any path SHALL kill its shell: the app SHALL call `kill_aux_shell` and SHALL dispose the terminal of the shell pane. When the shell exits, the pane SHALL close by the same rules. The shell pane SHALL take part in pane focus, in `Alt+Left` and `Alt+Right` navigation and in `leader u`. The quake overlay SHALL ignore the exit of a shell pane. A shell pane SHALL close even when it is focused. When the closed shell pane was focused and the terminal zone has focus, the app SHALL give keyboard focus to the terminal of the new focused pane. A shell pane that closes while its shell is still spawning SHALL leave no PTY and no terminal behind: when the spawn ends, the app SHALL call `kill_aux_shell` and dispose the terminal. The layout SHALL keep at least 1 session pane, so closing the last session pane SHALL change nothing while a shell pane exists.

#### Scenario: Leader u closes the focused shell pane and kills its shell
- **GIVEN** the layout holds `[s1, shell:x1]` and the shell pane is focused
- **WHEN** the user presses `leader u`
- **THEN** the layout holds `[s1]` and `focusedIndex` is 0
- **AND** `kill_aux_shell` is called with `sessionId` `free` and `shellId` `x1`

#### Scenario: Exit closes the pane
- **GIVEN** the layout holds `[s1, shell:x1, s2]` and the shell pane is not focused
- **WHEN** the event `shell:exited` arrives with the terminal id `free::x1`
- **THEN** the layout holds `[s1, s2]`
- **AND** `kill_aux_shell` is called with `sessionId` `free` and `shellId` `x1`

#### Scenario: Exit of a focused shell pane focuses its left neighbor
- **GIVEN** the layout holds `[s1, s2, shell:x1]` and the shell pane is focused
- **WHEN** the event `shell:exited` arrives with the terminal id `free::x1`
- **THEN** the layout holds `[s1, s2]` and `focusedIndex` is 1

#### Scenario: Quake ignores a shell pane exit
- **GIVEN** the layout holds `[s1, shell:x1]`
- **WHEN** the event `shell:exited` arrives with the terminal id `free::x1`
- **THEN** the quake shell store for the session `free` stays absent
- **AND** no quake shell definition is saved

#### Scenario: Alt+Arrow walks through shell panes
- **GIVEN** the layout holds `[s1, shell:x1, s2]`, pane 1 is focused and the terminal zone has focus
- **WHEN** the user presses `Alt+Right` twice
- **THEN** `focusedIndex` is 1 after the first press and 2 after the second

#### Scenario: A close during the spawn leaves no PTY
- **GIVEN** a shell pane `x1` was closed before its spawn ended
- **WHEN** the spawn ends
- **THEN** `kill_aux_shell` is called with `sessionId` `free` and `shellId` `x1`

#### Scenario: The last session pane does not close
- **GIVEN** the layout holds `[s1, shell:x1]` and pane 1 is focused
- **WHEN** the user presses `leader u`
- **THEN** the layout holds `[s1, shell:x1]`

### Requirement: Shell panes never receive sessions
A shell pane SHALL NOT receive a session from any activation path and SHALL NOT be a `Ctrl+Tab` target. `Ctrl+Tab` with a shell pane focused SHALL cycle from the last focused session pane and SHALL show the next free tab in that pane. A shell pane SHALL add no TopBar pane marker. When the layout holds fewer than 2 session panes, no TopBar tab SHALL show a pane marker.

#### Scenario: Ctrl+Tab from a shell pane cycles the last session pane
- **GIVEN** the TopBar tabs are `[s1, s2, s3]`, the layout holds `[s1, shell:x1]`, and the shell pane is focused
- **WHEN** the user presses `Ctrl+Tab`
- **THEN** the layout holds `[s2, shell:x1]` and `focusedIndex` is 0

#### Scenario: No TopBar marker with one session pane
- **GIVEN** the layout holds `[s1, shell:x1]`
- **WHEN** the TopBar computes the marker of tab `s1`
- **THEN** the marker is `null`

#### Scenario: TopBar markers count session panes only
- **GIVEN** the layout holds `[s1, shell:x1, s2]` and the shell pane is focused
- **WHEN** the TopBar computes the markers of `s1` and `s2`
- **THEN** both markers are `other`

#### Scenario: activateSession keeps the shell panes
- **GIVEN** the layout holds `[s1, shell:x1, s2]` and the shell pane is focused
- **WHEN** a session is activated, whether it is in a pane, in no pane, or `null`
- **THEN** the layout still holds the shell pane with `shellId` `x1`

### Requirement: Close shortcuts close a focused shell pane
The actions that close the active session (`leader w` and `Ctrl+W` outside the panel zone) SHALL close the focused shell pane and kill its shell, while a shell pane is focused and the terminal zone has focus. In other zones they SHALL keep closing the active session.

#### Scenario: Leader w closes a focused shell pane
- **GIVEN** the layout holds `[s1, shell:x1]` and the shell pane is focused
- **WHEN** the user presses `leader w`
- **THEN** the layout holds `[s1]` and `kill_aux_shell` is called with `sessionId` `free` and `shellId` `x1`
- **AND** no soft close starts for `s1`

#### Scenario: Ctrl+W in the sidebar zone keeps closing the session
- **GIVEN** the layout holds `[s1, shell:x1]`, the shell pane is focused and the sidebar zone has focus
- **WHEN** the user presses `Ctrl+W`
- **THEN** a soft close starts for `s1` and the layout still holds the shell pane

#### Scenario: Ctrl+W closes a focused shell pane
- **GIVEN** the layout holds `[s1, shell:x1]`, the shell pane is focused and the terminal zone has focus
- **WHEN** the user presses `Ctrl+W`
- **THEN** the layout holds `[s1]` and no soft close starts for `s1`

#### Scenario: Ctrl+W closes a focused shell pane under keyboard ownership agent
- **GIVEN** `keyboard_ownership` is `agent`, the layout holds `[s1, shell:x1]`, the shell pane is focused and the terminal zone has focus
- **WHEN** the user presses `Ctrl+W`
- **THEN** the key is not yielded to the PTY, the layout holds `[s1]` and no soft close starts for `s1`

### Requirement: Session removal beside a shell pane
When a removal leaves no session pane while a shell pane survives, the first removed session pane SHALL stay as an empty pane. That pane SHALL be focused when the focused pane was a removed pane. Without a surviving shell pane, the existing removal rules apply. A session SHALL open or reopen into that empty pane.

#### Scenario: Deleting the only session leaves an empty session pane
- **GIVEN** the layout holds `[s1, shell:x1]`
- **WHEN** `s1` leaves the layout because the user deletes it
- **THEN** the layout holds `[empty, shell:x1]` with the first pane `sessionId` `null`

#### Scenario: Undo of a close fills the empty session pane
- **GIVEN** the layout holds `[empty, shell:x1]` and the shell pane is focused
- **WHEN** `s1` is reopened at index 0 with `focus` false
- **THEN** the layout holds `[s1, shell:x1]` and `focusedIndex` is 1

#### Scenario: Reopen with focus fills and focuses the empty session pane
- **GIVEN** the layout holds `[empty, shell:x1]` and the shell pane is focused
- **WHEN** `s1` is reopened at index 0 with `focus` true
- **THEN** the layout holds `[s1, shell:x1]` and `focusedIndex` is 0

#### Scenario: A session opens into the empty session pane beside a shell
- **GIVEN** the layout holds `[empty, shell:x1]`
- **WHEN** `s2` opens in a new pane
- **THEN** the layout holds `[s2, shell:x1]` and `focusedIndex` is 0

### Requirement: The start state ignores shell panes
The start-state check SHALL ignore shell panes, so `[empty, shell:x1]` with no tabs is the start state. A shell pane opened before the layout restore SHALL survive the restore: the restored layout SHALL keep the shell panes after the restored session panes, and the saved layout SHALL NOT be replaced.

#### Scenario: A start state with a shell pane
- **GIVEN** the layout holds `[empty, shell:x1]` and the TopBar tabs are empty
- **WHEN** the start-state check runs
- **THEN** it is true

#### Scenario: A shell opened before the restore survives it
- **GIVEN** the layout holds `[empty, shell:x1]`, the TopBar tabs are empty, and the saved layout holds `["s1", "s2"]`
- **WHEN** the restore runs
- **THEN** the layout holds `[s1, s2, shell:x1]`
- **AND** `kill_aux_shell` is not called

### Requirement: The shell pane label
A shell pane SHALL show the label `Shell` and no status dot, once the pane legend of FRI-643 exists.

#### Scenario: The label of a shell pane
- **GIVEN** the pane legend of FRI-643 exists and the layout holds `[s1, shell:x1]`
- **WHEN** the center area renders the shell pane
- **THEN** its label reads `Shell` and no status dot shows

### Requirement: The top bar opens a shell pane
While a session is active, the top bar SHALL show a "Shell pane" button next to the quake terminal button. A click SHALL run the same action as `Alt+}`: it SHALL open a shell pane to the right of the focused pane, or show the capacity toast when no pane fits. Its tooltip SHALL read `Shell Pane (Alt+})`.

#### Scenario: The top bar shell button opens a shell pane
- **GIVEN** one session pane, focused, with room for a second pane
- **WHEN** the user clicks the "Shell pane" button of the top bar
- **THEN** the layout SHALL hold two panes, the session pane at index 0 and a shell pane at index 1
- **AND** the shell pane SHALL be the focused pane

### Requirement: Live shells come back after an interface reload
After the interface loads and the layout restore ends, the app SHALL give a shell pane to each live shell that has none. The panes SHALL follow the creation order of the shells, after the existing panes, at equal widths. The focused pane SHALL NOT change. The app SHALL NOT exceed the pane capacity. The capacity SHALL come from the configured terminal font size. The shells that do not fit SHALL keep running and SHALL wait without a pane. This rule does not use the saved layout.

#### Scenario: A reload gives each live shell a pane
- **GIVEN** the layout holds `[s1]`, the live shells are `x1` then `x2`, and the row has room for 3 panes
- **WHEN** the shells are reattached
- **THEN** the layout holds `[s1, shell:x1, shell:x2]`, each of size `100 / 3`, and `focusedIndex` is 0
- **AND** no shell is killed

#### Scenario: Shells come back with no saved session pane
- **GIVEN** the layout is the start layout `[empty]`, the live shell is `x1`, and the row has room for 2 panes
- **WHEN** the shells are reattached
- **THEN** the layout holds `[empty, shell:x1]` and `focusedIndex` is 0

#### Scenario: Shells that do not fit wait
- **GIVEN** the layout holds `[s1]`, the live shells are `x1`, `x2`, `x3`, and the row has room for 2 panes
- **WHEN** the shells are reattached
- **THEN** the layout holds `[s1, shell:x1]`, and `x2` and `x3` wait in that order
- **AND** no shell is killed

#### Scenario: A shell already in a pane is not added twice
- **GIVEN** the layout holds `[s1, shell:x1]` and the live shell is `x1`
- **WHEN** the shells are reattached
- **THEN** the layout holds `[s1, shell:x1]` and no shell waits

#### Scenario: A late config sets the capacity
- **GIVEN** the layout holds `[s1]`, the live shells are `x1`, `x2`, and the config is not loaded yet
- **WHEN** the config loads 200 ms later with a font size that leaves room for 2 panes
- **THEN** the layout holds `[s1, shell:x1]` and `x2` waits

#### Scenario: The reattach waits for the restore
- **GIVEN** the saved layout holds `["s1"]`, its read is pending, and the live shell is `x1`
- **WHEN** the restore is requested twice, the reattach follows the second request, and the read then ends
- **THEN** the layout holds `[s1, shell:x1]`

#### Scenario: A restart restores no shell
- **GIVEN** a full app restart, so no shell is live, and the layout holds `[s1]`
- **WHEN** the shells are reattached
- **THEN** the layout holds `[s1]`, no shell waits and no notice shows

### Requirement: Open shell pane returns to a waiting shell first
While a shell waits without a pane, Open Shell Pane SHALL show the oldest waiting shell instead of a new shell. A waiting shell whose process ends SHALL be killed and SHALL stop waiting.

#### Scenario: Alt+} shows the oldest waiting shell
- **GIVEN** `x2` and `x3` wait, the layout holds `[s1]`, and the row has room for 2 panes
- **WHEN** the user presses `Alt+}`
- **THEN** the layout holds `[s1, shell:x2]` and only `x3` waits

#### Scenario: No room keeps the shell waiting
- **GIVEN** `x2` waits, the layout holds `[s1, shell:x1]`, and the row has room for 2 panes
- **WHEN** the user presses `Alt+}`
- **THEN** the layout does not change, `x2` still waits, and the toast `No room for another pane` shows

#### Scenario: A waiting shell that exits is killed
- **GIVEN** `x2` and `x3` wait
- **WHEN** the event `shell:exited` arrives with the terminal id `free::x2`
- **THEN** only `x3` waits
- **AND** `kill_aux_shell` is called with `sessionId` `free` and `shellId` `x2`

### Requirement: A crash reload is announced once
After a reload that a web process crash caused, the app SHALL show one notice with the title `The interface reloaded after a failure`. The notice SHALL stay until the user closes it. When shells wait, its description SHALL count them, and SHALL follow the count while the notice is open. A normal start and a manual reload SHALL show no notice. The Back and Forward buttons of the mouse SHALL NOT load the interface again.

#### Scenario: A crash reload shows the notice
- **GIVEN** the interface address ends in `?nergal-reload=crash` and no shell is live
- **WHEN** the shells are reattached
- **THEN** one toast shows that title, with no description and no time limit
- **AND** the interface address has no query afterwards

#### Scenario: The notice counts two waiting shells
- **GIVEN** a crash reload, the layout holds `[s1]`, the live shells are `x1`, `x2`, `x3`, and the row has room for 2 panes
- **WHEN** the shells are reattached
- **THEN** the description is `2 shells are still running without a pane. Close a pane or widen the window, then use Open Shell Pane.`

#### Scenario: The notice counts one waiting shell
- **GIVEN** a crash reload, the layout holds `[s1]`, the live shells are `x1`, `x2`, and the row has room for 2 panes
- **WHEN** the shells are reattached
- **THEN** the description is `1 shell is still running without a pane. Close a pane or widen the window, then use Open Shell Pane.`

#### Scenario: The notice follows the waiting shells
- **GIVEN** the open notice counts 1 waiting shell
- **WHEN** that shell gets a pane
- **THEN** the same notice has no description, and the notification history holds one entry for it

#### Scenario: The mouse Back button never leaves the interface
- **GIVEN** the interface reloaded after a crash
- **WHEN** the user presses the Back button or the Forward button of the mouse
- **THEN** the interface does not load again

#### Scenario: A load without a crash shows no notice
- **GIVEN** the interface address has no query
- **WHEN** the shells are reattached
- **THEN** no toast shows

#### Scenario: The notice shows once
- **GIVEN** a crash reload whose notice showed
- **WHEN** the shells are reattached a second time in the same interface load
- **THEN** the number of toasts stays 1

#### Scenario: Each crash marks the address once
- **GIVEN** the addresses `tauri://localhost/` and `tauri://localhost/?nergal-reload=crash`
- **WHEN** the web process of the main window crashes
- **THEN** the interface loads `tauri://localhost/?nergal-reload=crash` in both cases

### Requirement: A shell whose process ended never comes back
A list of live shells SHALL NOT report a shell whose process ended. That list request SHALL retire the ended shell, so its id can start a new process. A shell that is still starting SHALL count as live. The end of output of a replaced terminal SHALL NOT report the exit of its replacement.

#### Scenario: The live list drops an ended shell
- **GIVEN** the free shell `x1` runs `sleep 30` and the process of the free shell `x2` ended
- **WHEN** the live free shells are listed
- **THEN** the list is `["free::x1"]` and no terminal stays registered for `free::x2`

#### Scenario: A starting shell is left alone
- **GIVEN** the free shell `x3` has a reserved id `pty-free::x3-1` and no terminal yet
- **WHEN** the live free shells are listed
- **THEN** the list is `["free::x3"]` and the id stays reserved as `pty-free::x3-1`

#### Scenario: Only the current terminal reports an exit
- **GIVEN** the registered terminal of `s1::env-0` is `pty-b`
- **WHEN** the output of `pty-a` ends, and then the output of `pty-b` ends
- **THEN** `pty-a` reports no exit and `pty-b` reports one
