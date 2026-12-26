## MODIFIED Requirements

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

## ADDED Requirements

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
