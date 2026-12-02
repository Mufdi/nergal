## MODIFIED Requirements

### Requirement: Layout preset persisted per session
The system SHALL store the current layout preset for each session. With 1 pane, when switching between sessions, the layout SHALL restore to the target session's last preset. With 2 or more panes, a pane focus is a session switch that SHALL NOT apply the target session's preset: the center width and the right panel's open or closed state stay as they are, while a preset change inside the same session still applies.

#### Scenario: Session switch restores layout
- **WHEN** one pane is open and the user switches from session A (in tool-workspace) to session B (in doc-review)
- **THEN** the layout SHALL transition to doc-review proportions

#### Scenario: New session defaults to terminal-focus
- **WHEN** a new session is created with no panels open
- **THEN** the layout SHALL default to terminal-focus preset

#### Scenario: A pane focus does not restore the preset
- **GIVEN** the layout holds `[s1, s2]`, `s1` uses tool-workspace and `s2` last used doc-review
- **WHEN** the user focuses pane 2
- **THEN** the center width and the right panel's open or closed state SHALL NOT change
