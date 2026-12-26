## ADDED Requirements

### Requirement: Two independent text sizes with limits

The system SHALL hold a terminal font size in pixels and a right panel text scale in percent. The terminal font size SHALL default to 13, range from 8 to 32 and step by 1. The right panel text scale SHALL default to 100, range from 80 to 160 and step by 10. A step past a limit SHALL keep the limit. A stored value outside its range SHALL apply as the nearest limit. A panel scale between two steps SHALL apply as it is; the next step SHALL go to the next multiple of 10 in that direction. Changing one size SHALL NOT change the other.

#### Scenario: Steps stop at the limits

- **GIVEN** the terminal font size is 32 and the right panel text scale is 80
- **WHEN** the user grows the terminal text and shrinks the right panel text
- **THEN** the sizes SHALL stay 32 and 80, and nothing SHALL be saved

#### Scenario: A stored value out of range is clamped

- **GIVEN** the config file holds `terminal_font_size: 200` and `panel_text_scale: 10`
- **WHEN** Nergal starts
- **THEN** the terminal SHALL draw at 32 px and the right panel text SHALL draw at 80 %

#### Scenario: A value between steps moves to the next multiple

- **GIVEN** an agent set the right panel text scale to 95
- **WHEN** the user opens Settings > Appearance, then closes it and grows the right panel text
- **THEN** Settings SHALL show 95 and the scale SHALL become 100
- **AND** shrinking from 95 SHALL give 90

### Requirement: Text size chords act on the focused surface

Grow, shrink and reset SHALL never resize a surface that another surface hides. The first matching rule SHALL decide, for the keyboard, the command palette and agent control alike. (1) An open quake terminal that holds focus, or for a palette or agent run is the last focused zone, counts as the terminal. (2) A fullscreen terminal counts as the terminal. (3) An open full view counts as the right panel. (4) Otherwise the keyboard acts on the surface that holds keyboard focus. A session terminal, a shell pane and the quake terminal SHALL count as the terminal. The right panel, its floating detail cards and a full view SHALL count as the right panel. The sidebar, the activity drawer and every other focused surface SHALL change nothing. While a dialog or the command palette is open, the chords SHALL change nothing. When nothing holds focus, the last focused zone SHALL decide. Reset SHALL set only the focused surface to its default. A change SHALL NOT move keyboard focus. Before the config loads, the chords SHALL change nothing.

#### Scenario: Grow from a session terminal

- **GIVEN** both sizes are at their defaults and a session terminal has focus
- **WHEN** the user presses Ctrl+`+`
- **THEN** the terminal font size SHALL be 14 and the right panel text scale SHALL stay 100
- **AND** the terminal SHALL receive no input

#### Scenario: Shrink from the right panel

- **GIVEN** both sizes are at their defaults and the Git panel has focus
- **WHEN** the user presses Ctrl+`-`
- **THEN** the right panel text scale SHALL be 90 and the terminal font size SHALL stay 13

#### Scenario: Quake shares the terminal size

- **GIVEN** the quake terminal has focus and the terminal font size is 13
- **WHEN** the user presses Ctrl+`+`
- **THEN** the quake terminal and every session terminal SHALL use 14 px

#### Scenario: Reset touches only the focused surface

- **GIVEN** the terminal font size is 18, the right panel text scale is 140 and the right panel has focus
- **WHEN** the user presses Ctrl+`0`
- **THEN** the right panel text scale SHALL be 100 and the terminal font size SHALL stay 18

#### Scenario: Sidebar focus changes nothing

- **GIVEN** the sidebar has focus and both sizes are at their defaults
- **WHEN** the user presses Ctrl+`+`, Ctrl+`-` and Ctrl+`0`
- **THEN** both sizes SHALL keep their values and nothing SHALL be saved

#### Scenario: An open dialog changes nothing

- **GIVEN** the Ship dialog is open
- **WHEN** the user presses Ctrl+`+`
- **THEN** both sizes SHALL keep their values

#### Scenario: A full view counts as the right panel

- **GIVEN** the Git full diff view is open and has focus, and both sizes are at their defaults
- **WHEN** the user presses Ctrl+`+`
- **THEN** the right panel text scale SHALL be 110 and the terminal font size SHALL stay 13

#### Scenario: A full view opened from the terminal takes the size

- **GIVEN** a diff is open, a session terminal has focus, and the user opens the full view with `leader 0`
- **WHEN** the user presses Ctrl+`+` and then runs `Increase Text Size` from the command palette
- **THEN** the right panel text scale SHALL be 120 and the terminal font size SHALL stay 13

#### Scenario: An agent run acts on the full view

- **GIVEN** a full view covers the window, the terminal is not fullscreen and the last focused zone is the terminal
- **WHEN** an agent runs the action `text-size-decrease`
- **THEN** the right panel text scale SHALL be 90 and the terminal font size SHALL stay 13

#### Scenario: Quake above a full view keeps its chords

- **GIVEN** a diff full view is open, the user opens quake over it and quake has focus
- **WHEN** the user presses Ctrl+`+` and then runs `Increase Text Size` from the command palette
- **THEN** the terminal font size SHALL be 15 and the right panel text scale SHALL stay 100

#### Scenario: A fullscreen terminal keeps the chords

- **GIVEN** a fullscreen terminal has focus and a full view was opened behind it with `leader 0`
- **WHEN** the user presses Ctrl+`+` and then an agent runs the action `text-size-increase`
- **THEN** the terminal font size SHALL be 15 and the right panel text scale SHALL stay 100

### Requirement: Terminals refit to the font size

