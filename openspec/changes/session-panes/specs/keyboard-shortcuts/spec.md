## MODIFIED Requirements

### Requirement: Navigation shortcuts
The system SHALL provide: `Ctrl+B` toggle sidebar (`scope: "app"`), `leader Shift+B` toggle sidebar (leader alias — keeps the sidebar reachable from any zone in both ownership modes, since agent mode yields `Ctrl+B` to the PTY in terminal focus), `Ctrl+Shift+B` toggle right panel (global), `Alt+←/→` cycle focus zones (global), `Ctrl+Ñ` focus terminal (default binding; rebindable), `Ctrl+}` quake terminal (dual key/code match), `Ctrl+Enter` fullscreen terminal, `Ctrl+,` settings, `leader o` toggle ports popover, `leader h` notification history, and `leader ←` / `leader →` focus the session pane left or right of the focused pane.

`Alt+←/→` SHALL keep cycling the focus zones and SHALL NOT move between session panes, so their behavior does not depend on the pane count. Entering the terminal zone SHALL keep the focused pane.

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

#### Scenario: Leader Right focuses the next pane
- **GIVEN** three panes hold sessions `s1`, `s2` and `s3`, pane 1 (`s1`) is focused, and the terminal zone has focus
- **WHEN** the user presses `Ctrl+Space` then `→`
- **THEN** pane 2 is the focused pane and `activeSessionIdAtom` is `s2`
- **AND** `focusZoneAtom` stays `"terminal"`

#### Scenario: Leader Left at the first pane changes nothing
- **GIVEN** two panes hold `s1` and `s2`, pane 1 is focused, and the terminal zone has focus
- **WHEN** the user presses `Ctrl+Space` then `←`
- **THEN** pane 1 stays the focused pane and `focusZoneAtom` stays `"terminal"`

#### Scenario: Leader Right from another zone
- **GIVEN** two panes hold `s1` and `s2`, pane 1 is focused, and the panel zone has focus
- **WHEN** the user presses `Ctrl+Space` then `→`
- **THEN** pane 2 is the focused pane and `focusZoneAtom` is `"terminal"`

#### Scenario: Alt+Right still cycles zones with two panes
- **GIVEN** two panes hold `s1` and `s2`, pane 1 is focused, the terminal zone has focus, and the right panel is open
- **WHEN** the user presses `Alt+→`
- **THEN** `focusZoneAtom` is `"panel"` and pane 1 stays the focused pane
