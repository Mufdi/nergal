## ADDED Requirements

### Requirement: The top bar opens a shell pane
While a session is active, the top bar SHALL show a "Shell pane" button next to the quake terminal button. A click SHALL run the same action as `Alt+}`: it SHALL open a shell pane to the right of the focused pane, or show the capacity toast when no pane fits. Its tooltip SHALL read `Shell Pane (Alt+})`.

#### Scenario: The top bar shell button opens a shell pane
- **GIVEN** one session pane, focused, with room for a second pane
- **WHEN** the user clicks the "Shell pane" button of the top bar
- **THEN** the layout SHALL hold two panes, the session pane at index 0 and a shell pane at index 1
- **AND** the shell pane SHALL be the focused pane
