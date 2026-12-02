## MODIFIED Requirements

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


## ADDED Requirements

### Requirement: Plain shell pane
The shortcut `Alt+}` SHALL open a shell pane directly to the right of the focused pane. The shell pane SHALL become the focused pane, and after the open every pane SHALL have the same size, `100 / N` percent for `N` panes. The shell SHALL start in the user's home directory and SHALL use the shell configured as the default shell. The shell pane SHALL NOT be a session: it SHALL have no database row and no TopBar tab. The app SHALL NOT save it in the saved layout and SHALL NOT restore it. Several shell panes MAY exist at once. When the pane capacity has no room for one more pane, the action SHALL add no pane and SHALL show the same info toast as "Open a session in a new pane".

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
