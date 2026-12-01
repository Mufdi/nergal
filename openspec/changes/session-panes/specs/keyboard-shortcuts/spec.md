## MODIFIED Requirements

### Requirement: Navigation shortcuts
The system SHALL provide: `Ctrl+B` toggle sidebar (`scope: "app"`), `leader Shift+B` toggle sidebar (leader alias — keeps the sidebar reachable from any zone in both ownership modes, since agent mode yields `Ctrl+B` to the PTY in terminal focus), `Ctrl+Shift+B` toggle right panel (global), `Alt+←/→` cycle focus zones (global), `Ctrl+Ñ` focus terminal (default binding; rebindable), `Ctrl+}` quake terminal (dual key/code match), `Ctrl+Enter` fullscreen terminal, `Ctrl+,` settings, `leader o` toggle ports popover, and `leader h` notification history.

`Alt+←/→` SHALL walk the session panes before it leaves the terminal zone. With the terminal zone focused, `Alt+→` SHALL focus the pane to the right of the focused pane, and `Alt+←` the pane to its left. At the last pane, `Alt+→` SHALL move to the next zone. At the first pane, `Alt+←` SHALL move to the previous zone. Entering the terminal zone from another zone SHALL keep the focused pane. With one pane, `Alt+←/→` SHALL cycle the zones exactly as before.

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
- **GIVEN** one pane holds `s1` and the terminal zone has focus
- **WHEN** the user presses `Alt+→` with the right panel open
- **THEN** `focusZoneAtom` is `"panel"`

