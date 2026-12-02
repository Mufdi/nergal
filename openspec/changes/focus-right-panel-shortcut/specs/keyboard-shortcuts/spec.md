## ADDED Requirements

### Requirement: Focus right panel shortcut
The system SHALL provide the rebindable action `focus-panel` ("Focus Right Panel") bound to `Ctrl+{` (`event.code` `Quote`, Ctrl only). The action SHALL act only when the right panel is visible to the user and DOM focus is not already inside it. It SHALL then set `focusZoneAtom` to `"panel"` and move focus to the panel zone's focus target. Otherwise it SHALL change nothing. It SHALL NOT open the panel or change the focused pane.

#### Scenario: Focus the panel from the terminal
- **GIVEN** three panes hold `s1`, `s2` and `s3`, pane 2 is focused, the terminal zone has focus, and the right panel is open
- **WHEN** the user presses `Ctrl+{`
- **THEN** `focusZoneAtom` is `"panel"`, the panel zone's focus target receives DOM focus, and pane 2 stays the focused pane

#### Scenario: Focus the panel from the sidebar
- **GIVEN** the sidebar zone has focus and the right panel is open
- **WHEN** the user presses `Ctrl+{`
- **THEN** `focusZoneAtom` is `"panel"`

#### Scenario: Closed panel is not opened
- **GIVEN** the terminal zone has focus and the right panel is closed
- **WHEN** the user presses `Ctrl+{`
- **THEN** `focusZoneAtom` stays `"terminal"`, no element receives focus, and `expandRightPanelAtom`, `toggleRightPanelAtom` and `activePanelViewAtom` keep their values

#### Scenario: Panel covered by terminal fullscreen
- **GIVEN** the right panel is open, `terminalFullscreenAtom` is true, and the terminal zone has focus
- **WHEN** the user presses `Ctrl+{`
- **THEN** `focusZoneAtom` stays `"terminal"` and no element receives focus

#### Scenario: Panel covered by a Zen or full view
- **GIVEN** the right panel is open and one of `zenModeAtom.open`, `conflictsZenOpenAtom` or a non-null `prZenAtom` holds, and the terminal zone has focus
- **WHEN** the user presses `Ctrl+{`
- **THEN** `focusZoneAtom` stays `"terminal"` and no element receives focus

#### Scenario: Already in the panel zone
- **GIVEN** the right panel is open and DOM focus is inside the panel zone
- **WHEN** the user presses `Ctrl+{`
- **THEN** no element receives focus and no `data-nav-selected` attribute changes

#### Scenario: Focus inside the annotations drawer
- **GIVEN** the right panel is open and DOM focus is inside the plan/spec annotations drawer, which sits outside the panel zone element
- **WHEN** the user presses `Ctrl+{`
- **THEN** no element receives focus and `focusZoneAtom` keeps its value

#### Scenario: Stale panel zone with focus outside every zone
- **GIVEN** the right panel is open, `focusZoneAtom` is `"panel"`, and DOM focus is outside every focus zone
- **WHEN** the user presses `Ctrl+{`
- **THEN** the panel zone's focus target receives DOM focus

#### Scenario: Keymap parses the token
- **WHEN** the keymap parses `ctrl+{`
- **THEN** it yields `ctrl: true`, `shift: false`, `alt: false` and code `Quote`
- **AND** capturing Ctrl plus the Quote key records `ctrl+{`

#### Scenario: Rebind in Settings
- **WHEN** the user rebinds `focus-panel` to `ctrl+shift+j` in Settings, Keymap
- **THEN** `validateCombo` accepts `ctrl+shift+j` for `focus-panel`
- **AND** the resolved registry entry for `focus-panel` has keys `ctrl+shift+j`

#### Scenario: No duplicate binding
- **WHEN** the registry is scanned for equal code and modifier combos
- **THEN** `focus-panel` shares its combo with no other action

## MODIFIED Requirements

### Requirement: Navigation shortcuts
The system SHALL provide: `Ctrl+B` toggle sidebar (`scope: "app"`), `leader Shift+B` toggle sidebar (leader alias — keeps the sidebar reachable from any zone in both ownership modes, since agent mode yields `Ctrl+B` to the PTY in terminal focus), `Ctrl+Shift+B` toggle right panel (global), `Alt+←/→` cycle focus zones (global), `Ctrl+Ñ` focus terminal (default binding; rebindable), `Ctrl+{` focus right panel (`focus-panel`, default binding; rebindable), `Ctrl+}` quake terminal (dual key/code match), `Ctrl+Enter` fullscreen terminal, `Ctrl+,` settings, `leader o` toggle ports popover, `leader h` notification history, and `leader ←` / `leader →` focus the session pane left or right of the focused pane.

`Alt+←/→` SHALL walk the session panes before it leaves the terminal zone. With the terminal zone focused, `Alt+→` SHALL focus the pane to the right of the focused pane, and `Alt+←` the pane to its left. At the last pane, `Alt+→` SHALL move to the next zone. At the first pane, `Alt+←` SHALL move to the previous zone. Entering the terminal zone from another zone SHALL keep the focused pane. With one pane, `Alt+←/→` SHALL cycle the zones exactly as before. `leader ←/→` SHALL work from any zone, SHALL set the zone to `terminal`, and SHALL change nothing at the first or last pane.

