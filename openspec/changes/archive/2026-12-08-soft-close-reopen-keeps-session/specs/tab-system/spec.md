## MODIFIED Requirements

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
