## ADDED Requirements

### Requirement: Every capability has one status and cited evidence
Each capability table in this spec SHALL have the columns `Capability`, `Status` and `Evidence`. The `Status` cell SHALL hold exactly one of `supported` (the terminal does all of it), `partial` (it does part of it; the `Capability` cell names the missing part) or `not supported` (it ignores the input or gives no answer). The `Evidence` cell SHALL name at least one existing test file, or an anchor when no test covers the capability. A repo anchor is `code: <repo path>` followed by a symbol in backticks and SHALL be checked with `test -f` on the path. An anchor into the pinned wezterm checkout is `ext: term/src/<file>.rs` followed by a symbol in backticks; it is not checked with `test -f` but resolved by finding the symbol in that file of the checkout pinned in `src-tauri/Cargo.lock`. A test file of a sibling change of the FRI-678 batch counts as evidence once that change is merged. A capability that changes status SHALL change its row in the same change. The spec adds no test of its own: it points at the tests that already cover each row.

#### Scenario: Every row has a valid status
- **GIVEN** the tables of this spec
- **WHEN** a reviewer reads each row
- **THEN** the `Status` cell holds exactly one of `supported`, `partial` or `not supported`

#### Scenario: Every cited file exists
- **GIVEN** the tables of this spec after the batch is merged
- **WHEN** each test path and each `code:` path in the `Evidence` column is checked with `test -f`
- **THEN** every path exists

#### Scenario: Every external anchor resolves
- **GIVEN** the `ext:` anchors of this spec
- **WHEN** each symbol is searched in its file of the pinned wezterm checkout
- **THEN** every symbol is found

### Requirement: Device and terminal queries
The terminal SHALL answer these queries on the PTY, and SHALL stay silent on the rows marked `not supported`.

