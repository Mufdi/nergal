## ADDED Requirements

### Requirement: Toasts stand out with the focus colour

While `toast_accent_border` is on, a toast SHALL have a border of 2 px in the focus colour of the theme, as the active panel. While it is off, a toast SHALL have the neutral border of 1 px. The default SHALL be on, also for a configuration that does not hold the key. A change SHALL apply to the toasts on the screen. Settings and agent control SHALL set it, without confirmation.

#### Scenario: A toast shows the focus colour by default

- **GIVEN** a configuration without `toast_accent_border`
- **WHEN** a toast appears
- **THEN** its border is 2 px in the focus colour

#### Scenario: The switch returns the neutral border

- **GIVEN** 1 toast shows and `toast_accent_border` is on
- **WHEN** the setting turns off
- **THEN** the same toast has the neutral border of 1 px

#### Scenario: Settings turns the toast border off

- **GIVEN** `toast_accent_border` is on
- **WHEN** the user presses the switch "Toast accent border"
- **THEN** the configuration holds `toast_accent_border: false`

#### Scenario: Agent control sets the toast border

- **GIVEN** agent control is on
- **WHEN** an agent sets `toast_accent_border` to `false`
- **THEN** the disk holds `toast_accent_border: false`
