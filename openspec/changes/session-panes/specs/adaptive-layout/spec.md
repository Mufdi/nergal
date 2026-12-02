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

## ADDED Requirements

### Requirement: Right panel default width
The right panel's default width SHALL be one third of the useful width, the window width minus the sidebar, so the panes keep two thirds. It SHALL apply when the right panel opens from collapsed, when a layout preset with a right panel applies, and when the sidebar collapses or expands while the right panel is open. For a sidebar of `S` percent of the group, the right panel SHALL be `(100 − S) / 3` percent and the center `2 × (100 − S) / 3` percent.

#### Scenario: Preset with a right panel
- **GIVEN** the sidebar is 15 percent of the group
- **WHEN** the doc-review or tool-workspace preset applies
- **THEN** the right panel is about 28.33 percent and the center about 56.67 percent

#### Scenario: Sidebar collapses with the right panel open
- **GIVEN** the right panel is open
- **WHEN** the sidebar collapses
- **THEN** the right panel becomes one third of the group and the center two thirds, not 50 and 50

#### Scenario: Right panel opens from collapsed
- **GIVEN** the right panel is collapsed and the sidebar is 15 percent
- **WHEN** the user opens the right panel
- **THEN** the right panel is about 28.33 percent of the group

