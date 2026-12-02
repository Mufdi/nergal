## MODIFIED Requirements

### Requirement: Reading mode toggle follows the focused surface
The shortcut registry SHALL hold an entry `toggle-reading-mode` bound to `leader f` in the `surfaces` which-key group. Its handler SHALL read the focus zone: zone `terminal` SHALL flip the terminal reading flag, zone `panel` SHALL flip the markdown reading flag, and zones `sidebar` and `quake` SHALL change no flag. A change of the terminal reading flag SHALL make the terminal of every visible session pane fit its pane again, so the new column count reaches each PTY without a window resize. Each flip SHALL show an info toast that names the surface and the new state, so a flip without a visible change (a narrow pane, a panel tab without markdown) is still visible. Before the config has loaded, the handler SHALL change no flag.

#### Scenario: Terminal zone flips the terminal flag
- **GIVEN** the focus zone is `terminal` and both flags are off
- **WHEN** the user presses `leader f`
- **THEN** the terminal reading flag SHALL be on and the markdown reading flag SHALL stay off
- **AND** the terminal of every visible session pane SHALL fit its pane with the cap
- **AND** an info toast SHALL read `Reading mode: terminal on`

#### Scenario: Panel zone flips the markdown flag
- **GIVEN** the focus zone is `panel` and both flags are off
- **WHEN** the user presses `leader f`
- **THEN** the markdown reading flag SHALL be on and the terminal reading flag SHALL stay off
- **AND** an info toast SHALL read `Reading mode: markdown on`

#### Scenario: Sidebar zone changes nothing
- **GIVEN** the focus zone is `sidebar`
- **WHEN** the user presses `leader f`
- **THEN** both flags SHALL keep their values and no toast SHALL show

#### Scenario: A toggle before the config loads changes nothing
- **GIVEN** the config has not loaded yet and the focus zone is `terminal`
- **WHEN** the user presses `leader f`
- **THEN** both flags SHALL keep their values and `save_config` SHALL not be called

#### Scenario: Turning the terminal flag off restores the full width
- **GIVEN** the terminal reading flag is on, the pane fits 180 columns and the terminal uses 100
- **WHEN** the user presses `leader f` with the focus zone `terminal`
- **THEN** `resize_session_terminal` SHALL receive `cols = 180`

#### Scenario: The flag reaches every visible pane
- **GIVEN** the terminal reading flag is off, two panes hold `s1` and `s2`, each pane fits 150 columns, and pane 1 is focused
- **WHEN** the user presses `leader f` with the focus zone `terminal`
- **THEN** `resize_session_terminal` SHALL receive `cols = 100` for `s1` and `cols = 100` for `s2`
