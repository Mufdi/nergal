## ADDED Requirements

### Requirement: The ANSI palette follows the theme
The terminal SHALL take the 16 ANSI colors (indices 0 to 15) from the active theme. The frontend SHALL read them from the tokens `--terminal-ansi-0` to `--terminal-ansi-15` and push them to the backend with the default colors. Indices 16 to 255 SHALL stay the standard 6x6x6 color cube and the 24-step grayscale. Until the frontend pushes a palette, and whenever the frontend pushes none because a token does not parse as a color, the terminal SHALL use wezterm's default 16 colors. The backend SHALL resolve palette-indexed cell colors and answer `OSC 4` queries from the same palette, so a query for an index reports the color the canvas draws for it. When the frontend pushes a changed palette, every live terminal SHALL re-emit its full grid. The drawn colors SHALL follow the live palette of the emulator: a color an application sets with `OSC 4` SHALL change the drawn cells, as it already changes the query answers. Any set of `OSC 4`, `OSC 10`, `OSC 11`, `OSC 12`, `OSC 17` or `OSC 19` forks the whole palette of that session, so from then on the session SHALL keep its forked palette across theme switches, until the application resets it to the configured palette: the 16 indices stay frozen in the drawn cells and in the query answers, while the foreground and background stay frozen only in the `OSC 10` and `OSC 11` answers, because default-colored cells carry no resolved color and the canvas draws them from the theme CSS. A dark base palette equal to wezterm's default colors SHALL apply to every theme without its own override, and a light base palette SHALL apply to the light theme. A custom theme SHALL inherit the tokens of its base theme.

#### Scenario: Indexed color uses the theme palette
- **GIVEN** the frontend pushed ANSI color 1 as `[207, 34, 46]`
- **WHEN** a session receives `ESC[31mx`
- **THEN** the snapshot cell `x` has `fg` `[207, 34, 46, 255]`

#### Scenario: Cube and grayscale are unchanged
- **GIVEN** the frontend pushed any ANSI palette
- **WHEN** a session receives `ESC[38;5;196mx` and `ESC[38;5;244my`
- **THEN** `x` has `fg` `[255, 0, 0, 255]` and `y` has `fg` `[128, 128, 128, 255]`

#### Scenario: OSC 4 answers the drawn color
- **GIVEN** the frontend pushed ANSI color 4 as `[5, 80, 174]`
- **WHEN** a session receives `ESC]4;4;?ESC\`
- **THEN** it answers `ESC]4;4;rgb:0505/5050/aeae ESC\`

#### Scenario: Theme switch re-emits the grid
- **GIVEN** a live session whose differ already emitted a grid with `ESC[31mx` drawn
- **WHEN** the frontend pushes a different ANSI color 1
- **THEN** the next emission contains every row again and the cell `x` carries the new `fg`

#### Scenario: Unchanged palette does not re-emit
- **GIVEN** a live session after the frontend pushed a palette
- **WHEN** the frontend pushes the same palette again
- **THEN** the differ is not invalidated and no full re-emit happens

#### Scenario: No palette uses wezterm's default
- **GIVEN** the frontend pushed no palette
- **WHEN** a session receives `ESC[31mx`
- **THEN** the cell `x` has the same `fg` as before this change

#### Scenario: Application palette keeps precedence
- **GIVEN** a session where the application sent `ESC]4;1;rgb:1111/2222/3333ESC\`
- **WHEN** the frontend pushes a new ANSI color 1
- **THEN** the session still resolves index 1 to `[17, 34, 51]`

#### Scenario: An application color changes the drawn cells
- **GIVEN** a session where the application sent `ESC]4;1;rgb:1111/2222/3333ESC\`
- **WHEN** the session receives `ESC[31mx`
- **THEN** the cell `x` has `fg` `[17, 34, 51, 255]`

#### Scenario: Any palette set freezes the whole palette
- **GIVEN** a session where the application sent `ESC]11;rgb:1111/2222/3333ESC\`
- **WHEN** the frontend pushes a different ANSI color 4 and the session receives `ESC[34mx`
- **THEN** the cell `x` keeps the ANSI color 4 of the theme from before the push

#### Scenario: Missing token falls back
- **GIVEN** a theme where `--terminal-ansi-5` is empty
- **WHEN** the frontend reads the tokens
- **THEN** it sends no palette (`null`) and the backend uses wezterm's default 16 colors, re-emitting every grid when that changes the stored palette

#### Scenario: Custom theme inherits the base palette
- **GIVEN** a custom theme with base `v1-light`
- **WHEN** it is applied
- **THEN** the palette sent to the backend equals the `v1-light` palette