#### Scenario: Sidebar via leader in agent mode
- **WHEN** `keyboard_ownership` is `"agent"`, focus is in the terminal, and the user presses `Ctrl+Space` then `Shift+B`
- **THEN** the sidebar toggles (while plain `Ctrl+B` reaches the PTY)

#### Scenario: Toggle sidebar in default mode
- **WHEN** `keyboard_ownership` is `"nergal"` and the user presses `Ctrl+B` from any zone
- **THEN** the sidebar toggles

#### Scenario: Sidebar yields to the agent in agent mode
- **WHEN** `keyboard_ownership` is `"agent"`, focus is in the terminal, and the user presses `Ctrl+B`
- **THEN** the PTY receives `Ctrl+B` (Claude Code background command) and the sidebar does not toggle

#### Scenario: Ports popover via leader
- **WHEN** dev servers are detected and the user presses `Ctrl+Space` then `o`
- **THEN** the ports popover toggles

#### Scenario: Alt+Right walks to the next pane
- **GIVEN** three panes hold sessions `s1`, `s2` and `s3`, pane 1 (`s1`) is focused, and the terminal zone has focus
- **WHEN** the user presses `Alt+→`
- **THEN** pane 2 is the focused pane and `activeSessionIdAtom` is `s2`
- **AND** `focusZoneAtom` stays `"terminal"`

#### Scenario: Alt+Right at the last pane leaves the zone
- **GIVEN** two panes hold `s1` and `s2`, pane 2 is focused, the terminal zone has focus, and the right panel is open
- **WHEN** the user presses `Alt+→`
- **THEN** `focusZoneAtom` is `"panel"` and pane 2 stays the focused pane

#### Scenario: Alt+Left at the first pane leaves the zone
- **GIVEN** two panes hold `s1` and `s2`, pane 1 is focused, and the terminal zone has focus
- **WHEN** the user presses `Alt+←`
- **THEN** `focusZoneAtom` is `"sidebar"` and pane 1 stays the focused pane

#### Scenario: Entering the zone keeps the focused pane
- **GIVEN** two panes hold `s1` and `s2`, pane 2 is focused, and the sidebar zone has focus
- **WHEN** the user presses `Alt+→`
- **THEN** `focusZoneAtom` is `"terminal"` and pane 2 stays the focused pane

#### Scenario: One pane cycles zones as before
- **GIVEN** one pane holds `s1`, the terminal zone has focus, and the right panel is open
- **WHEN** the user presses `Alt+→`
- **THEN** `focusZoneAtom` is `"panel"`

#### Scenario: Leader Right from another zone
- **GIVEN** two panes hold `s1` and `s2`, pane 1 is focused, and the panel zone has focus
- **WHEN** the user presses `Ctrl+Space` then `→`
- **THEN** pane 2 is the focused pane and `focusZoneAtom` is `"terminal"`

#### Scenario: Leader Left at the first pane changes nothing
- **GIVEN** two panes hold `s1` and `s2`, pane 1 is focused, and the terminal zone has focus
- **WHEN** the user presses `Ctrl+Space` then `←`
- **THEN** pane 1 stays the focused pane and `focusZoneAtom` stays `"terminal"`

### Requirement: Keymap editor supports the layer model
Settings → Keymap SHALL group shortcuts by layer (Core / Surfaces / Leader / App-scope), record two-step chords for leader continuations (first the prefix, then the continuation), and display chords as `Ctrl+Space` + key in `Kbd` chips. `LOCKED_SHORTCUT_IDS` SHALL contain `command-palette` and `session-1..9`; `leader` and `focus-terminal` SHALL be rebindable (protected by the declared reservation bans, `focus-panel` SHALL be rebindable too, with helper hints under the leader, focus-terminal and focus-panel rows — the focus-terminal hint explains the physical-key identity: Ñ on Spanish layouts, `;` elsewhere, adapted via the Keyboard API where available; the focus-panel hint names the key two keys right of L: `{` on LatAm layouts, `´` on Spanish (Spain), `'` elsewhere; both physical-key hints are hidden while the row is rebound). Combo validation SHALL allow leader continuations without a Ctrl/Alt modifier (the prefix already isolates them from terminal typing) and SHALL check collisions within the leader namespace separately from the global namespace.

#### Scenario: Recording a leader continuation
- **WHEN** the user records a new binding for "ClickUp panel" and presses `Ctrl+Space` then `u`
- **THEN** the editor captures the chord `leader u` and validates it against other leader continuations only

#### Scenario: Bare-letter global rejected, bare-letter continuation accepted
- **WHEN** the user tries to bind a plain `g` as a global shortcut
- **THEN** validation rejects it (terminal typing interference)
- **WHEN** the user binds plain `g` as a leader continuation
- **THEN** validation accepts it