| Capability | Status | Evidence |
|---|---|---|
| Primary device attributes: `CSI c` answers `ESC[?65;4;6;18;22c` | supported | ext: term/src/terminalstate/mod.rs `Device::RequestPrimaryDeviceAttributes`; `src-tauri/src/terminal/session_status_tests.rs` (DA1 ordering) |
| Secondary device attributes: `CSI > c` answers `ESC[>1;277;0c` | supported | ext: term/src/terminalstate/mod.rs `Device::RequestSecondaryDeviceAttributes` |
| Tertiary device attributes: `CSI = c` answers `ESC P ! \| 00000000 ESC \` | supported | ext: term/src/terminalstate/mod.rs `Device::RequestTertiaryDeviceAttributes` |
| Terminal name and version: `CSI > q` answers `ESC P > \| nergal <version> ESC \` | supported | `src-tauri/src/terminal/session.rs` test `xtversion_reports_nergal` |
| Device status `CSI 5 n` answers `ESC[0n` | supported | `src-tauri/src/terminal/session_clipboard_tests.rs`; ext: term/src/terminalstate/mod.rs `Device::StatusReport` |
| Cursor position `CSI 6 n` answers `ESC[<row>;<col>R` | supported | ext: term/src/terminalstate/mod.rs `Cursor::RequestActivePositionReport` |
| Capability strings `DCS + q` for `TN`, `Co`, `RGB` | supported | ext: term/src/terminalstate/mod.rs `xt_get_tcap` |
| Mode query `CSI ? 2026 $ p` answers `ESC[?2026;2$y` (always "reset", although Nergal tracks the mode itself) | partial | `src-tauri/src/terminal/session.rs` test `synchronized_output_query_reports_recognized_but_reset` |
| Size reports `CSI 14 t`, `CSI 16 t`, `CSI 18 t` | supported | `src-tauri/src/terminal/pixel_geometry_tests.rs` |
| Window title report `CSI 21 t` | not supported | ext: term/src/config.rs `enable_title_reporting` (default off, not overridden in `src-tauri/src/terminal/config.rs`); `src-tauri/src/terminal/session_review_tests.rs` `window_title_report_stays_silent` |
| Nergal session status `OSC 7501` | supported | `src-tauri/src/terminal/session_status_tests.rs` |
| Kitty graphics query | supported | `src-tauri/src/terminal/session_apc_guard_tests.rs`, `src-tauri/src/terminal/session_kitty_tests.rs` |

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
The terminal SHALL answer an `OSC 4` query for indices 0 to 255 with the color the canvas draws for that index. The `OSC 10` and `OSC 11` answers SHALL be the foreground and background of the theme, or the colors an application set; after an application sets any palette color those two answers stay frozen while the canvas still draws default cells from the theme CSS. The `OSC 12` answer is wezterm's default cursor color.

| Capability | Status | Evidence |
|---|---|---|
| `OSC 10 ; ?` answers the theme foreground | supported | `src-tauri/src/terminal/session_compat_tests.rs` |
| `OSC 11 ; ?` answers the theme background | supported | `src-tauri/src/terminal/session_compat_tests.rs` |
| `OSC 4 ; <n> ; ?` for `n` 0 to 255 answers the drawn color | supported | the `terminal-wezterm` palette scenarios of this change (`src-tauri/src/terminal/session_compat_tests.rs`) |
| `OSC 12 ; ?` answers wezterm's default cursor color, not the canvas cursor color | partial | code: `src-tauri/src/terminal/config.rs` `color_palette` |
| A color an application sets with `OSC 4`, `OSC 10` or `OSC 11` takes precedence for that session | supported | `src-tauri/src/terminal/session_compat_tests.rs` test `app_set_osc_11_keeps_precedence_over_a_new_set_colors` |

#### Scenario: Background query
- **GIVEN** the frontend reported background `#ffffff`
- **WHEN** a session receives `ESC]11;?ESC\`
- **THEN** it answers `ESC]11;rgb:ffff/ffff/ffff ESC\`

#### Scenario: Palette query follows the theme
- **GIVEN** the frontend reported ANSI color 1 as `#cf222e`
- **WHEN** a session receives `ESC]4;1;?ESC\`
- **THEN** it answers `ESC]4;1;rgb:cfcf/2222/2e2e ESC\`

### Requirement: Keyboard capabilities
The terminal SHALL encode keys as follows. "Kitty keys are active" means the program pushed kitty flags that hold bit 1 (disambiguate) or bit 8 (report all keys); flags that hold neither behave as flags 0 for every key. Text from an IME and text typed with no Ctrl, Alt or Super is written as UTF-8 and never through the modifyOtherKeys form.

| Capability | Status | Evidence |
|---|---|---|
| Legacy xterm key encoding with modifiers | supported | `src-tauri/src/terminal/input.rs` tests |
| Function keys F1 to F24 (F13 and up use the kitty code while kitty keys are active) | supported | code: `src-tauri/src/terminal/input.rs` `map_event`; `src-tauri/src/terminal/kitty_keyboard_tests.rs` (terminal-kitty-keyboard) |
| modifyOtherKeys after `CSI > 4 ; 2 m`; the kitty rules win while kitty keys are active, and the level is cleared locally when the active kitty flags go from active to 0 on the same screen (pop, set or full reset) | supported | `src-tauri/src/terminal/session.rs` tests on modifyOtherKeys; `src-tauri/src/terminal/session_kitty_keyboard_tests.rs` (terminal-kitty-keyboard) |
| Kitty keyboard protocol: flag push, pop and query, key encoding. Not covered: key release events, modifier-only keys, the Caps Lock bit, and the Num Lock bit except for keypad digits under flag 8 | partial | `src-tauri/src/terminal/kitty_keyboard_tests.rs`, `src-tauri/src/terminal/session_kitty_keyboard_tests.rs`, `src-tauri/src/pty_kitty_keyboard_tests.rs` (terminal-kitty-keyboard) |
| Kill switch `NERGAL_DISABLE_KITTY_KEYBOARD=1` removes the kitty answer and ignores pushes | supported | `src-tauri/src/terminal/session_kitty_keyboard_tests.rs` (terminal-kitty-keyboard) |
| While kitty keys are NOT active: Ctrl+Enter as `ESC[27;5;13~` in Claude Code sessions, Shift+Enter as a line feed, Ctrl+Backspace as Ctrl+W | supported | `src-tauri/src/pty_cc_send_now_tests.rs`, `src-tauri/src/pty_kitty_keyboard_tests.rs` (terminal-kitty-keyboard) |
| While kitty keys ARE active, those three hacks do not fire; the kitty rules decide the key | supported | `src-tauri/src/pty_kitty_keyboard_tests.rs` (terminal-kitty-keyboard) |
| Plain CSI-u encoding without a request from the program | not supported | code: `src-tauri/src/terminal/config.rs` `enable_csi_u_key_encoding` |

#### Scenario: Shell after the agent exits
- **GIVEN** a session whose agent wrote `ESC[>4;2m` and `ESC[>5u` and then exited with only `ESC[<u`
- **WHEN** the user presses Ctrl+C at the shell prompt
- **THEN** the PTY receives `0x03`

#### Scenario: Claude Code before kitty flags
- **GIVEN** a Claude Code session with kitty flags 0
- **WHEN** the user presses Ctrl+Enter
- **THEN** the PTY receives `ESC[27;5;13~`

#### Scenario: Claude Code after kitty flags 5
- **GIVEN** a Claude Code session whose app wrote `ESC[>5u`
- **WHEN** the user presses Ctrl+Enter
- **THEN** the PTY receives `ESC[13;5u` and not `ESC[27;5;13~`

#### Scenario: Shift+Enter in a plain shell
- **GIVEN** a shell session with kitty flags 0
- **WHEN** the user presses Shift+Enter
- **THEN** the PTY receives `0x0a`

### Requirement: Hyperlink capabilities
The terminal SHALL handle links as follows.

| Capability | Status | Evidence |
|---|---|---|
| OSC 8 hyperlinks stored per cell | supported | `src-tauri/src/terminal/session_links_tests.rs` |
| Hover underlines the whole link run and shows the pointer; a plain click opens it | supported | `src/components/terminal/linkHover.test.ts`, `src/components/terminal/linkClick.test.ts` |
| Plain-text `http(s)` URLs and existing workspace file paths open with Ctrl+click | supported | `src/components/terminal/linkDetect.test.ts`, `src/components/terminal/linkResolveCache.test.ts` |
| Opened schemes are limited to `http`, `https`, `mailto` and `file`; `tel` and any other scheme do nothing | supported | `src/components/terminal/linkUri.test.ts` |

#### Scenario: Allowed scheme opens
- **GIVEN** a cell with the hyperlink `https://example.com`
- **WHEN** the user clicks it without dragging
- **THEN** the system opens `https://example.com`

#### Scenario: Other scheme does nothing
- **GIVEN** a cell with the hyperlink `tel:+1555`
- **WHEN** the user clicks it
- **THEN** nothing opens

### Requirement: Notification and progress capabilities
The terminal SHALL handle alert sequences as follows. Desktop notifications follow the notification policy (level and window focus).

| Capability | Status | Evidence |
|---|---|---|
| `OSC 9 ; <text>` and `OSC 777 ; notify ; <title> ; <body>` become a desktop notification from auxiliary and free shells and from a Codex terminal; from a Claude Code agent terminal they are dropped, because its hooks already notify | supported | `src-tauri/src/terminal/alerts_tests.rs`, `src-tauri/src/terminal/session_alerts_tests.rs`, `src/stores/terminalAlertsListener.test.ts` (terminal-alerts-progress) |
| ConEmu `OSC 9 ; <1 to 12> ...` commands do not notify | supported | `src-tauri/src/terminal/alerts_tests.rs` (terminal-alerts-progress) |
| `OSC 99` basic form: title, body, base64 payload, chunk chaining. Not covered: buttons, icons, close, replies | partial | `src-tauri/src/terminal/alerts_tests.rs` (terminal-alerts-progress) |
| `BEL`: makes the sidebar row of a background session glow for 10 seconds. Not covered: a desktop notification and a sound | partial | `src/stores/terminalAlerts.test.ts` (terminal-alerts-progress) |
| `OSC 9 ; 4 ; <state> ; <value>` progress bar on the row, the pane header and the quake shell tab | supported | `src/stores/terminalProgress.test.ts`, `src/components/terminal/terminalProgressBar.test.ts` (terminal-alerts-progress) |

Claude Code may never emit `OSC 9;4`, because it can gate it on terminal detection; Nergal does not set `TERM_PROGRAM` (a value inherited from the launching terminal passes through, so detection may see that terminal instead).

#### Scenario: OSC 9 from a shell
- **GIVEN** `notification_level` is `waiting` and the window is unfocused
- **WHEN** an auxiliary shell receives `ESC]9;Build doneESC\`
- **THEN** one desktop notification with the body `Build done` is sent

#### Scenario: OSC 9 from a Claude Code agent terminal
- **WHEN** the agent terminal of a Claude Code session receives `ESC]9;Build doneESC\`
- **THEN** no desktop notification is sent by this path

#### Scenario: BEL is not a notification
- **WHEN** a background session receives `0x07`
- **THEN** its row glows for 10 seconds and no desktop notification is sent

### Requirement: Miscellaneous OSC capabilities
The terminal SHALL handle these sequences as follows.

| Capability | Status | Evidence |
|---|---|---|
| `OSC 0` and `OSC 2` window titles reach the pane label of a session pane | supported | `src-tauri/src/terminal/session.rs` test `icon_title_wins_until_cleared` (this change, task 3.1b); `src-tauri/src/terminal/session_review_tests.rs` `fresh_session_reports_no_title` (wezterm's seeded `wezterm` title never reaches the label); `src/lib/paneLabelFresh.test.ts` |
| `OSC 1` icon title: wezterm reports it ahead of the window title, so it shows on the label until `OSC 0` or an empty `OSC 1` clears it | partial | ext: term/src/terminalstate/mod.rs `get_title`; `src/lib/paneLabelText.test.ts` (this change) |
| `OSC 52` clipboard write, capped at 1 MiB | supported | `src-tauri/src/terminal/session_clipboard_tests.rs`, `src-tauri/src/pty_clipboard_tests.rs` (terminal-clipboard-search) |
| `OSC 52` clipboard read (`?` query) gets no answer | not supported | `src-tauri/src/terminal/session_clipboard_tests.rs` (terminal-clipboard-search) |
| `OSC 7` working directory, `OSC 133` prompt marks | not supported | code: `src-tauri/src/terminal/session.rs` `advance_bytes` (no OSC 7 or OSC 133 handler is installed) |
| `OSC 1337` inline images | supported | see Image capabilities |

#### Scenario: Title reaches the label
- **GIVEN** a session pane named `api`
- **WHEN** the session receives `ESC]2;✳ Fix loginESC\`
- **THEN** the pane label shows `api` and the muted text `✳ Fix login`

#### Scenario: Icon title wins until cleared
- **GIVEN** a session that received `ESC]1;fooESC\` and then `ESC]2;barESC\`
- **WHEN** the snapshot is built
- **THEN** the title is `foo`; after `ESC]0;barESC\` it is `bar`

#### Scenario: Clipboard read gets no answer
- **WHEN** a session receives `ESC]52;c;?ESC\`
- **THEN** it writes nothing to the PTY

### Requirement: Rendering capabilities
The canvas SHALL draw as follows.

| Capability | Status | Evidence |
|---|---|---|
| True color, 256 colors, bold, italic, inverse, wide characters | supported | `src-tauri/src/terminal/session.rs` snapshot tests |
| Dim (SGR 2), strikethrough (SGR 9), hidden (SGR 8) | supported | `src/components/terminal/textDecorations.test.ts`, `src-tauri/src/terminal/session.rs` attribute tests (terminal-text-attributes-cursor) |
| Underline styles single, double, curly, dotted, dashed and underline color (SGR 58, 59) | supported | `src/components/terminal/textDecorations.test.ts` (terminal-text-attributes-cursor) |
| Cursor shapes block, underline, bar, steady and blinking (DECSCUSR) | supported | `src/components/terminal/cursorBlink.test.ts`, `src/components/terminal/textDecorations.test.ts` (terminal-text-attributes-cursor) |
| The 16 ANSI colors follow the theme | supported | the palette scenarios of this change (`src-tauri/src/terminal/session_compat_tests.rs`) |
| Synchronized output `2026` draws one frame | supported | `src-tauri/src/terminal/emitter_sync_tests.rs` |
| Emoji width by a regular expression, not the full Unicode width table | partial | code: `src/components/terminal/fontAtlas.ts` `EMOJI_RE` |
| Blinking text (SGR 5, SGR 6) | not supported | code: `src-tauri/src/terminal/types.rs` `CellSnapshot` (no blink field; `CursorSnapshot.blink` is the cursor only); `src-tauri/src/terminal/session_review_tests.rs` `blinking_text_snapshots_like_plain_text` |
| Font ligatures | not supported | code: `src/components/terminal/fontAtlas.ts` `atlasKey` (one glyph per character) |

#### Scenario: Blinking text stays static
- **GIVEN** a session that received `ESC[5mx`
- **WHEN** the snapshot is built
- **THEN** the cell carries no blink attribute and the canvas draws it steady

### Requirement: Mode capabilities
The terminal SHALL handle modes as follows.

| Capability | Status | Evidence |
|---|---|---|
| Bracketed paste `?2004` | supported | `src-tauri/src/pty_user_paste_tests.rs` |
| Focus reporting `?1004` | supported | `src-tauri/src/terminal/session.rs` test `focus_change_is_reported_only_after_decset_1004` |
| Alternate screen `?1049` | supported | `src-tauri/src/terminal/session.rs` tests |
| Mouse reporting `?1000` with the SGR encoding `?1006` | supported | `src-tauri/src/terminal/mouse_tracking_tests.rs` |
| Button-drag reporting `?1002`: drags are forwarded only on the alternate screen with the left button held | partial | code: `src/components/terminal/terminalService.ts` `mousemove` listener |
| Pixel mouse coordinates `?1016`: reported with pixel offsets always 0 | partial | code: `src-tauri/src/terminal/session.rs` `mouse_button` |
| Any-motion tracking `?1003`: no motion without a button is forwarded | not supported | code: `src/components/terminal/terminalService.ts` `mousemove` listener |
| The urxvt mouse encoding `?1015`: wezterm has no such encoding (`MouseEncoding` is X10, UTF-8, SGR and SGR pixels) and ignores the mode | not supported | ext: term/src/terminalstate/mod.rs `MouseEncoding` |
| Scrollback of 10 000 rows above the screen | supported | code: `src-tauri/src/terminal/config.rs` `scrollback_size`; `src-tauri/src/terminal/session_review_tests.rs` `scrollback_retains_ten_thousand_rows_beyond_the_screen` |

#### Scenario: Bracketed paste
- **GIVEN** a session that received `ESC[?2004h`
- **WHEN** the user pastes `x`
- **THEN** the PTY receives `ESC[200~xESC[201~`

#### Scenario: Scrollback size
- **GIVEN** a session with a 24-row screen that printed 10 050 lines
- **WHEN** the user scrolls to the top
- **THEN** 10 024 lines are retained (10 000 scrollback plus the 24-row screen) and the oldest 26 lines are gone

### Requirement: Image capabilities
The terminal SHALL draw images as follows.

| Capability | Status | Evidence |
|---|---|---|
| Kitty graphics protocol while enabled | supported | `src-tauri/src/terminal/session_kitty_tests.rs`, `src-tauri/src/terminal/kitty_gate_tests.rs` |
| Kitty unicode placeholders | supported | `src-tauri/src/terminal/session_placeholder_tests.rs` |
| Sixel | supported | `src-tauri/src/terminal/session_sixel_cursor_tests.rs` |
| iTerm2 `OSC 1337` inline images | supported | `src-tauri/src/terminal/image_fetch_tests.rs` |
| Animated GIF playback | supported | `src/components/terminal/animatedBitmap.test.ts` |
| Kitty graphics while the kill switch is on: no answer to the query | not supported | `src-tauri/src/terminal/session_kitty_tests.rs` |

#### Scenario: Kitty query when enabled
- **GIVEN** kitty graphics is enabled
- **WHEN** a session receives a kitty graphics query
- **THEN** it answers `OK`

### Requirement: Selection and search capabilities
The terminal SHALL select and search as follows.

| Capability | Status | Evidence |
|---|---|---|
| Drag selection with copy on selection | supported | `src/components/terminal/imageSelection.test.ts` |
| Double-click word selection | supported | `src/components/terminal/cellMapping.test.ts` |
| Triple-click logical line selection | supported | `src/components/terminal/lineSelect.test.ts` (terminal-clipboard-search) |
| Search of the screen and the scrollback with `Ctrl+Shift+F`, over a snapshot copied in chunks under the session lock and matched outside it; no regex | supported | `src-tauri/src/terminal/session_search_tests.rs`, `src/components/terminal/terminalFind.test.ts` (terminal-clipboard-search) |

#### Scenario: Triple click selects a line
- **GIVEN** a row `hello world`
- **WHEN** the user triple-clicks it
- **THEN** the selection is `hello world`

### Requirement: Environment the terminal announces
The terminal SHALL start each PTY with the environment below.

| Capability | Status | Evidence |
|---|---|---|
| `TERM=xterm-256color` and `COLORTERM=truecolor` | supported | `src-tauri/src/pty_env_tests.rs` |
| `NERGAL_SESSION_ID` for agent sessions | supported | `src-tauri/src/pty_env_tests.rs` |
| `TERM_PROGRAM` and `TERM_PROGRAM_VERSION`: Nergal sets neither and removes neither, so a value inherited from the environment that launched Nergal passes through to the PTY | not supported | code: `src-tauri/src/pty.rs` `apply_pty_env`; `src-tauri/src/pty_env_tests.rs` `apply_pty_env_keeps_an_inherited_term_program`, `apply_pty_env_does_not_invent_a_term_program` |

#### Scenario: Environment of a new session
- **WHEN** an agent session starts
- **THEN** its environment holds `TERM=xterm-256color`, `COLORTERM=truecolor` and `NERGAL_SESSION_ID`, and Nergal assigns no `TERM_PROGRAM`

#### Scenario: Inherited terminal identity passes through
- **GIVEN** Nergal was launched from a terminal that exported `TERM_PROGRAM=WezTerm`
- **WHEN** an agent session starts
- **THEN** the PTY environment still holds `TERM_PROGRAM=WezTerm`, so an agent that detects its terminal from that variable sees the launching terminal and not Nergal