A change of the terminal font size SHALL make every shown terminal measure its cells again and fit its pane. The PTY SHALL receive the new column count, row count and cell pixel size. A hidden terminal SHALL show at the new size, with a matching PTY size, when it is next shown. A terminal that is starting while the size changes SHALL end at the current size, with a matching PTY size. No row or column SHALL be cut by the pane edge, and the cursor SHALL sit on its cell. A main terminal SHALL start at the saved size, under the same wait for the config as reading mode.

#### Scenario: A shown terminal resizes its PTY

- **GIVEN** a 1440x800 px pane, a cell of 8x16 px at size 13 and of 10x20 px at size 16
- **WHEN** the terminal font size changes from 13 to 16
- **THEN** the PTY SHALL receive 144 columns, 40 rows and a 10x20 px cell
- **AND** the screen SHALL be redrawn at 10x20 px cells

#### Scenario: Quake refits with the session terminal

- **GIVEN** the quake terminal is shown in an 800x400 px pane and the cell changes from 8x16 px to 10x20 px
- **WHEN** the terminal font size changes
- **THEN** the quake PTY SHALL receive 80 columns and 20 rows

#### Scenario: A hidden terminal adopts the size when shown

- **GIVEN** session A is hidden, session B is shown, and A was fitted with 8x16 px cells
- **WHEN** the font size changes to the 10x20 px cell and the user then switches to A
- **THEN** A SHALL resize its PTY with a 10x20 px cell and redraw its screen

#### Scenario: A closed quake adopts the size

- **GIVEN** the quake terminal was fitted with 8x16 px cells in an 800x400 px pane and is then closed
- **WHEN** the font size changes to the 10x20 px cell and the user reopens quake on the same shell
- **THEN** the quake PTY SHALL hold 80 columns, 20 rows and a 10x20 px cell
- **AND** the screen SHALL be drawn at 10x20 px cells

#### Scenario: A starting terminal adopts the size

- **GIVEN** a terminal measured 8x16 px cells and its start has not finished
- **WHEN** the font size changes to the 10x20 px cell before it attaches
- **THEN** it SHALL finish with a 10x20 px cell on both its PTY and its screen

#### Scenario: A terminal starts at the saved size

- **GIVEN** the config file holds `terminal_font_size: 16`
- **WHEN** Nergal starts and spawns the active main terminal
- **THEN** the spawn SHALL use the columns, rows and cell size measured at 16 px

#### Scenario: Reading mode keeps its column cap

- **GIVEN** terminal reading mode is on, the pane is 1440 px wide and the cell is 10 px wide
- **WHEN** the terminal fits its pane
- **THEN** it SHALL use 100 columns and the canvas left edge SHALL sit 220 px from the pane left edge

### Requirement: The right panel scale resizes its text

The right panel text scale SHALL multiply the size of the text in every right panel view, including editors, diffs, floating detail cards, full views and the browser toolbar. At 100 every text SHALL keep the size it has without this scale. At any other value every text in scope SHALL scale, placeholders and small buttons included. The initials of an avatar are exempt: they sit in a circle of fixed size. It SHALL NOT change the sidebar, the terminal, dialogs, or the content of a browser page. In reading mode the markdown column SHALL keep its width of 100 characters of the scaled text.

#### Scenario: Panel text scales and other text does not

- **GIVEN** the right panel text scale is 150
- **WHEN** a markdown note, a code file, the sidebar and the Settings dialog are shown
- **THEN** 12 px markdown text SHALL draw at 18 px and 12 px code text SHALL draw at 18 px
- **AND** 11 px text in the sidebar and in Settings SHALL stay 11 px

#### Scenario: Commit box, placeholder and small button

- **GIVEN** a window 1280 px wide with the Git panel and the conflicts view
- **WHEN** the scale is 100 and then 150
- **THEN** the commit message text SHALL be 14 px and then 21 px
- **AND** its placeholder SHALL be 10 px and then 15 px
- **AND** the `Finish in-progress merge` button text SHALL be 12.8 px and then 19.2 px

#### Scenario: Floating detail and full view follow the scale

- **GIVEN** the right panel text scale is 150
- **WHEN** a floating issue detail and the Git full diff view show 10 px text
- **THEN** both SHALL draw it at 15 px
- **AND** each diff line SHALL be 27 px high instead of 18 px

#### Scenario: Reading width follows the text

- **GIVEN** markdown reading mode is on, the panel is 2000 px wide and 100 characters take 720 px at scale 100
- **WHEN** the scale changes to 150
- **THEN** the markdown column SHALL be 1080 px wide and centered

### Requirement: Text sizes are saved and settable

Settings > Appearance SHALL show `Terminal font size` and `Right panel text size`, bound to the two sizes and saved with Settings. The config file SHALL hold them as `terminal_font_size` and `panel_text_scale`. A config without them SHALL read 13 and 100. A keyboard change SHALL save only the changed key at once. `settings.set` of the agent control interface SHALL accept both keys inside their ranges, without a dialog.

#### Scenario: A keyboard change survives a restart

- **GIVEN** a config file without the two keys
- **WHEN** the user presses Ctrl+`+` in the terminal and restarts Nergal
- **THEN** only `terminal_font_size: 14` SHALL have been saved
- **AND** the terminal SHALL draw at 14 px and the right panel at 100 %

#### Scenario: Settings changes both sizes

- **GIVEN** Settings > Appearance is open
- **WHEN** the user picks terminal font size 16 and right panel text size 120 and saves
- **THEN** the terminal SHALL draw at 16 px, the right panel at 120 %, and the config SHALL hold both values

#### Scenario: Agent control sets a size inside the range

- **GIVEN** agent control is on
- **WHEN** an agent runs `settings.set key=terminal_font_size value=16` and then `settings.set key=panel_text_scale value=500`
- **THEN** the first call SHALL succeed without a dialog and the terminal SHALL draw at 16 px
- **AND** the second call SHALL return `invalid_args` and write nothing
