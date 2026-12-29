## MODIFIED Requirements

### Requirement: The Tasks header shows the clear-completed shortcut
The header of the tasks panel in the activity drawer SHALL show the key of the `clear-completed-tasks` registry entry next to the clear-completed button, only while at least one task is completed. The key SHALL come from the resolved registry, so a rebind or override changes it. A chord key SHALL render as the leader combo followed by the continuation. An empty key SHALL render no hint. The change SHALL NOT add a shortcut.

#### Scenario: The default chord renders as leader plus t
- **GIVEN** the resolved registry holds `leader` as `ctrl+space` and `clear-completed-tasks` as `leader t`
- **WHEN** `chordHintKeys(registry, "clear-completed-tasks")` is called
- **THEN** it returns `["ctrl+space", "t"]`

#### Scenario: A rebound leader updates the hint
- **GIVEN** the resolved registry holds `leader` as `ctrl+alt+k` and `clear-completed-tasks` as `leader t`
- **WHEN** `chordHintKeys(registry, "clear-completed-tasks")` is called
- **THEN** it returns `["ctrl+alt+k", "t"]`

#### Scenario: A rebound continuation updates the hint
- **GIVEN** the resolved registry holds `clear-completed-tasks` overridden to `leader shift+t`
- **WHEN** `chordHintKeys(registry, "clear-completed-tasks")` is called
- **THEN** the last element is `shift+t`

#### Scenario: A non-chord binding renders as one chip
- **GIVEN** the resolved registry holds `clear-completed-tasks` overridden to `ctrl+shift+t`
- **WHEN** `chordHintKeys(registry, "clear-completed-tasks")` is called
- **THEN** it returns `["ctrl+shift+t"]`

#### Scenario: A missing or empty binding renders nothing
- **GIVEN** the registry has no `clear-completed-tasks` entry, or its keys are `""`
- **WHEN** `chordHintKeys(registry, "clear-completed-tasks")` is called
- **THEN** it returns `[]`

#### Scenario: The Tasks chips hide in a narrow header
- **GIVEN** a completed task exists
- **WHEN** the tasks panel is narrower than 240 px
- **THEN** the shortcut chips do not render and the clear-completed and delete-all buttons stay fully visible
