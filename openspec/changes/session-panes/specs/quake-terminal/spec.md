## MODIFIED Requirements

### Requirement: Per-region terminal rendering

The canvas renderer SHALL support multiple regions (at least `center` for agent terminals and `quake` for shells), so agent terminals and a shell render simultaneously. The `quake` region SHALL have one host and one active terminal. The `center` region SHALL have one host per session pane, each showing at most one session terminal. Its active terminal SHALL be the terminal of the focused pane. The quake overlay SHALL follow the session of the focused pane.

#### Scenario: Agent and shell visible together

- **WHEN** the overlay is open with a running shell while an agent session is active
- **THEN** both the agent terminal (center) and the shell (quake) SHALL render at the same time without the single-host conflict

#### Scenario: Two panes and a shell visible together

- **GIVEN** two panes hold sessions `s1` and `s2`, and pane 2 is focused
- **WHEN** the user opens the quake overlay
- **THEN** the terminals of `s1` and `s2` and the quake shell of `s2` SHALL render at the same time
- **AND** the quake overlay SHALL show the shells of `s2`
