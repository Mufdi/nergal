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
