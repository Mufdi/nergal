## ADDED Requirements

### Requirement: Statuses use three values
Every capability in this spec SHALL carry one status: `supported` (the terminal does it and a test covers it), `partial` (the terminal does part of it, and the requirement says which part), or `not supported` (the terminal ignores it or gives no answer). A capability that changes status SHALL change its requirement in the same change.

#### Scenario: Every listed capability has a status
- **GIVEN** the requirements of this spec
- **WHEN** a reviewer reads each capability line
- **THEN** each line ends with exactly one of `supported`, `partial` or `not supported`

### Requirement: Device and terminal queries
The terminal SHALL answer these queries on the PTY, and SHALL stay silent on the ones marked `not supported`.

| Query | Sequence | Answer | Status |
|---|---|---|---|
| Primary device attributes | `CSI c` | `ESC[?65;4;6;18;22c` | supported |
| Secondary device attributes | `CSI > c` | `ESC[>1;277;0c` | supported |
| Tertiary device attributes | `CSI = c` | `ESC P ! \| 00000000 ESC \` | supported |
| Terminal name and version | `CSI > q` | `ESC P > \| nergal <version> ESC \` | supported |
| Device status | `CSI 5 n` | `ESC[0n` | supported |
| Cursor position | `CSI 6 n` | `ESC[<row>;<col>R` | supported |
| Capability strings | `DCS + q` for `TN`, `Co`, `RGB` | `nergal`, `256`, `8/8/8` | supported |
| Mode query `2026` | `CSI ? 2026 $ p` | `ESC[?2026;2$y` | partial: always reports reset, while Nergal tracks the mode itself |
| Text area size in cells and pixels, cell size | `CSI 18 t`, `CSI 14 t`, `CSI 16 t` | size reports | supported |
| Window title report | `CSI 21 t` | none | not supported |
| Nergal session status | `OSC 7501` | Nergal-owned reply | supported |
| Kitty graphics query | `APC G i=...,a=q` | `OK` when kitty graphics is on, none when off | supported |

#### Scenario: Primary device attributes
- **WHEN** a session receives `ESC[c`
- **THEN** it writes `ESC[?65;4;6;18;22c` to the PTY

#### Scenario: Terminal version
- **WHEN** a session receives `ESC[>q`
- **THEN** it writes `ESC P > | nergal <crate version> ESC \`

#### Scenario: Window title report stays silent
- **WHEN** a session receives `ESC[21t`
- **THEN** it writes nothing to the PTY

#### Scenario: Mode 2026 query
- **WHEN** a session receives `ESC[?2026$p`
- **THEN** it writes `ESC[?2026;2$y`

### Requirement: Color queries
The terminal SHALL answer `OSC 10 ; ?` with the theme foreground, `OSC 11 ; ?` with the theme background (both supported), and `OSC 4 ; <n> ; ?` for `n` from 0 to 255 with the color the canvas draws for that index (supported). `OSC 12 ; ?` SHALL answer wezterm's default cursor color, not the canvas cursor color (partial). A color an application sets with `OSC 4`, `OSC 10` or `OSC 11` SHALL take precedence over the theme for that session.

#### Scenario: Background query
- **GIVEN** the frontend reported background `#ffffff`
- **WHEN** a session receives `ESC]11;?ESC\`
- **THEN** it answers `ESC]11;rgb:ffff/ffff/ffff ESC\`

#### Scenario: Palette query follows the theme
- **GIVEN** the frontend reported ANSI color 1 as `#cf222e`
- **WHEN** a session receives `ESC]4;1;?ESC\`
- **THEN** it answers `ESC]4;1;rgb:cfcf/2222/2e2e ESC\`

### Requirement: Keyboard capabilities
The terminal SHALL support these keyboard behaviors: the legacy xterm key encoding with modifiers (supported); modifyOtherKeys after `CSI > 4 ; 2 m` (supported); function keys F1 to F24 (supported); the kitty keyboard protocol with flags push, pop and query (supported, FRI-683); Ctrl+Enter as `ESC[27;5;13~` in Claude Code sessions (supported); Shift+Enter as a line feed (supported); Ctrl+Backspace as Ctrl+W (supported). The terminal SHALL NOT enable the plain CSI-u encoding without a request from the program (not supported).

#### Scenario: modifyOtherKeys
- **GIVEN** a session that received `ESC[>4;2m`
- **WHEN** the user presses Ctrl+Enter
- **THEN** the PTY receives `ESC[27;5;13~`

#### Scenario: Kitty keyboard query
- **GIVEN** a session where the program pushed kitty keyboard flags `1`
- **WHEN** the session receives `ESC[?u`
- **THEN** it answers `ESC[?1u`

#### Scenario: Ctrl+Backspace
- **WHEN** the user presses Ctrl+Backspace in a shell session
- **THEN** the PTY receives `0x17`

### Requirement: Hyperlink capabilities
The terminal SHALL store OSC 8 hyperlinks per cell (supported), draw a hovered link as underlined with the pointer cursor (supported, FRI-681), open a clicked link only for the schemes `http`, `https`, `mailto` and `file` (supported, FRI-681), and open plain-text URLs and existing workspace file paths with Ctrl+click (supported, FRI-681). Links in the `tel` scheme and any other scheme SHALL NOT open (not supported).

#### Scenario: Allowed scheme opens
- **GIVEN** a cell with the hyperlink `https://example.com`
- **WHEN** the user clicks it
- **THEN** the system opens `https://example.com`

#### Scenario: Other scheme does nothing
- **GIVEN** a cell with the hyperlink `tel:+1555`
- **WHEN** the user clicks it
- **THEN** nothing opens

### Requirement: Notification and progress capabilities
The terminal SHALL turn `OSC 9 ; <text>`, `OSC 777 ; notify ; <title> ; <body>` and the bell (`BEL`, `0x07`) into one app notification each, subject to the notification policy (supported, FRI-682). It SHALL read `OSC 9 ; 4 ; <state> ; <value>` progress and show it on the session (supported, FRI-682). It SHALL ignore `OSC 99` (not supported).

#### Scenario: OSC 9 notification
- **WHEN** a session receives `ESC]9;Build doneESC\`
- **THEN** the app raises one notification with the body `Build done`, unless the notification policy suppresses it

#### Scenario: OSC 99 ignored
- **WHEN** a session receives `ESC]99;i=1;HelloESC\`
- **THEN** the app raises no notification

### Requirement: Miscellaneous OSC capabilities
The terminal SHALL support `OSC 0` and `OSC 2` window titles and show the title on the pane label of a session pane (supported). `OSC 1` icon titles SHALL be ignored (not supported). `OSC 52` clipboard write SHALL set the system clipboard (supported, FRI-685) and `OSC 52` clipboard read SHALL get no answer (not supported). `OSC 7` working directory and `OSC 133` prompt marks are parsed and unused (not supported). `OSC 1337` inline images are supported (see Image capabilities).

#### Scenario: Title reaches the label
- **GIVEN** a session pane named `api`
- **WHEN** the session receives `ESC]2;✳ Fix loginESC\`
- **THEN** the pane label shows `api` and the muted text `✳ Fix login`

#### Scenario: Clipboard read gets no answer
- **WHEN** a session receives `ESC]52;c;?ESC\`
- **THEN** it writes nothing to the PTY

### Requirement: Rendering capabilities
The canvas SHALL draw true color, the 256-color palette, bold, italic, inverse, wide characters, dim, strikethrough, hidden text, the underline styles single, double, curly, dotted and dashed, underline color, and the three cursor shapes with blink (all supported, FRI-684). It SHALL draw synchronized output `2026` as one frame (supported). It SHALL give emoji their width by a regular expression (partial: the width table is not full Unicode). Blinking text (`SGR 5`, `SGR 6`) SHALL NOT blink (not supported). Font ligatures SHALL NOT render (not supported). The 16 ANSI colors SHALL follow the theme (supported).

#### Scenario: Dim and strikethrough are drawn
- **GIVEN** a session that received `ESC[2;9mx`
- **WHEN** the snapshot is built
- **THEN** the first cell has `dim` true and `strike` true

#### Scenario: Blinking text stays static
- **GIVEN** a session that received `ESC[5mx`
- **WHEN** the snapshot is built
- **THEN** the cell carries no blink attribute and the canvas draws it steady

### Requirement: Mode capabilities
The terminal SHALL support bracketed paste (`?2004`), focus reporting (`?1004`), the alternate screen (`?1049`), mouse reporting with `?1000` and `?1002` and the SGR encoding `?1006`, and the pixel encoding `?1016` (all supported); the legacy `?1015` encoding and any-motion tracking `?1003` SHALL NOT be offered (not supported); scrollback SHALL hold 10 000 rows (supported).

#### Scenario: Bracketed paste
- **GIVEN** a session that received `ESC[?2004h`
- **WHEN** the user pastes `x`
- **THEN** the PTY receives `ESC[200~xESC[201~`

#### Scenario: Scrollback size
- **GIVEN** a session that printed 10 050 lines
- **WHEN** the user scrolls to the top
- **THEN** the oldest 50 lines are gone and the scrollback holds 10 000 rows

### Requirement: Image capabilities
The terminal SHALL support the kitty graphics protocol while it is enabled (supported), kitty unicode placeholders (supported), sixel (supported), iTerm2 `OSC 1337` inline images (supported), and animated GIF playback (supported). When kitty graphics is disabled, the terminal SHALL NOT answer the kitty graphics query (not supported in that mode).

#### Scenario: Kitty query when enabled
- **GIVEN** kitty graphics is enabled
- **WHEN** a session receives a kitty graphics query
- **THEN** it answers `OK`

### Requirement: Selection and search capabilities
The terminal SHALL select text by drag and copy it on selection (supported), select a word with a double click (supported), select a line with a triple click (supported, FRI-685), and search the scrollback in the terminal (supported, FRI-685).

#### Scenario: Double click selects a word
- **GIVEN** a row `hello world`
- **WHEN** the user double-clicks `world`
- **THEN** the selection is `world`

#### Scenario: Triple click selects a line
- **GIVEN** a row `hello world`
- **WHEN** the user triple-clicks it
- **THEN** the selection is `hello world`

### Requirement: Environment the terminal announces
The terminal SHALL start each PTY with `TERM=xterm-256color` and `COLORTERM=truecolor` (supported). It SHALL NOT set `TERM_PROGRAM` (not supported). It SHALL set `NERGAL_SESSION_ID` for agent sessions (supported).

#### Scenario: Environment of a new session
- **WHEN** an agent session starts
- **THEN** its environment holds `TERM=xterm-256color`, `COLORTERM=truecolor` and `NERGAL_SESSION_ID`, and holds no `TERM_PROGRAM`
