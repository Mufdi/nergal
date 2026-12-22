## ADDED Requirements

### Requirement: Bell glow on an inactive session row
A bell alert from a terminal SHALL make the sidebar row of the owning session glow (the owner of `S1::x1` is `S1`; a free shell has no owner and no glow) for 10 seconds when that session is not the active session. The glow SHALL reuse the row glow markup of the conversation blink and SHALL use the neutral session color. A bell for the active session SHALL change nothing. A new bell during the glow SHALL restart the 10 seconds. Activating the session SHALL clear the glow at once. The glow SHALL NOT change the indicator state and SHALL NOT set attention. Under reduced motion the glow SHALL be static.

#### Scenario: Bell in a background session
- **GIVEN** session `A` is active and session `B` is not
- **WHEN** a bell signal arrives for `B`
- **THEN** the row of `B` SHALL show the glow
- **AND** the glow SHALL be gone 10 seconds later

#### Scenario: Bell in the active session
- **GIVEN** session `A` is active
- **WHEN** a bell signal arrives for `A`
- **THEN** no glow SHALL show on any row

#### Scenario: Second bell restarts the timer
- **GIVEN** a bell for `B` arrived 6 seconds ago
- **WHEN** another bell for `B` arrives
- **THEN** the glow SHALL last until 10 seconds after the second bell

#### Scenario: Activating the session clears the glow
- **GIVEN** the row of `B` glows from a bell
- **WHEN** the user activates `B`
- **THEN** the glow SHALL be gone

#### Scenario: Bell in an auxiliary shell
- **GIVEN** session `A` is active and session `B` has an auxiliary shell `B::x1`
- **WHEN** a bell alert arrives for terminal `B::x1`
- **THEN** the row of `B` SHALL show the glow

#### Scenario: Bell in a free shell
- **WHEN** a bell alert arrives for terminal `free::x9`
- **THEN** no glow SHALL show on any row

#### Scenario: Bell does not set attention
- **WHEN** a bell signal arrives for background session `B` with no other attention source
- **THEN** the indicator of `B` SHALL keep the state its hooks and root status give
- **AND** `B` SHALL carry no pending tint

### Requirement: Terminal progress bar
Progress SHALL be kept per terminal key under its owning session (`free::<shell>` terminals under the key `free`). The pane header of an agent pane or a free shell pane SHALL show a thin progress bar for that terminal's own progress only. The tab of an auxiliary shell in the quake tab strip SHALL show the bar for that shell's terminal key `<session>::<shell>`. A bar SHALL never show another terminal's progress. The sidebar row of a session SHALL show the progress of its agent terminal, or when it has none the most recently updated progress of its auxiliary shells. The bar SHALL be 2 px high. A normal state SHALL fill the percent of the width in the primary color. An error state SHALL use the destructive color and the stored percent. A paused state SHALL use the yellow warning color and the stored percent. An indeterminate state SHALL show a moving stripe animated with CSS keyframes. The bar SHALL carry `role="progressbar"` with `aria-valuenow` for determinate states. A progress state SHALL clear on a removal alert for that terminal or 15 seconds after the last progress alert for that terminal; the 5-second heartbeat of an unchanged state restarts the 15 seconds. Closing a session SHALL clear its progress and stop its timers.

#### Scenario: Normal bar
- **GIVEN** a progress alert `normal`, percent 40, for terminal `S1`
- **THEN** the row of `S1` and the pane header of terminal `S1` SHALL show a bar filled to 40 percent with `aria-valuenow` 40

#### Scenario: Auxiliary shell progress stays on its own quake tab
- **GIVEN** a progress alert `normal`, percent 70, for terminal `S1::x1` and none for `S1`
- **THEN** the quake tab of shell `x1` SHALL show the bar at 70 percent
- **AND** the row of `S1` SHALL show the same bar
- **AND** the pane header of `S1` and the tab of shell `x2` SHALL show no bar

#### Scenario: Free shell progress has no row
- **GIVEN** a progress alert for terminal `free::x9`
- **THEN** the pane header of `free::x9` SHALL show the bar
- **AND** no sidebar row SHALL show a bar

#### Scenario: Error and paused colors
- **WHEN** the state is `error` with percent 60
- **THEN** the bar SHALL be 60 percent wide in the destructive color
- **AND** with state `paused` the bar SHALL use the warning color

#### Scenario: Indeterminate stripe
- **WHEN** the state is `indeterminate`
- **THEN** the bar SHALL show the moving stripe and carry no `aria-valuenow`

#### Scenario: Removal clears the bar
- **GIVEN** the state is normal with percent 80
- **WHEN** a removal alert arrives
- **THEN** no bar SHALL show

#### Scenario: Silence clears the bar after 15 seconds
- **GIVEN** the last progress alert for terminal `S1` arrived at 10:00:00
- **WHEN** no alert arrives until 10:00:15
- **THEN** the bar SHALL be cleared at 10:00:15

#### Scenario: A heartbeat keeps a steady bar alive
- **GIVEN** a program stays at 99 percent and repeats the sequence, so heartbeat alerts arrive at 10:00:00, 10:00:05 and 10:00:10
- **THEN** the bar SHALL still show at 10:00:20 and clear at 10:00:25

#### Scenario: A removal from another terminal or an older pty does not clear the state
- **GIVEN** terminal `S1` set a normal state
- **WHEN** a removal alert arrives for terminal `S1::x1`
- **THEN** the state of `S1` SHALL stay

#### Scenario: A removal from a replaced pty is ignored
- **GIVEN** the agent of `S1` was restarted: pty `P2` set a normal state for terminal `S1`
- **WHEN** the removal alert of the old pty `P1` for terminal `S1` arrives late
- **THEN** the state of `S1` SHALL stay

#### Scenario: Late alerts after the session closed
- **GIVEN** session `S1` was pruned
- **WHEN** a removal alert, a progress update and a bell alert for `S1` arrive
- **THEN** no entry for `S1` SHALL exist in the progress or bell state

#### Scenario: Late alerts after a tab close
- **GIVEN** session `S1` was closed with its tab, `finalizeSessionCloseAction` ran, and `S1` is still in the workspace list
- **WHEN** a progress update and a bell alert for `S1` arrive late from its killed PTY
- **THEN** no entry for `S1` SHALL exist in the progress or bell state

#### Scenario: The first alert of a live session creates its entry
- **GIVEN** session `S1` is live and has no progress or bell state
- **WHEN** `ESC ] 9 ; 4 ; 1 ; 40 BEL` and a bell arrive for `S1`
- **THEN** the progress state of `S1` SHALL hold 40 percent and the bell state of `S1` SHALL hold an expiry when `S1` is not the active session

#### Scenario: A removal never creates an entry
- **GIVEN** session `S1` is live and has no progress state
- **WHEN** a removal alert for `S1` arrives
- **THEN** no entry for `S1` SHALL exist in the progress state

#### Scenario: A resumed session accepts alerts again
- **GIVEN** session `S1` was pruned and then resumed in a new terminal
- **WHEN** a bell alert for `S1` arrives
- **THEN** the bell state SHALL be created

#### Scenario: Closing the session clears progress and timers
- **GIVEN** terminals `S1` and `S1::x1` have progress states with running timers
- **WHEN** session `S1` is pruned
- **THEN** both states SHALL be gone and no timer SHALL fire later
