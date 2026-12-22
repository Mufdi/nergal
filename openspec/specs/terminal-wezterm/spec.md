# terminal-wezterm Specification

## Purpose
TBD - created by archiving change replace-xterm-with-wezterm. Update Purpose after archive.

## Requirements

### Requirement: Backend-owned VT emulation
The terminal emulation for each active session SHALL be performed by `wezterm-term` in the Rust backend. The frontend SHALL NOT parse raw terminal bytes.

#### Scenario: PTY bytes are fed to wezterm-term
- **WHEN** the PTY reader thread reads a chunk of bytes from a session's master fd
- **THEN** the chunk SHALL be parsed by that session's termwiz parser, and the resulting actions SHALL be applied to that session's `wezterm_term::Terminal` via `perform_actions`
- **AND** no raw terminal bytes SHALL be emitted to the frontend for that session

#### Scenario: One terminal per session
- **WHEN** a session starts
- **THEN** a dedicated `wezterm_term::Terminal` instance SHALL be created for it
- **AND** when the session ends, that instance SHALL be dropped

### Requirement: Grid-update IPC event
The backend SHALL emit a `terminal:grid-update` event with changed rows, cursor position, title, and scroll offset, instead of raw PTY bytes.

#### Scenario: Only changed rows are emitted
- **WHEN** terminal state advances and at least one row has changed since the last emission
- **THEN** the backend SHALL emit `terminal:grid-update` containing only the rows whose content changed
- **AND** rows that did not change SHALL NOT be included

#### Scenario: Updates are coalesced
- **WHEN** multiple byte chunks arrive within an 8ms window
- **THEN** the backend SHALL emit a single `terminal:grid-update` at the end of the window
- **AND** the update SHALL reflect the final state after all chunks were processed

#### Scenario: Full-grid request on mount
- **WHEN** the frontend calls `terminal_get_full_grid(session_id)`
- **THEN** the backend SHALL return a `GridUpdate` containing all non-empty rows of the current grid
- **AND** the frontend SHALL be able to use this to render the terminal from scratch

### Requirement: Input encoding via wezterm
User key events SHALL be encoded to terminal bytes in the backend. The frontend SHALL NOT encode key events locally. With kitty keys not active, the backend SHALL use `wezterm-term`'s input encoder. While kitty keys are active (flag 1 or flag 8 set on the active screen), the backend SHALL use the kitty encoder for the keys the requirement "Kitty key encoding while flags are active" lists, write plain text, Enter, Tab and Backspace directly, and use `wezterm-term`'s encoder only for arrows, Home, End, Insert, Delete, Page keys and F1 to F12.

#### Scenario: Key event sent to backend
- **WHEN** the user presses a key while the terminal has focus
- **THEN** the frontend SHALL build a `TerminalKeyEvent` from the `KeyboardEvent` and invoke `terminal_input(session_id, event)`
- **AND** the frontend SHALL NOT attempt to compute the terminal byte representation locally

#### Scenario: Backend encodes and writes to PTY
- **WHEN** `terminal_input` is invoked while kitty keys are not active
- **THEN** the backend SHALL map the event to `wezterm_term::KeyCode` + `Modifiers`
- **AND** SHALL call `Terminal::key_down`, which SHALL encode and write bytes to the PTY writer

#### Scenario: Keypad navigation key with Num Lock off
- **GIVEN** no kitty flags are active
- **WHEN** the frontend sends code `Numpad1` with typed key `End`, then `Numpad8` with typed key `ArrowUp`
- **THEN** the PTY SHALL receive `ESC[F` and `ESC[A`
- **AND** a keypad key whose typed key is `Clear` SHALL send nothing

#### Scenario: Ctrl+Backspace encodes distinctly from Backspace
- **GIVEN** the app pushed kitty flags 1
- **WHEN** the user presses Ctrl+Backspace
- **THEN** the PTY SHALL receive exactly `ESC[127;5u`
- **AND** plain Backspace SHALL send `0x7f`

### Requirement: Canvas-based frontend renderer

The frontend SHALL render the grid using HTML `<canvas>` with a pre-generated glyph atlas. The renderer SHALL support multiple **regions** (`center` for agent terminals, `quake` for auxiliary shells). The `quake` region SHALL have one host element and one active terminal. The `center` region SHALL have one host element per session pane, each showing the terminal of its own session, so every visible pane renders at the same time as the quake region. The terminal of a pane SHALL be shown in, cleared from, and fitted to its pane host, and the focused pane SHALL be the target of keyboard input, focus and special keys. Terminals in different regions or panes render simultaneously.

#### Scenario: Cells drawn from atlas

- **WHEN** a `terminal:grid-update` arrives
- **THEN** changed cells SHALL be drawn by blitting glyph rectangles from the OffscreenCanvas atlas to the visible canvas
- **AND** glyphs not in the atlas SHALL fall back to direct `fillText` rendering

#### Scenario: Atlas regenerates on theme or font change

- **WHEN** the user changes the terminal font, font size, or color theme
- **THEN** the atlas SHALL be regenerated before the next render frame

#### Scenario: Regions render independently

- **WHEN** an agent terminal is active in the `center` region and an auxiliary shell is active in the `quake` region
- **THEN** both SHALL render at the same time, each into its own host

#### Scenario: Each center pane has its own host
- **GIVEN** the layout holds `[s1, s2]`
- **WHEN** both terminals paint
- **THEN** the canvas of `s1` is in the host of pane 1 and the canvas of `s2` in the host of pane 2
- **AND** the quake region keeps its single host

### Requirement: Preserve input flow and hook system
The externally observable behavior of input flow (user keystroke → bytes reach the shell/claude) and the hook system SHALL remain unchanged.

#### Scenario: Same bytes reach the shell
- **WHEN** the user types a sequence of printable characters in the new terminal
- **THEN** the bytes written to the PTY SHALL match what the legacy xterm.js-based terminal produced, modulo any Kitty protocol opt-in differences

#### Scenario: Hooks continue to fire
- **WHEN** Claude emits a hook event during a session on the new terminal
- **THEN** the hook SHALL reach the hook socket server and be delivered to atom state identically to the legacy path
- **AND** no hook event SHALL be lost or reordered

### Requirement: Selection and clipboard
The terminal SHALL support mouse-drag selection, keyboard copy, and paste. A user paste SHALL be wrapped in bracketed-paste markers only while the running app has enabled bracketed paste (DECSET 2004). Otherwise the text SHALL be written without markers: every newline (`\r\n`, `\n` or `\r`) written as `\r`, then embedded bracketed-paste markers removed. A delivery to an agent session (`paste_to_session`, and the `deliver_prompt_to_session` command the git panel's "Apply with Agent" and "Ask Agent" use) SHALL stay wrapped whatever the mode, so a multi-line body arrives as one paste. `deliver_prompt_to_session` SHALL then write a single CR as a separate write after a settle delay, so the agent submits the whole paste as one turn, and SHALL resolve only after that CR is written, returning any paste or submit error.

#### Scenario: Drag to select
- **WHEN** the user mouse-downs on a cell and drags to another cell
- **THEN** the range SHALL be visually highlighted
- **AND** on mouseup the selection SHALL remain highlighted until a new selection is started or input clears it

#### Scenario: Copy selection to clipboard
- **WHEN** the user presses Ctrl+Shift+C (or the configured copy shortcut) with an active selection
- **THEN** the selected cells SHALL be serialized to text and written to the system clipboard

#### Scenario: Bracketed paste
- **GIVEN** the app wrote `ESC[?2004h`
- **WHEN** the user presses Ctrl+Shift+V with clipboard text `a` + LF + `b`
- **THEN** the PTY SHALL receive `ESC[200~a` + LF + `bESC[201~`

#### Scenario: Plain paste without DECSET 2004
- **GIVEN** the app has not enabled bracketed paste, or wrote `ESC[?2004l`
- **WHEN** the user pastes `a` + CR + LF + `b` + LF + `c` + `ESC[201~` + `d`
- **THEN** the PTY SHALL receive `a` + CR + `b` + CR + `cd`

#### Scenario: Agent deliveries stay bracketed
- **GIVEN** the agent session's app has not enabled bracketed paste
- **WHEN** `paste_to_session` or `deliver_prompt_to_session` delivers `x` + LF + `y`
- **THEN** the PTY SHALL receive `ESC[200~x` + LF + `yESC[201~`

#### Scenario: Prompt delivery submits after the paste
- **GIVEN** an agent session with a live PTY
- **WHEN** `deliver_prompt_to_session` delivers `x` + LF + `y`
- **THEN** the PTY SHALL first receive `ESC[200~x` + LF + `yESC[201~`
- **AND** about 250 ms later it SHALL receive one separate write holding only CR
- **AND** the command SHALL resolve after that CR write, not before

#### Scenario: Prompt delivery to a shell tab is refused
- **WHEN** `deliver_prompt_to_session` targets an auxiliary shell id (one containing `::`)
- **THEN** it SHALL return an error and write nothing to any PTY

### Requirement: OSC 8 hyperlinks
Cells carrying OSC 8 hyperlink metadata SHALL be treated as links. Hovering any cell of a link SHALL underline every cell of the contiguous run on that row that carries the same URI, and SHALL show the pointer cursor. Leaving the link SHALL remove the underline and the pointer. A plain click on a link cell with no drag SHALL open the URI, but only when its scheme is allowed by the requirement `Opened links pass a scheme allowlist`.

#### Scenario: Hyperlinked cell renders underlined
- **WHEN** the pointer hovers a cell whose `hyperlink` field is present
- **THEN** that cell SHALL be rendered with an underline style
- **AND** cells of the same link SHALL NOT be underlined while no cell of the link is hovered

#### Scenario: Hover underlines the whole link run
- **GIVEN** row 3 holds the text `see docs here` and cells 4 to 7 carry the URI `https://example.com/docs`
- **WHEN** the pointer moves over the cell at column 5
- **THEN** cells 4, 5, 6 and 7 of row 3 SHALL be drawn underlined
- **AND** the canvas cursor SHALL be `pointer`

#### Scenario: Two adjacent links with different URIs underline separately
- **GIVEN** cells 0 to 2 carry `https://a.test` and cells 3 to 5 carry `https://b.test`
- **WHEN** the pointer moves over column 4
- **THEN** only cells 3 to 5 SHALL be underlined

#### Scenario: Leaving the link clears the underline
- **GIVEN** the pointer hovers a link run
- **WHEN** the pointer moves to a cell without a hyperlink
- **THEN** no cell SHALL be underlined by the link hover
- **AND** the canvas cursor SHALL be `default`

#### Scenario: Click opens the link
- **WHEN** the user clicks, without dragging, a cell whose URI is `https://example.com/docs`
- **THEN** the URL SHALL be opened with the system handler

#### Scenario: A file URI opens inside Nergal
- **GIVEN** a session whose directory is `/work/proj` and the file `/work/proj/src/a.ts` exists
- **WHEN** the user clicks a cell whose URI is `file:///work/proj/src/a.ts`
- **THEN** the file SHALL open in the right panel file view
- **AND** the OS handler SHALL NOT be called

### Requirement: Feature flag for migration
A config flag SHALL gate the new terminal path so both implementations can coexist during migration.

#### Scenario: Legacy path by default initially
- **WHEN** `experimental.wezterm_terminal` is absent or false
- **THEN** the legacy xterm.js-based terminal SHALL be used

#### Scenario: New path when flag is on
- **WHEN** `experimental.wezterm_terminal = true`
- **THEN** the new wezterm-term-based terminal SHALL be used
- **AND** no xterm.js code SHALL be loaded for that session

### Requirement: Wheel scrollback follows the terminal-emulator standard

In the primary screen, wheel input SHALL scroll the local scrollback at the terminal-emulator standard rate of 3 lines per wheel notch (one notch = 40 px of WebKitGTK pixel delta, or 1 unit in `DOM_DELTA_LINE` mode). Fractional deltas (hi-res wheels, touchpads) SHALL be accumulated across events rather than rounded per event, so no travel is lost.

#### Scenario: Discrete wheel notch scrolls 3 lines

- **WHEN** the user rolls a discrete mouse wheel one notch over the terminal in the primary screen
- **THEN** the viewport SHALL move 3 lines

#### Scenario: Hi-res wheel deltas accumulate

- **WHEN** a hi-res wheel emits several sub-line pixel deltas for a single notch
- **THEN** the fractional values SHALL accumulate in a remainder and the viewport SHALL move the same total distance as a discrete notch
- **AND** a direction change SHALL discard the leftover remainder

#### Scenario: Alt screen forwards wheel to the app

- **WHEN** the alternate screen is active (agent TUI, vim, less)
- **THEN** wheel events SHALL be forwarded to the running application via wezterm-term's mouse pipeline instead of scrolling local scrollback

### Requirement: Kitty keyboard protocol is advertised and tracked
The terminal SHALL answer the kitty keyboard query `ESC [ ? u` with `ESC [ ? <flags> u`, where `<flags>` is the current flag value of the screen in use (0 when nothing was pushed). It SHALL track `ESC [ > <flags> u` (push), `ESC [ < <n> u` (pop `n` entries, default 1) and `ESC [ = <flags> ; <mode> u` (set) per screen, so the main screen and the alternate screen keep separate stacks, and the alternate screen's stack SHALL be emptied whenever the alternate screen is entered or left. A full reset (`ESC c`) SHALL clear the stacks. Setting the environment variable `NERGAL_DISABLE_KITTY_KEYBOARD` to `1` for the Nergal process SHALL restore the previous behavior for sessions created afterwards: no answer to the query, pushes ignored and every key encoded by the legacy path. There SHALL be no user-facing setting: a config file that still carries the removed `terminal_kitty_keyboard` key SHALL be loaded with that key ignored.

#### Scenario: Session answers the Kitty query with zero flags
- **WHEN** a session built by the app's session builder receives `ESC[?u`
- **THEN** the terminal SHALL write exactly `ESC[?0u` to the PTY

#### Scenario: Push is reported by the query
- **GIVEN** the app wrote `ESC[>5u`
- **WHEN** the session receives `ESC[?u`
- **THEN** the terminal SHALL write exactly `ESC[?5u`

#### Scenario: Pop restores the previous flags
- **GIVEN** the app wrote `ESC[>1u` then `ESC[>5u`
- **WHEN** the app writes `ESC[<u` and the session receives `ESC[?u`
- **THEN** the terminal SHALL write exactly `ESC[?1u`

#### Scenario: The alternate screen has its own stack
- **GIVEN** the app wrote `ESC[?1049h` then `ESC[>1u`
- **WHEN** the app writes `ESC[?1049l` and the session receives `ESC[?u`
- **THEN** the terminal SHALL write exactly `ESC[?0u`

#### Scenario: Flags left on the alternate screen do not reach the next program
- **GIVEN** the app wrote `ESC[?1049h` then `ESC[>1u` and the program never popped
- **WHEN** the app writes `ESC[?1049h` again and the session receives `ESC[?u`
- **THEN** the terminal SHALL write exactly `ESC[?0u`

#### Scenario: Legacy config key is ignored
- **GIVEN** a saved config containing `"terminal_kitty_keyboard": true`
- **WHEN** the config is loaded and a session is built by the app's session builder
- **THEN** the load SHALL succeed
- **AND** the session SHALL answer `ESC[?u` with `ESC[?0u`

#### Scenario: Session does not answer the Kitty query
- **GIVEN** `NERGAL_DISABLE_KITTY_KEYBOARD=1` when the session is created (the kill switch)
- **WHEN** the session receives `ESC[>5u` and then `ESC[?u`
- **THEN** the terminal SHALL write nothing to the PTY
- **AND** Ctrl+Enter SHALL encode as it did before this change

#### Scenario: Full reset clears the stack
- **GIVEN** the app wrote `ESC[>5u`
- **WHEN** the session receives `ESC c` and then `ESC[?u`
- **THEN** the terminal SHALL write exactly `ESC[?0u`

### Requirement: Focus reporting
The terminal SHALL forward focus changes of its input surface to wezterm-term. wezterm-term SHALL emit a focus report only when the running app enabled DECSET 1004, and only when the focus state changes.

#### Scenario: Focus lost after DECSET 1004
- **GIVEN** the app wrote `ESC[?1004h`
- **WHEN** the terminal input surface loses focus
- **THEN** the PTY SHALL receive exactly `ESC[O`

#### Scenario: Focus gained after DECSET 1004
- **GIVEN** the app wrote `ESC[?1004h` and the terminal reported a focus loss
- **WHEN** the terminal input surface gains focus
- **THEN** the PTY SHALL receive exactly `ESC[I`

#### Scenario: No report without DECSET 1004
- **WHEN** the input surface loses and regains focus and the app never wrote `ESC[?1004h`
- **THEN** the PTY SHALL receive no bytes

#### Scenario: Focus taken back within 100 ms is not reported
- **GIVEN** the app wrote `ESC[?1004h`
- **WHEN** the input surface blurs and regains focus within 100 ms
- **THEN** the PTY SHALL receive no focus report

#### Scenario: Hiding a visible terminal reports focus loss
- **GIVEN** the app wrote `ESC[?1004h` in the visible terminal of a region
- **WHEN** another terminal becomes active in that region, the region is hidden, or its host is removed
- **THEN** the PTY of the hidden terminal SHALL receive `ESC[O`

#### Scenario: Repeated state is not reported twice
- **GIVEN** the app wrote `ESC[?1004h`
- **WHEN** a focus loss is forwarded twice in a row
- **THEN** the PTY SHALL receive `ESC[O` once

### Requirement: Middle and right buttons reach a mouse-tracking app
While the running app has mouse tracking enabled (DECSET 1000, 1002 or 1003) and the view sits at the live bottom (scroll offset 0), on the primary or the alternate screen, the canvas SHALL forward middle and right mouse button press and release events to wezterm-term, and a right click SHALL NOT open the webview context menu. Without mouse tracking, with the view scrolled back into history, or with Shift held, these buttons SHALL NOT be forwarded and the context menu SHALL NOT be suppressed. A context menu opened from the keyboard follows the same rule without the Shift exception for the Menu key (Shift+F10 carries Shift). The backend SHALL drop a button press while the primary screen is scrolled back, whatever the frontend sent, and SHALL still forward the release of a button pressed at the live bottom. Each grid update SHALL carry the current mouse-tracking state, and a change of that state SHALL produce a grid update even when nothing visible changed.

#### Scenario: Right click with SGR mouse mode
- **GIVEN** the app wrote `ESC[?1000h` and `ESC[?1006h`
- **WHEN** the user presses and releases the right button over cell column 4, row 2 (zero-based)
- **THEN** the PTY SHALL receive `ESC[<2;5;3M` followed by `ESC[<2;5;3m`

#### Scenario: Middle click with SGR mouse mode
- **GIVEN** the app wrote `ESC[?1000h` and `ESC[?1006h`
- **WHEN** the user presses and releases the middle button over cell column 4, row 2 (zero-based)
- **THEN** the PTY SHALL receive `ESC[<1;5;3M` followed by `ESC[<1;5;3m`

#### Scenario: Release outside the canvas
- **GIVEN** the user pressed the right button with mouse tracking on, at cell column 4, row 2
- **WHEN** the user releases the button with the pointer outside the canvas
- **THEN** the canvas SHALL forward the release at the press cell

#### Scenario: Focus loss while a button is held
- **GIVEN** the user pressed the right button with mouse tracking on
- **WHEN** the terminal reports a focus loss and then the user releases the button
- **THEN** the canvas SHALL NOT forward the release, because wezterm-term already sent one on focus loss

#### Scenario: Second press while one is held
- **GIVEN** the user holds the right button pressed with mouse tracking on
- **WHEN** the user presses the middle button
- **THEN** the canvas SHALL NOT forward the middle press

#### Scenario: Keyboard context menu over the terminal
- **GIVEN** the running app has mouse tracking enabled and the view sits at the live bottom, with focus in the terminal
- **WHEN** the user presses Shift+F10
- **THEN** no byte SHALL reach the PTY and the context menu SHALL NOT be suppressed
- **AND WHEN** the user presses the Menu key
- **THEN** no byte SHALL reach the PTY and the context menu SHALL be suppressed
- **AND** without mouse tracking the Menu key SHALL NOT suppress the context menu

#### Scenario: Mouse tracking on the primary screen
- **GIVEN** the app wrote `ESC[?1000h` and the alternate screen is not active
- **WHEN** the user presses the right button
- **THEN** the canvas SHALL invoke `terminal_mouse_button` and SHALL suppress the context menu

#### Scenario: Primary screen ignores middle and right
- **GIVEN** the alternate screen is not active and no mouse tracking mode is enabled
- **WHEN** the user presses the middle or right button
- **THEN** the canvas SHALL NOT invoke `terminal_mouse_button`

#### Scenario: Alternate screen without mouse tracking
- **GIVEN** the alternate screen is active and no mouse tracking mode is enabled
- **WHEN** the user presses the middle or right button
- **THEN** the canvas SHALL NOT invoke `terminal_mouse_button` and SHALL NOT suppress the context menu

#### Scenario: Scrolled-back primary screen does not forward
- **GIVEN** the app wrote `ESC[?1000h` on the primary screen and the user scrolled the view 30 lines into history
- **WHEN** the user presses the right button
- **THEN** the canvas SHALL NOT invoke `terminal_mouse_button` and SHALL NOT suppress the context menu

#### Scenario: Shift bypasses mouse reporting
- **GIVEN** the app wrote `ESC[?1000h`
- **WHEN** the user holds Shift and presses the right button
- **THEN** the canvas SHALL NOT invoke `terminal_mouse_button` and SHALL NOT suppress the context menu

#### Scenario: The backend drops a report from a scrolled-back view
- **GIVEN** the app wrote `ESC[?1000h` on the primary screen and the session view is scrolled 30 lines into history
- **WHEN** `terminal_mouse_button` arrives with a right-button press
- **THEN** the PTY SHALL receive no mouse report

#### Scenario: A release after scrolling still reaches the app
- **GIVEN** the app wrote `ESC[?1000h` and the user pressed the right button at the live bottom
- **WHEN** the view scrolls 30 lines into history and the release arrives
- **THEN** the PTY SHALL receive the release report

#### Scenario: Mouse tracking state in the snapshot
- **WHEN** the app writes `ESC[?1000h`, `ESC[?1002h` or `ESC[?1003h`
- **THEN** the grid snapshot SHALL report `mouse_tracking: true`
- **AND** after the matching `l` sequence (for example `ESC[?1000l`) it SHALL report `false`

#### Scenario: A mode switch without a redraw still updates the canvas
- **GIVEN** the differ already emitted an update and no row, cursor or title changes afterwards
- **WHEN** the app writes `ESC[?1000h`
- **THEN** the differ SHALL emit an update with `mouse_tracking: true`
- **AND** a following `ESC[?1000l` and `ESC[?1000h`, with no other change, SHALL each emit one update with the new value

#### Scenario: The update names the field mouseTracking
- **WHEN** an attached session receives `ESC[?1000h`
- **THEN** the JSON sent on its grid channel SHALL contain `"mouseTracking":true`

### Requirement: A paste body cannot end the bracketed paste
Every paste encoder (the agent delivery, and the bracketed and plain user paste) SHALL remove every bracketed-paste marker from the body; the bracketed ones do so before wrapping it, and the plain one after turning newlines into `\r`. It SHALL remove the 7-bit forms `ESC[200~` / `ESC[201~`. It SHALL also remove the code point U+009B followed by `200~` or `201~` (it reaches the PTY as the UTF-8 bytes `C2 9B`). It SHALL repeat the removal until no marker remains. Other escape sequences in the body SHALL stay unchanged.

#### Scenario: Embedded end marker
- **GIVEN** the app enabled bracketed paste, or the body is an agent delivery
- **WHEN** the body is `safe` + `ESC[201~` + `rm -rf ~` + `CR`
- **THEN** the PTY SHALL receive `ESC[200~safe` + `rm -rf ~` + `CR` + `ESC[201~`

#### Scenario: Marker rebuilt by a first removal
- **GIVEN** the app enabled bracketed paste, or the body is an agent delivery
- **WHEN** the body is `a` + `ESC[20` + `ESC[201~` + `1~b`
- **THEN** the PTY SHALL receive `ESC[200~ab ESC[201~` with no space

#### Scenario: Color sequences survive
- **GIVEN** the app enabled bracketed paste, or the body is an agent delivery
- **WHEN** the body is `ESC[31mred ESC[0m` with no spaces
- **THEN** the body SHALL reach the PTY unchanged between the markers

#### Scenario: Plain paste removes the same markers
- **GIVEN** the app has not enabled bracketed paste
- **WHEN** the user pastes `a` + U+009B + `201~b` + `ESC[20` + `ESC[201~` + `1~c`
- **THEN** the PTY SHALL receive `abc`

### Requirement: Terminal-generated sequences reach the PTY whole
The PTY writer that wezterm-term uses SHALL write each message completely, retrying short writes, under one lock acquisition.

#### Scenario: A failed write is logged
- **WHEN** the PTY writer returns an error for a wezterm-term message
- **THEN** the backend SHALL log a warning before returning the error

#### Scenario: Short writes do not truncate a mouse report
- **GIVEN** a PTY writer that accepts at most 3 bytes per write call
- **WHEN** wezterm-term writes the 9-byte report `ESC[<2;5;3m`
- **THEN** the PTY SHALL receive all 9 bytes in order

### Requirement: Color queries report the theme colors
The terminal SHALL answer `OSC 10 ; ?` with the foreground and `OSC 11 ; ?` with the background that the canvas paints for the active theme. When the theme changes, every live session whose application has not forked its palette SHALL answer the new colors without a restart. Until the frontend reports colors, the terminal SHALL answer wezterm's default palette. Any set of `OSC 4`, `OSC 10`, `OSC 11`, `OSC 12`, `OSC 17` or `OSC 19` by an application forks the palette of that session, so from then on that session SHALL keep answering `OSC 10` and `OSC 11` with its forked colors across theme switches, until the application resets it (see "The ANSI palette follows the theme").

#### Scenario: Light theme reports a white background
- **GIVEN** the frontend reported foreground `#18181b` and background `#ffffff`
- **WHEN** a session receives `ESC ] 11 ; ? ESC \`
- **THEN** it answers `ESC ] 11 ; rgb:ffff/ffff/ffff ESC \`

#### Scenario: Theme switch reaches a live session
- **GIVEN** a live session after the frontend reported background `#ffffff`
- **WHEN** the frontend reports background `#09090b`
- **THEN** the same session answers `OSC 11` with `rgb:0909/0909/0b0b`

#### Scenario: Colors set by an application keep precedence
- **GIVEN** the frontend reported background `#ffffff` and the application sent `ESC ] 11 ; rgb:1111/2222/3333 ESC \`
- **WHEN** the frontend reports background `#09090b` and the session receives `OSC 11 ; ?`
- **THEN** it answers `rgb:1111/2222/3333`

#### Scenario: Default cells stay unresolved
- **GIVEN** the frontend reported colors
- **WHEN** the session snapshots a cell with default colors
- **THEN** the cell's `fg` and `bg` are absent, so the canvas paints the theme

#### Scenario: Colors are normalized before they are sent
- **WHEN** the theme token is `#fff`, `#FFFFFF` or `rgb(255, 255, 255)`
- **THEN** the frontend sends the RGB triple `[255, 255, 255]`
- **AND** a token it cannot parse sends nothing

### Requirement: Synchronized output holds the frame
`TerminalSession` SHALL track DEC private mode 2026 from the bytes it parses: `CSI ? 2026 h` turns it on, and `CSI ? 2026 l` or `ESC c` turn it off, also when a sequence is split across chunks at any byte. A repeated `h` SHALL NOT restart the hold. While the mode is on, the emitter SHALL NOT send a grid update. It SHALL send one when the mode turns off, or 150 ms after the mode turned on, whichever comes first. After the cap, output SHALL flow unheld until the mode turns off and on again.

#### Scenario: Frame split across chunks is sent whole
- **GIVEN** an attached renderer
- **WHEN** the session parses `CSI ? 2026 h`, then `AAA` in one chunk and `BBB` plus `CSI ? 2026 l` in a later chunk 20 ms after it
- **THEN** the renderer receives no update that contains `AAA` without `BBB`

#### Scenario: Unclosed frame is sent after the timeout
- **GIVEN** an attached renderer
- **WHEN** the session parses `CSI ? 2026 h` and `AAA`, and nothing else
- **THEN** the renderer receives an update with `AAA` no earlier than 140 ms and no later than 600 ms after `h`

#### Scenario: Sequence split at any byte
- **WHEN** the session parses `ESC [ ? 2026 h` split into two chunks at each of its 7 inner positions
- **THEN** the mode is on after the second chunk every time

#### Scenario: Closing the mode flushes promptly
- **GIVEN** an attached renderer and the mode on with `AAA` pending
- **WHEN** the session parses `CSI ? 2026 l`
- **THEN** the renderer receives the update less than 100 ms later

#### Scenario: A repeated h does not extend the hold
- **WHEN** the session parses `CSI ? 2026 h`, then `CSI ? 2026 h` again 100 ms later
- **THEN** `sync_output_since` still reports the first instant

#### Scenario: Output without the mode is unchanged
- **WHEN** the session parses `hello` with the mode off
- **THEN** the renderer receives the update less than 200 ms later

### Requirement: Pixel geometry reaches the emulator and the PTY

The backend SHALL give the wezterm-term emulator and the PTY the canvas size in device pixels: `pixel_width = cols × cell width` and `pixel_height = rows × cell height`. The frontend SHALL gate each call on the last size it requested, recorded when the call is sent, and SHALL forget that record only when the failed call is still the latest request. The frontend SHALL send that size after it spawns or re-attaches a session terminal or a quake shell, when it resizes one, and when the cell size changes while the column and row counts stay the same. After such a cell size change, the canvas backing width SHALL equal the `pixel_width` sent, and the backing height SHALL equal the `pixel_height` sent.

#### Scenario: Spawn with pixel geometry
- **GIVEN** a session terminal spawned with 80 columns, 24 rows, `pixel_width` 800 and `pixel_height` 480
- **WHEN** the app writes `CSI 14 t`
- **THEN** the emulator SHALL answer `ESC [ 4 ; 480 ; 800 t`
- **AND** the PTY window size SHALL report `ws_xpixel` 800 and `ws_ypixel` 480

#### Scenario: Cell size report follows the geometry
- **GIVEN** a session terminal with 80 columns, 24 rows, `pixel_width` 800 and `pixel_height` 480
- **WHEN** the app writes `CSI 16 t`
- **THEN** the emulator SHALL answer `ESC [ 6 ; 20 ; 10 t`

#### Scenario: Resize carries the new geometry
- **GIVEN** a session terminal with 80 columns and 24 rows
- **WHEN** the frontend resizes it to 100 columns, 30 rows, `pixel_width` 1000 and `pixel_height` 600
- **THEN** `CSI 14 t` SHALL answer `ESC [ 4 ; 600 ; 1000 t`
- **AND** the PTY window size SHALL report `ws_xpixel` 1000 and `ws_ypixel` 600

#### Scenario: A resize with an unchanged size changes nothing
- **GIVEN** a session terminal at 80 columns, 24 rows, `pixel_width` 800 and `pixel_height` 480, where the app set a scroll region with `CSI 5 ; 10 r`
- **WHEN** the frontend resizes it to the same 80 columns, 24 rows, 800 and 480
- **THEN** the backend SHALL NOT resize the PTY master, so the child gets no `SIGWINCH`
- **AND** the backend SHALL NOT resize the emulator, so the scroll region of rows 5 to 10 stays in effect

#### Scenario: A cell size change resends the geometry and resizes the canvas
- **GIVEN** a terminal at 80 columns and 24 rows with a cell of 9 × 18 device pixels
- **WHEN** the font changes to a cell of 10 × 20 device pixels and the column and row counts stay at 80 and 24
- **THEN** the frontend SHALL call `resize_session_terminal` with 80 columns, 24 rows, `pixel_width` 800 and `pixel_height` 480
- **AND** the canvas backing size SHALL be 800 × 480, taken from the same geometry function

#### Scenario: An unchanged geometry sends nothing
- **GIVEN** a terminal that last sent 80 columns, 24 rows, 800 and 480
- **WHEN** `fit` runs again with the same container size and the same cell
- **THEN** the frontend SHALL NOT call `resize_session_terminal`

#### Scenario: A failed resize is sent again
- **GIVEN** a terminal whose last `resize_session_terminal` call with 80 columns, 24 rows, 800 and 480 was rejected
- **WHEN** `fit` runs again with the same container size and the same cell
- **THEN** the frontend SHALL call `resize_session_terminal` again with the same values

#### Scenario: Answers that resolve out of order never leave a stale size
- **GIVEN** a terminal that sent a resize to 100 columns and then a resize to 90 columns, both still pending
- **WHEN** `fit` computes 100 columns again before either call resolves
- **THEN** the frontend SHALL call `resize_session_terminal` with 100 columns, because the last requested size is 90

#### Scenario: A failure does not clear a newer request
- **GIVEN** a terminal that requested 100 columns and then 90 columns
- **WHEN** the 100-column call is rejected after the 90-column call was sent
- **THEN** the last requested size SHALL stay at 90 columns

#### Scenario: The post-spawn resize uses the current size
- **GIVEN** a terminal that spawned with 80 columns and 24 rows, and `fit` moved it to 100 columns and 30 rows while the spawn was pending
- **WHEN** the spawn resolves
- **THEN** the post-spawn `resize_session_terminal` call SHALL carry 100 columns and 30 rows

#### Scenario: Re-attaching to a live PTY applies the current geometry
- **GIVEN** a live session PTY created with no pixel size
- **WHEN** the frontend re-attaches to it with 80 columns, 24 rows and a cell of 10 × 20 device pixels
- **THEN** the frontend SHALL call `resize_session_terminal` with `pixel_width` 800 and `pixel_height` 480

### Requirement: The emulator never gets less than one pixel per cell

The backend SHALL clamp every pixel size it gives the emulator and the PTY. When the caller sends no pixel size for an axis, or a value smaller than the column count (width) or the row count (height), the backend SHALL use a fallback cell of 8 × 16 device pixels for that axis. The result SHALL saturate at 65 535 instead of overflowing. As a result, the pixel geometry Nergal provides can never cause a division by zero while wezterm-term places an inline image.

#### Scenario: Zero columns or rows are rejected
- **GIVEN** a live session terminal
- **WHEN** `resize_session_terminal` arrives with 0 columns or 0 rows
- **THEN** the backend SHALL return an error and leave the PTY and the emulator unchanged

#### Scenario: Missing geometry uses the fallback cell
- **GIVEN** a session terminal spawned with 80 columns and 24 rows and no pixel size
- **WHEN** the app writes `CSI 14 t`
- **THEN** the emulator SHALL answer `ESC [ 4 ; 384 ; 640 t`

#### Scenario: Geometry below one pixel per cell uses the fallback cell
- **GIVEN** a session terminal with 80 columns and 24 rows
- **WHEN** it is resized with `pixel_width` 0 and `pixel_height` 10
- **THEN** `CSI 14 t` SHALL answer `ESC [ 4 ; 384 ; 640 t`

#### Scenario: A huge column count saturates
- **GIVEN** a clamp request with 9000 columns, 24 rows and no pixel size
- **WHEN** the backend computes the geometry
- **THEN** `pixel_width` SHALL be 65 535 and `pixel_height` SHALL be 384

#### Scenario: Sixel image on a terminal created without pixel geometry
- **GIVEN** a session terminal with 80 columns and 24 rows and no pixel size
- **WHEN** the app writes a 64 × 48 sixel image
- **THEN** the emulator SHALL not panic
- **AND** the next grid snapshot SHALL return 24 rows

#### Scenario: iTerm2 image with less than one pixel per cell
- **GIVEN** a session terminal resized to 80 columns, 24 rows, `pixel_width` 10 and `pixel_height` 10
- **WHEN** the app writes an OSC 1337 `File=inline=1` sequence that carries a 64 × 48 PNG
- **THEN** the emulator SHALL not panic
- **AND** the next grid snapshot SHALL return 24 rows

### Requirement: Grid rows carry inline image placements
Each `GridRow` of a `GridUpdate` SHALL list the image runs it shows, read from the wezterm-term cell attributes of that visible line and from its kitty placeholder cells (requirement "Placeholder cells draw kitty image tiles"). A run SHALL be a maximal sequence of adjacent cells that show contiguous slices of the same image at the same `z`. A run SHALL carry the image hash (hex SHA-256 from wezterm), the first column, the cell span, the source rectangle as fractions of the image (`u0`, `v0`, `u1`, `v1`), the padding in pixels as wezterm reports it (left and top of every cell, right of the last cell, bottom of the last row), and `z`; cells merge into a run only when their left and top padding match. `col` is the terminal column. A row without images SHALL carry no image field. A change in a row's runs SHALL make the differ resend that row.

#### Scenario: Sixel image becomes placements
- **GIVEN** an 80x24 terminal with 800x480 pixel geometry (10x20 px cells)
- **WHEN** the app writes a 64x48 sixel image at column 0 of row 0
- **THEN** rows 0, 1 and 2 each carry one run with column 0 and span 7
- **AND** row 0's run has `v0` = 0 and row 2's run has `v1` = 1

#### Scenario: iTerm2 image becomes placements
- **GIVEN** the same terminal
- **WHEN** the app writes an OSC 1337 `File=inline=1` PNG of 64x48 pixels at the cursor
- **THEN** the covered rows carry runs whose hash matches the image fetched by `terminal_image`

#### Scenario: Overwriting the cells removes the placement
- **GIVEN** row 0 shows an image run
- **WHEN** the app clears the screen (`ESC[2J`) or prints text over every covered cell
- **THEN** the next grid update resends row 0 without image runs

#### Scenario: Image rows resend when only the image changes
- **GIVEN** the differ has emitted a row showing image A
- **WHEN** the app replaces it with image B of the same size and the text is unchanged
- **THEN** the next grid update includes that row with image B's hash

#### Scenario: A placeholder row resends when its image arrives
- **GIVEN** the differ has emitted a row of placeholder cells for image 42 while the store holds no image 42
- **WHEN** the app transmits image 42 with `a=T,U=1` and the text is unchanged
- **THEN** the next grid update includes that row with image 42's runs

### Requirement: Image bytes are fetched once per terminal
The backend SHALL keep, per terminal, a registry from image hash to the image data that visible rows reference (wezterm's images and the virtual images Nergal keeps), without extending the image's lifetime. A command `terminal_image(session_id, hash)` SHALL return that image as a raw IPC response that the frontend receives as bytes (an `ArrayBuffer`, never a JSON array): a header of 1 kind byte (0 = RGBA pixels, 1 = encoded file, 2 = animated RGBA frames), a little-endian u32 width and a little-endian u32 height (the image's pixel size for all kinds), then the bytes. For kind 2 the bytes are a little-endian u32 frame count N, then N full-canvas RGBA frames of width × height × 4 bytes each, then N little-endian u32 frame delays in milliseconds. N SHALL be at most 1000, and the animation's size, (width × height × 4 + 4) × N, SHALL be at most 100,000,000 bytes. Image bytes SHALL never be part of a `GridUpdate`. It SHALL return an error for an unknown or malformed hash and for an image no longer held by the emulator or by Nergal's virtual image store. It SHALL NOT block the main thread or hold the global PTY maps while it copies or decodes bytes.

#### Scenario: Fetch a sixel image
- **GIVEN** a visible row shows a 64x48 sixel image with hash H
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the response starts with kind 0, width 64 and height 48, followed by 12288 RGBA bytes

#### Scenario: Fetch an iTerm2 PNG
- **GIVEN** a visible row shows an iTerm2 PNG with hash H
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the response starts with kind 1, width 64 and height 48, and is followed by the PNG file bytes

#### Scenario: Unknown hash
- **WHEN** the frontend calls `terminal_image(session, H)` for a hash no visible row has shown
- **THEN** the command returns an error and no bytes

#### Scenario: Fetch a virtual image
- **GIVEN** a visible placeholder row shows image 42, sent as 20x40 RGB (`f=24`) with `a=T,U=1`, with hash H
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the response starts with kind 0, width 20 and height 40, followed by 3200 RGBA bytes

#### Scenario: Fetch a virtual PNG

- **GIVEN** a visible placeholder row shows image 42, sent as a 20x40 PNG (`f=100`) with `a=T,U=1`, with hash H
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the response starts with kind 1, width 20 and height 40, followed by the PNG file bytes

#### Scenario: A deleted virtual image is no longer served
- **GIVEN** a visible placeholder row showed image 42 with hash H
- **WHEN** the app deletes image 42 with `a=d,d=I,i=42` and the frontend then calls `terminal_image(session, H)`
- **THEN** the command returns an error and no bytes

#### Scenario: Fetch an animated GIF
- **GIVEN** a visible row shows an iTerm2 GIF of 64x48 pixels with 3 frames and delays of 100, 200 and 300 ms, with hash H
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the response starts with kind 2, width 64 and height 48
- **AND** the next bytes are the frame count 3
- **AND** 3 × 12288 RGBA bytes follow
- **AND** the delays 100, 200 and 300 follow the frames

### Requirement: The backend narrows encoded formats before WebKit
`terminal_image` SHALL serve an encoded file as kind 1 only when its magic bytes are PNG, JPEG or GIF, except that a GIF with two or more frames SHALL be decoded in the backend and served as kind 2. It SHALL serve a GIF as kind 1 (its first frame shows, as before this change) when it has more than 1000 frames, when its decoded frames and delays, (width × height × 4 + 4) × frames, would exceed 100,000,000 bytes, and when the backend decoder fails for any reason, including a frame larger than the decoder's own memory limit. A GIF whose decoder fails after two or more complete frames SHALL be served as kind 2 with those frames when the file ends exactly between blocks (only the trailer is missing), and as kind 1 when it is cut inside a block or when fewer than two frames are complete. The backend SHALL NOT decode a GIF again after it fell back to kind 1: it SHALL remember up to 256 such content hashes and serve kind 1 for them without decoding. The backend SHALL serve kind 1 without decoding any frame when two frames of the image, 2 × (width × height × 4 + 4) bytes, would exceed 100,000,000 bytes. It SHALL stop decoding as soon as a limit is crossed. It SHALL decode a single-frame GIF no further than its first frame, and it SHALL serve it as kind 1. It SHALL decode a TIFF (which `chafa -f iterm` sends), BMP or WebP in the backend and serve it as kind 0 RGBA, refusing, before the pixels are decoded, an image whose width × height × 4 exceeds 100,000,000 bytes (wezterm's per-image cap, so nothing wezterm placed is refused), and bounding the decoder's working memory at 300,000,000 bytes. Any other encoded format, and a file it cannot decode, SHALL return an error. At most 2 backend decodes SHALL run at once across the app; a further fetch waits for a free slot.

#### Scenario: Fetch an iTerm2 TIFF
- **GIVEN** a visible row shows an iTerm2 TIFF of 64x48 pixels with hash H
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the response starts with kind 0, width 64 and height 48, followed by 12288 RGBA bytes

#### Scenario: Unsupported encoded format
- **GIVEN** a visible row shows an iTerm2 image whose bytes are not PNG, JPEG or GIF and that the backend cannot decode
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the command returns an error and the cells show text only

#### Scenario: JPEG and GIF stay encoded
- **GIVEN** visible rows show an iTerm2 64x48 JPEG with hash J and an iTerm2 64x48 single-frame GIF with hash G, neither downscaled
- **WHEN** the frontend calls `terminal_image` for J and for G
- **THEN** each response starts with kind 1, width 64 and height 48, followed by the file bytes

#### Scenario: Other encoded formats are refused
- **GIVEN** a visible row shows an iTerm2 image in a format other than PNG, JPEG, GIF, TIFF, BMP or WebP (for example a binary PNM)
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the command returns an error

#### Scenario: A large single-strip TIFF decodes
- **GIVEN** a visible row shows a deflate-compressed 5000x5000 RGB TIFF written as one strip, placed at its native pixel size
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the response starts with kind 0, width 5000 and height 5000, followed by 100,000,000 RGBA bytes

#### Scenario: Fetch an iTerm2 WebP
- **GIVEN** a visible row shows an iTerm2 64x48 WebP with hash H
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the response starts with kind 0, width 64 and height 48, followed by 12288 RGBA bytes

#### Scenario: Backend decodes are bounded
- **GIVEN** both backend decode slots are taken
- **WHEN** a fetch of a visible TIFF starts
- **THEN** it does not complete while both slots stay taken
- **AND** it completes with kind 0 once a slot frees

#### Scenario: An oversized animation falls back to kind 1
- **GIVEN** a visible row shows an iTerm2 GIF of 2000x2000 pixels with 10 frames, whose decoded frames total 160,000,000 bytes
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the response starts with kind 1, followed by the file bytes
- **AND** the canvas shows the first frame

#### Scenario: Too many frames fall back to kind 1
- **GIVEN** a visible row shows an iTerm2 1x1 GIF with 1001 frames
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the response starts with kind 1, followed by the file bytes
- **AND** the backend stops decoding after frame 1001

#### Scenario: A GIF the decoder rejects falls back to kind 1
- **GIVEN** a visible row shows an iTerm2 GIF that is cut inside a block of its second or third frame, or whose frame is 3600x3600 pixels
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the response starts with kind 1, followed by the file bytes
- **AND** the command returns no error

#### Scenario: A GIF missing only its trailer animates its frames
- **GIVEN** a visible row shows an iTerm2 GIF of 3 frames whose final trailer byte 0x3B is removed
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the response starts with kind 2 and the frame count 3

#### Scenario: A GIF that fell back to the still is not decoded again
- **GIVEN** a GIF cut inside its second frame was already served as kind 1
- **WHEN** the frontend calls `terminal_image(session, H)` again for the same image
- **THEN** the response starts with kind 1
- **AND** the backend decodes no frame

#### Scenario: Animation decodes share the decode slots
- **GIVEN** 2 backend decodes are running
- **WHEN** the frontend fetches an animated GIF
- **THEN** the fetch waits for a free slot before it decodes the frames

### Requirement: The frontend bounds image fetches
Each terminal's image cache SHALL keep at most 2 `terminal_image` fetches in flight; a further hash that a row references SHALL wait and start when a fetch settles, without a new grid update. The count SHALL include requests still running from before a release of the cache's bitmaps, so hiding and showing a terminal never stacks more than 2 requests. A queued hash that no current row references when a slot frees SHALL be dropped instead of fetched. A response that is not bytes, or an error whose message names an unsupported image format, SHALL be permanent for that hash, and the first non-bytes response of each cache SHALL be reported once on the console.

#### Scenario: Third fetch waits for a slot
- **GIVEN** a cache with fetches of A and B in flight
- **WHEN** a row references C
- **THEN** no fetch of C starts until A or B settles
- **AND** once A settles, the fetch of C starts and C is drawn when decoded

#### Scenario: Requests from before a release still count
- **GIVEN** a cache with fetches of A and B in flight
- **WHEN** the terminal is hidden (bitmaps released) and shown again, and a row references C
- **THEN** no fetch of C starts until A or B settles

#### Scenario: A queued hash that left the screen is not fetched
- **GIVEN** fetches of A and B in flight and C and D queued
- **WHEN** a grid update leaves only D referenced, and A settles
- **THEN** D is fetched and C is not

#### Scenario: Unsupported format is not retried
- **GIVEN** the fetch of H fails with an unsupported image format error
- **WHEN** later grid updates still reference H
- **THEN** no second fetch of H is made

#### Scenario: A non-bytes response is reported once
- **GIVEN** the transport returns a JSON number array instead of bytes for A and for B
- **THEN** A and B are permanent failures, their cells show text, and one console warning is written

### Requirement: The canvas draws inline images
The canvas SHALL draw each image run of a painted row inside its cells: the source rectangle of the decoded image, scaled to the run's cell rectangle minus its padding, after the row's background and glyphs and before the selection and the cursor. The frontend SHALL fetch an image the first time a row references its hash, decode it without blocking the paint loop, and repaint the rows that reference it once the bitmap is ready. A row whose image is pending or failed SHALL paint its text only. A GIF with two or more frames (kind 2) SHALL animate in the terminal of every visible session pane and in quake shells: each frame shows for its own delay, with a delay of 10 ms or less shown for 100 ms, and the animation loops until it stops. Each frame change SHALL repaint only the rows that reference the image, and SHALL repaint the selection tint and the cursor only on those rows, so a selected row outside the image never gains tint from a frame change. The animation SHALL stop, and its timer SHALL be cleared, when no painted row references the image (it left the viewport or was deleted), when its terminal is hidden (another session or shell shown in its place, its pane closed, or the quake overlay closed) and when the window is hidden or minimized. It SHALL resume from the frame it stopped on when the image is painted again, as long as its bitmaps stay cached. When the cache drops or releases the animation, including a terminal hide, its frame position is forgotten and the next playback starts at frame 1. After a pause, the next frame SHALL be due one delay after the resume, with no burst of late frames. A single-frame GIF and every other format SHALL draw as before. This SHALL apply to the terminal of every visible session pane, focused or not, and to quake shells, live and scrolled into history.

#### Scenario: Image appears after decode
- **GIVEN** a grid update brings a row with an unseen hash H
- **WHEN** the row paints before H is decoded
- **THEN** the row shows its text only
- **AND** when the bitmap for H is ready, the row repaints with the image

#### Scenario: One fetch per image per terminal
- **GIVEN** a terminal has fetched H
- **WHEN** later grid updates reference H again, including after a scroll
- **THEN** no second `terminal_image` call for H is made while H is cached

#### Scenario: Images scroll with their lines
- **GIVEN** a primary-screen image is 5 rows above the viewport top in the scrollback
- **WHEN** the user scrolls up 5 rows
- **THEN** the image is drawn in the rows it occupies

#### Scenario: A GIF animates with its frame timings
- **GIVEN** a visible row shows a 3-frame GIF with delays of 100, 200 and 300 ms
- **WHEN** 650 ms pass after the first frame draws
- **THEN** the canvas has drawn frames 1, 2, 3 and 1 again, with frame 2 at 100 ms, frame 3 at 300 ms and frame 1 at 600 ms

#### Scenario: A quake shell animates too
- **GIVEN** a quake shell shows the 3-frame GIF with the quake overlay open
- **WHEN** the delays elapse
- **THEN** the quake canvas draws the frames in order

#### Scenario: A frame change repaints only the covered rows
- **GIVEN** a GIF covers rows 4 to 7 of a 24-row terminal
- **WHEN** the animation advances one frame
- **THEN** rows 4 to 7 repaint
- **AND** no other row repaints

#### Scenario: The animation stops when the image leaves the viewport
- **GIVEN** an animated GIF is playing
- **WHEN** the user scrolls so that no visible row references its hash
- **THEN** no further frame timer fires
- **AND** scrolling back resumes the animation from the frame it stopped on

#### Scenario: The animation stops when the terminal is hidden
- **GIVEN** an animated GIF is playing in a session terminal
- **WHEN** the user switches its pane to another session, closes its pane, or closes the quake overlay for a quake shell
- **THEN** its frame timer is cleared and the cache releases its frames
- **AND** showing the terminal again fetches the image and restarts the animation at frame 1

#### Scenario: The animation stops when the window is hidden
- **GIVEN** an animated GIF is playing on frame 2
- **WHEN** the document becomes hidden, or the Tauri window reports minimized
- **THEN** no frame timer fires
- **AND** when the window is shown again the animation continues from frame 2 with the next change due one delay later
- **AND** a window focus or resize event with the window not minimized restarts the animation even when `document.hidden` still reads true

#### Scenario: Selection tint does not accumulate
- **GIVEN** rows 2 to 10 are selected and a GIF covers rows 4 to 7
- **WHEN** 100 frame changes happen
- **THEN** the pixels of rows 2, 3 and 8 to 10 equal their pixels before the first frame change

#### Scenario: A pause does not burst frames
- **GIVEN** a GIF with 100 ms delays is paused for 5 s
- **WHEN** it resumes
- **THEN** it draws one frame at once and the next frame 100 ms later

#### Scenario: A still GIF keeps today's behavior
- **GIVEN** a visible row shows a single-frame GIF
- **WHEN** the row paints
- **THEN** the canvas draws the image once and starts no timer

#### Scenario: A GIF animates in a pane that is not focused
- **GIVEN** two panes hold `s1` and `s2`, pane 1 is focused, and a visible row of `s2` shows a 3-frame GIF with delays of 100, 200 and 300 ms
- **WHEN** 650 ms pass after the first frame draws
- **THEN** the canvas of `s2` has drawn frames 1, 2, 3 and 1 again
- **AND** an image run of `s2` is drawn in its cells although `s2` is not the focused session

#### Scenario: Closing a pane stops the GIF animation of its session
- **GIVEN** a 3-frame GIF is playing in `s2`, shown in pane 2 of `[s1, s2]`
- **WHEN** the user closes pane 2 with `leader u`
- **THEN** the frame timer of `s2` is cleared and the cache releases its frames
- **AND** opening `s2` again in a pane restarts the animation at frame 1

### Requirement: Each terminal caps its decoded images
Each terminal's frontend image cache SHALL hold at most 256 MB of decoded image data, counted as width × height × 4 bytes per bitmap, and (width × height × 4 + 4) × frame count for an animated image (frames plus delays), from the response header, reserved when its decode starts and released if the decode fails. When an insertion exceeds the budget, the cache SHALL drop the least recently drawn images until it fits, releasing their bitmaps, but SHALL NOT drop an image that a current row references; the cache may exceed the budget while referenced images alone exceed it. A decode failure SHALL be permanent for that hash; a fetch failure SHALL be retried at most twice, at most once per grid update. With 512 MB or more held (decoded plus reserved), the cache SHALL NOT start decoding a new image even when a row references it; while another decode is in flight, it SHALL NOT start one that would take the total past 512 MB. Such an image's cells show text until the cache shrinks. A single decode started below the ceiling may cross it by at most one image (wezterm caps one image at 100 MB). A dropped image's cells SHALL show text only until a row referencing it is painted again, which fetches it again. A terminal that is hidden (another session or shell shown in its place) SHALL release its bitmaps and fetch them again when shown. An animated image SHALL be one cache entry: it is evicted, released and retried as a whole, and dropping or releasing it clears its frame timer and its frame position. Closing a terminal, including a quake shell, SHALL release all its bitmaps, and afterwards a completing fetch SHALL skip the decode and a completing decode SHALL release its bitmap, both without drawing.

#### Scenario: Budget evicts the least recently drawn image
- **GIVEN** a cache with a 256 MB budget holding images A (drawn first) and B (drawn later), 100 MB each, neither referenced by a current row
- **WHEN** image C of 100 MB is decoded
- **THEN** A is dropped and B and C stay

#### Scenario: Concurrent decodes count toward the ceiling
- **GIVEN** a cache holding 500 MB of referenced images
- **WHEN** two referenced 10 MB images finish fetching before either decode resolves
- **THEN** only the first is decoded and the second waits for room

#### Scenario: Hidden terminal releases its images
- **GIVEN** a terminal showing an image
- **WHEN** the user switches to another session
- **THEN** the hidden terminal's bitmaps are released
- **AND** switching back fetches and draws the image again

#### Scenario: Referenced images are never evicted
- **GIVEN** rows reference images A and B of 150 MB each, both cached
- **WHEN** a 10 MB image C, also referenced, finishes decoding during an update that repaints none of A's or B's rows
- **THEN** A, B and C stay cached
- **AND** once A is no longer referenced, the next insertion drops A

#### Scenario: Evicted image is fetched again when it comes back
- **GIVEN** image A was dropped by the budget
- **WHEN** a row referencing A is painted
- **THEN** the frontend fetches A again and draws it once decoded

#### Scenario: Animation frames count toward the budget
- **GIVEN** a cache with a 256 MB budget holding an unreferenced 100 MB image A
- **WHEN** a referenced animated GIF of 1000x1000 pixels with 24 frames (96,000,096 bytes) is fetched, and a referenced 100 MB image B follows
- **THEN** the cache counts the GIF as 96,000,096 bytes when its decode starts
- **AND** A is dropped when B is inserted, because 296 MB would pass the budget

#### Scenario: An evicted animation releases all its frames
- **GIVEN** an unreferenced animated image is the least recently drawn entry
- **WHEN** a new insertion needs its bytes
- **THEN** the cache closes every frame bitmap of the animation and subtracts its full size

### Requirement: The emulator answers the OSC 7501 query

The emulator SHALL answer the Program Status Protocol query `ESC ] 7501 ; ? <terminator>` (terminator BEL or ST) by writing `ESC ] 7501 ; ? ESC \` to the PTY, in every terminal Nergal runs. The answer SHALL reach the PTY before any answer that wezterm writes for queries that follow the OSC 7501 query in the same PTY read, because Claude Code treats the protocol as unsupported when its DA1 answer arrives first. The query SHALL also be recognized when it is split across two PTY reads.

#### Scenario: Query is answered

- **WHEN** the PTY output carries `ESC ] 7501 ; ? ESC \`
- **THEN** the emulator SHALL write exactly `ESC ] 7501 ; ? ESC \` to the PTY

#### Scenario: Answer precedes the DA1 answer

- **WHEN** one PTY read carries `ESC ] 7501 ; ? ESC \` followed by `ESC [ c`
- **THEN** the bytes written to the PTY SHALL start with `ESC ] 7501 ; ? ESC \` and be followed by the DA1 answer `ESC [ ? 65 ; 4 ; 6 ; 18 ; 22 c`

#### Scenario: Split query is answered

- **WHEN** one PTY read ends with `ESC ] 75` and the next starts with `01 ; ? BEL`
- **THEN** the emulator SHALL write `ESC ] 7501 ; ? ESC \` to the PTY once

#### Scenario: A status report is not a query

- **WHEN** the PTY output carries `ESC ] 7501 ; state=working ESC \`
- **THEN** the emulator SHALL write nothing to the PTY

### Requirement: OSC 7501 sequences are never drawn

The emulator SHALL consume OSC 7501 queries and reports without drawing any of their bytes in the grid, and SHALL leave the cursor where it was.

#### Scenario: Report leaves the grid unchanged

- **GIVEN** the cursor is at column 0 of an empty row
- **WHEN** the PTY output carries `ESC ] 7501 ; state=blocked:kind=question:msg=SGk= ESC \` followed by `ok`
- **THEN** the row SHALL read `ok` starting at column 0

### Requirement: Nergal parses the PTY output and applies the actions

The system SHALL parse every terminal's PTY output with its own termwiz parser, from the same wezterm revision as the emulator, and SHALL apply the resulting actions to the emulator with `perform_actions`. Every action other than a kitty graphics action SHALL be applied unchanged and in order, with one addition: after a sixel image that ends with a graphics newline, one line feed follows it (requirement "A sixel image that ends with a graphics newline moves the cursor one row lower"). The emulator's own byte parser SHALL NOT be used, so the kitty gate and the emulator never disagree on where a sequence starts or ends.

#### Scenario: Ordinary output is unchanged

- **WHEN** the PTY output carries `hello`, `ESC [ 31 m`, `world` and `ESC ] 0 ; title BEL`
- **THEN** the grid and the title SHALL be the same as with the emulator's own parser

#### Scenario: A sequence split across reads is parsed once

- **WHEN** one PTY read ends with `ESC [ 3` and the next starts with `1 m red`
- **THEN** `red` SHALL be printed in red

### Requirement: Only safe kitty graphics actions reach the emulator

The system SHALL drop every parsed kitty graphics action except these, under these conditions:
- a transmission (`a=t` or `a=T`) with direct data, no compression, format 24-bit RGB, 32-bit RGBA or no format (RGBA), width and height each between 1 and 4096, no image number, and exactly width × height × bytes-per-pixel decoded bytes;
- a placement (`a=T`, or `a=p` with an image id of at least 1 and no image number), with explicit columns between 1 and the terminal's columns, explicit rows between 1 and the terminal's rows, the source rectangle starting at the image origin (`x` and `y` absent or 0), and explicit width and height above zero when given;
- a delete of all images or of one image by id (`a=d` with `d=a`, `d=A`, `d=i` or `d=I`).
An `a=T` or `a=p` with `U=1` SHALL never reach the emulator; it is handled by requirement "Nergal keeps kitty virtual placements". Queries (`a=q`), animation frames (`a=f`), frame composition (`a=c`), other media, compression, PNG (accepted only for virtual images), other formats and other delete variants SHALL be dropped; a query may be answered by Nergal itself (requirement "Nergal answers the kitty graphics query"). Every forwarded action SHALL be applied with quiet verbosity, so the emulator never writes a kitty reply to the PTY. Every forwarded placement and delete SHALL carry no placement id, so the emulator holds at most one placement per image id and a placement over cells that already hold images never copies those images again. The gate SHALL forward every transmission with its decoded bytes, decoding with the emulator's own base64 rules: the standard alphabet, required padding, and ignored trailing bits, which `chafa` emits. It SHALL collect the chunks of a chunked transmission, decoding each chunk, and SHALL forward one complete transmission, or drop it whole; a continuation chunk SHALL carry only direct data, the more-data flag and the quiet key `q` (Claude Code sends `m=1,q=2`), and any other kitty action before the final chunk SHALL drop the transfer. The emulator's chunk accumulator SHALL never be used.

#### Scenario: A direct RGBA image is placed

- **WHEN** the PTY output carries `ESC _ G a=T,f=32,s=2,v=2,i=1,c=1,r=1 ; /wAA/wD/AP8AAP///////w== ESC \`
- **THEN** the emulator SHALL place the image

#### Scenario: File, temp-file and shared-memory media never touch the file system

- **GIVEN** a file at a temporary path P
- **WHEN** the PTY output carries kitty actions with `t=f`, `t=t` and `t=s` naming P, as transmissions, as queries, and as continuation chunks
- **THEN** P SHALL still exist with its content unchanged, and nothing SHALL be placed

#### Scenario: No kitty reply reaches the PTY

- **WHEN** the PTY output carries `a=q,i=31,s=1,v=1,t=f,f=32` naming an existing file, a transmission with `I=5`, and a valid transmission with `q=0`
- **THEN** nothing SHALL be written to the PTY

#### Scenario: Compression, animation and PNG are dropped

- **WHEN** the PTY output carries kitty actions with `o=z`, `a=f`, `a=c` and `f=100`
- **THEN** none SHALL change the grid

#### Scenario: A degenerate placement cannot crash the app

- **WHEN** the PTY output carries placements of a forwarded 2x2 image with `w=0,c=1,r=1`, `x=1,c=1,r=1`, `y=1,c=1,r=1`, `w=00,c=1,r=1`, `c=4000000000,r=1`, no `c`, no `r`, and `a=p,i=0`
- **THEN** none SHALL reach the emulator, and the app SHALL keep running

#### Scenario: Cached dimensions cannot crash the app

- **WHEN** the PTY output carries `a=t,i=1,f=32,s=1,v=4` with 16 zero bytes, then `a=T,f=32,s=4,v=1,x=2,c=1,r=1` with the same 16 bytes
- **THEN** the second action SHALL be dropped, and the app SHALL keep running

#### Scenario: A forwarded placement over cached dimensions draws

- **WHEN** the PTY output carries `a=t,i=1,f=32,s=1,v=4` with 16 zero bytes, then `a=T,f=32,s=4,v=1,w=4,c=1,r=1` with the same 16 bytes
- **THEN** the app SHALL keep running and the snapshot SHALL carry an image run

#### Scenario: A size mismatch is dropped

- **WHEN** a transmission declares `s=2,v=2,f=32` and carries 12 decoded bytes
- **THEN** it SHALL be dropped

#### Scenario: A chunked transfer is forwarded once

- **WHEN** a transmission arrives in three chunks (`m=1`, `m=1`, `m=0`) whose decoded bytes match its size, with base64 padding inside a middle chunk
- **THEN** the emulator SHALL receive one complete transmission with the decoded bytes

#### Scenario: Continuation chunks may carry q

- **WHEN** a transmission `a=T,f=32,s=2,v=2,i=1,c=1,r=1,m=1` arrives with the first 12 base64 characters of the 2x2 image, then `m=0,q=2` with the rest
- **THEN** the emulator SHALL receive one complete transmission with the 16 decoded bytes

#### Scenario: An interrupted or oversized transfer is dropped whole

- **WHEN** a chunked transfer exceeds its declared size, or another kitty action, or a continuation with any key besides `m` and `q`, arrives before its `m=0`
- **THEN** nothing of that transfer SHALL reach the emulator

#### Scenario: Placements with placement ids stay linear

- **WHEN** a forwarded 1x1 image is placed 30 times with `p=1` to `p=30`, `c=16,r=8`, each after `ESC [H`, in an 80x24 terminal
- **THEN** the emulator SHALL hold at most 128 image cells for it, and every image cell SHALL hold at most one image

#### Scenario: Placing an unknown image changes nothing

- **WHEN** the PTY output carries `a=p,i=99,c=1,r=1` and no image 99 was forwarded
- **THEN** the grid SHALL not change, and the app SHALL keep running

#### Scenario: A virtual placement never reaches the emulator

- **WHEN** the PTY output carries `a=T,U=1,q=2,f=32,s=2,v=2,i=1,c=1,r=1` with the 2x2 image, then `a=p,U=1,i=1,c=1,r=1`
- **THEN** no kitty action SHALL reach the emulator

### Requirement: Kitty memory stays under a lifetime cap per terminal

The system SHALL keep, per terminal and for the terminal's whole life, these forwarded totals: image bytes, counting each transmission at the larger of width × height × 4 and 4 KiB; placed cells, counting each placement at columns × rows; and the number of transmissions, placements and deletes. It SHALL never forward an action that would take any total past its cap: 256 MiB of image bytes, 131,072 cells, 4096 transmissions, 1024 placements and 4096 deletes. An `a=T` SHALL count as one transmission and one placement, and SHALL be dropped whole if either would pass a cap. The totals SHALL decrease only through in-place replacement (below), because the emulator retains at most what it was given (plus its own 16-entry image cache) and its deletes cannot be trusted to free it. These totals and caps SHALL cover only actions bound for the emulator; virtual images follow requirement "Virtual images stay under a live budget per terminal", and a delete counts only when it reaches the emulator. When a terminal reaches the byte, cell, transmission or placement cap, every later transmission and placement bound for the emulator SHALL be dropped; deletes SHALL keep passing until their own cap, so a program can still remove what it drew. Before a placement reaches the emulator, the system SHALL check the cells it covers; if any of them already holds 8 images, the placement SHALL be dropped and the terminal SHALL count as having reached a cap. Virtual placements cover no emulator cells and SHALL skip this check. The first time a terminal reaches a cap, the system SHALL log it and SHALL show the user a notice that kitty images are paused in that terminal until it is reopened.

The system SHALL give every forwarded `a=T` that names no image id an image id of its own, from a range counted down from 4,294,967,294, skipping every id that a kitty action of the program already brought to the emulator, and SHALL remember for each such image the screen (primary or alternate), the anchor cell (the stable row and the column of the cursor when it was placed) and its columns × rows. Remembering a placement SHALL drop the anchor of any older remembered image with the same screen, anchor cell and columns × rows, so one anchor names at most one image. In-place replacement: when a forwarded `a=T` without an image id is about to be placed on the same screen, at the same anchor cell and with the same columns × rows as a remembered image, and every cell of that rectangle still holds the remembered image, the system SHALL forward the new image under the remembered image's id, so the emulator replaces the old image and its placement. The stack check SHALL then not count the remembered image. When the placement reaches the emulator, the system SHALL subtract the old image's bytes, cells, one transmission and one placement from the totals. The new image SHALL be counted when it is admitted, before the placement is applied, so a frame that does not fit before the refund is dropped. The replacement SHALL not count as a delete. When any of these conditions fails, the image SHALL get a new id and SHALL count as a new image. A transmission that names an image id SHALL never be replaced in place and SHALL never be refunded. Any kitty action that names a remembered id (a transmission, a placement `a=p` or a delete), and a delete of all images, SHALL make the system forget those images without a refund, so a remembered id reaches the emulator only through its own `a=T` and in-place replacements.

#### Scenario: Repeated placements stop at the cell cap

- **WHEN** a forwarded 1x1 image is placed 10,000 times with `c=80,r=24` in an 80x24 terminal
- **THEN** at most 68 placements SHALL reach the emulator (68 × 1920 = 130,560 cells)
- **AND** the image cells held by the emulator in the screens and the scrollback SHALL be at most 131,072

#### Scenario: Retransmissions stop at the byte cap

- **WHEN** 4096x4096 RGBA images (64 MiB each) are transmitted again and again, to the same id and to new ids
- **THEN** at most 4 transmissions SHALL reach the emulator

#### Scenario: Tiny transmissions stop at the count cap

- **WHEN** 10,000 1x1 images are transmitted to distinct ids
- **THEN** at most 4096 transmissions SHALL reach the emulator

#### Scenario: Deletes pass after the byte cap

- **GIVEN** a terminal reached its byte cap
- **WHEN** the PTY output carries `a=d,d=i,i=1`
- **THEN** the delete SHALL reach the emulator

#### Scenario: Reaching a cap shows a notice once

- **WHEN** a terminal reaches a cap, and later kitty actions keep arriving
- **THEN** the user SHALL see one notice that kitty images are paused in that terminal

#### Scenario: A ninth stacked image pauses kitty images

- **WHEN** 9 distinct 1x1 images are each placed once with `i=1` to `i=9`, `c=2,r=2,C=1` at the same cursor position
- **THEN** the first 8 SHALL reach the emulator, the ninth SHALL be dropped, and the user SHALL see the notice

#### Scenario: The worst stacking stays cheap

- **WHEN** 1024 distinct 1x1 images are each placed once with `c=16,r=8,C=1` at the same cursor position, then the grid is snapshotted three times, then all images are deleted with `a=d,d=a`
- **THEN** each of the 8 rows SHALL carry exactly 8 runs, and the whole sequence SHALL finish in under 2 seconds in a release-profile test

#### Scenario: The cap is per terminal

- **WHEN** one terminal reaches its cap
- **THEN** another terminal SHALL still accept kitty images

#### Scenario: Virtual images do not count toward the lifetime totals

- **WHEN** 5000 1x1 images are transmitted with `a=T,U=1,c=297,r=297,i=3`, replacing each other
- **THEN** the last SHALL be kept, no notice SHALL be shown, and a forwarded `a=T,f=32,s=2,v=2,i=1,c=1,r=1` afterwards SHALL still reach the emulator

#### Scenario: A paused terminal keeps virtual images

- **GIVEN** a terminal that reached its byte cap for emulator images
- **WHEN** the PTY output carries `a=T,U=1,q=2,f=32,s=2,v=2,i=42,c=1,r=1` with the 2x2 image
- **THEN** the store SHALL hold image 42, and its placeholder cells SHALL draw

#### Scenario: Virtual placements skip the stack check

- **WHEN** 9 distinct 1x1 images are each transmitted with `a=T,U=1,c=2,r=2` at the same cursor position
- **THEN** all 9 SHALL be kept, and no notice SHALL be shown

#### Scenario: A chafa kitty animation plays in place

- **GIVEN** an 80x24 terminal with the cursor at row 1, column 1
- **WHEN** the PTY output carries 2000 frames, one per read, each a distinct 2x2 RGBA image sent as `a=T,f=32,s=2,v=2,c=2,r=2` with no image id, followed by `\r\n` and `ESC [ 2 A`
- **THEN** every frame SHALL reach the emulator, rows 1 and 2 SHALL each carry exactly one image run, showing the last frame, and no notice SHALL be shown

#### Scenario: In-place replacement refunds the byte total

- **GIVEN** a terminal whose byte cap is 3 × 4096 bytes
- **WHEN** 10 distinct 32x32 RGBA images (4096 bytes each) are sent as `a=T,f=32,s=32,v=32,c=4,r=2` with no image id, one per PTY read, each at row 1, column 1
- **THEN** all 10 SHALL reach the emulator, the last SHALL be the one drawn, and no notice SHALL be shown

#### Scenario: A failed match does not block later replacements

- **GIVEN** a chafa kitty animation at row 1, column 1 (id-less `a=T,f=32,s=2,v=2,c=2,r=2`, then `\r\n` and `ESC [ 2 A`)
- **WHEN** after the third frame the PTY output carries `ESC [ 1 ; 1 H x ESC [ 1 ; 1 H`, and 2000 more frames follow, one per read
- **THEN** every frame SHALL reach the emulator, cell (2, 2) SHALL hold at most 2 images, and no notice SHALL be shown

#### Scenario: Deletes forget remembered images without a refund

- **GIVEN** a terminal whose placement cap is 3, and an id-less 2x2 image A placed with `c=2,r=2,C=1` at row 1, column 1
- **WHEN** the PTY output carries `a=d,d=a`; then id-less images B and C, each with `c=2,r=2,C=1` at row 1, column 1, one per read; then id-less images D at row 5, column 1 and E at row 9, column 1
- **THEN** B, C (replacing B) and D SHALL reach the emulator, E SHALL be dropped, and the user SHALL see the notice

#### Scenario: An id-less image at another anchor is a new image

- **WHEN** a 2x2 image without an id is placed with `c=2,r=2,C=1` at row 1, column 1, and a second one at row 1, column 5
- **THEN** both SHALL be drawn

#### Scenario: An id-less image of another size stacks

- **WHEN** a 2x2 image without an id is placed with `c=2,r=2,C=1` at row 1, column 1, and a second one with `c=1,r=1,C=1` at the same cell
- **THEN** cell (1, 1) SHALL hold both images

#### Scenario: Overwritten cells stop the replacement

- **GIVEN** a 2x2 image without an id placed with `c=2,r=2,C=1` at row 1, column 1
- **WHEN** `x` is printed at row 2, column 2, and a second 2x2 image without an id is placed with `c=2,r=2,C=1` at row 1, column 1
- **THEN** cell (1, 1) SHALL hold both images, and the totals SHALL count both

#### Scenario: Another screen stops the replacement

- **GIVEN** a 2x2 image without an id placed with `c=2,r=2,C=1` at row 1, column 1 on the primary screen
- **WHEN** the alternate screen is entered with `ESC [ ? 1049 h`, and a second 2x2 image without an id is placed with `c=2,r=2,C=1` at row 1, column 1
- **THEN** the second image SHALL be drawn on the alternate screen, and the first SHALL still be drawn after `ESC [ ? 1049 l`

#### Scenario: A placement naming a remembered id ends its replacement

- **GIVEN** a terminal whose placement cap is 4, and an id-less 2x2 image placed with `c=2,r=2,C=1` at row 1, column 1, which the system remembers under id 4,294,967,294
- **WHEN** the PTY output carries `ESC [ 1 ; 1 H ESC [ L ESC [ 1 ; 1 H`, then `a=p,i=4294967294,c=2,r=2,C=1`, then an id-less 2x2 image with `c=2,r=2,C=1` at row 1, column 1, then an id-less image at row 9, column 1, then one at row 13, column 1
- **THEN** the last image SHALL be dropped and the user SHALL see the notice, because no placement was refunded

#### Scenario: An id the program used first is never handed out

- **GIVEN** the program placed `a=T,f=32,s=1,v=1,i=4294967294,c=1,r=1` at row 10, column 1, and `ESC [ 1 ; 1 H ESC [ L` moved it to row 11
- **WHEN** an id-less 2x2 image is placed with `c=1,r=1,C=1` at row 12, column 1, then `ESC [ 1 ; 1 H ESC [ L` runs, then an id-less 1x1 image is placed with `c=1,r=1,C=1` at row 12, column 1
- **THEN** the first id-less image SHALL not get id 4,294,967,294, the second SHALL not replace it, and both id-less images SHALL still be drawn

#### Scenario: A frame that fits only after the refund is dropped

- **GIVEN** a terminal whose placement cap is 1
- **WHEN** two id-less 2x2 images are sent as `a=T,f=32,s=2,v=2,c=2,r=2,C=1` at row 1, column 1, one per read
- **THEN** the second SHALL be dropped, and the user SHALL see the notice

#### Scenario: An image with an id is never refunded

- **GIVEN** a terminal whose placement cap is 3
- **WHEN** a 2x2 image is sent 5 times as `a=T,f=32,s=2,v=2,i=7,c=2,r=2,C=1` at row 1, column 1
- **THEN** the first 3 SHALL reach the emulator, the fourth SHALL be dropped, and the user SHALL see the notice

### Requirement: Kitty placements are drawn on the canvas

The system SHALL enable kitty graphics in the emulator, so a forwarded kitty placement appears in the grid as image runs, like sixel and iTerm2 images, in the main terminal and in the quake terminal. Placing an image again with the same image id SHALL move it, whatever placement ids the two placements name; one image id is shown in one place at a time. Deleting it SHALL remove its runs. Text printed over a placement SHALL replace the image only in the cells it overwrites.

#### Scenario: A placed image becomes image runs

- **WHEN** the 2x2 image above is placed at the cursor with `c=1,r=1` in an 800x480 px, 80x24 terminal
- **THEN** the next grid snapshot SHALL carry one image run with z 0 on the cursor row

#### Scenario: Replacing a placement moves it

- **WHEN** an image is placed with `i=1,p=7` at row 0, then placed again with `a=p,i=1,p=7` at row 5
- **THEN** the snapshot SHALL carry runs for that image on row 5 and none on row 0

#### Scenario: Deleting with a placement id removes the image

- **WHEN** an image is placed with `i=1,p=7` and then deleted with `a=d,d=i,i=1,p=7`
- **THEN** the snapshot SHALL carry no runs for it

#### Scenario: Deleting removes the runs

- **WHEN** an image placed with `i=1` is deleted with `a=d,d=i,i=1`
- **THEN** the snapshot SHALL carry no runs for it

#### Scenario: Text over a placement replaces only its cells

- **WHEN** a 2-column image is placed at column 0 and `x` is printed at column 0
- **THEN** the snapshot SHALL carry the image only at column 1

### Requirement: Images are drawn in kitty's three layers

The canvas SHALL draw each row's image runs in three layers, each in ascending z order and, for equal z, in their order in the row: runs with `z < -1073741824` SHALL be drawn before the cell backgrounds; runs with `-1073741824 <= z < 0` SHALL be drawn after the backgrounds and before the glyphs; runs with `z >= 0` SHALL be drawn after the glyphs.

#### Scenario: Layers split by z

- **WHEN** a row carries runs with z `-2000000000`, `-1073741825`, `-1073741824`, `-5`, `0` and `3`
- **THEN** the first two SHALL be in the under-background layer, the next two in the under-text layer, and the last two in the over-text layer

#### Scenario: Higher z is drawn later

- **WHEN** a row carries two runs in the over-text layer with z `3` at column 0 and z `1` at column 4
- **THEN** the run with z `1` SHALL be drawn first

#### Scenario: Equal z keeps row order

- **WHEN** a row carries two runs with z `0`, at columns 0 and 4
- **THEN** the run at column 0 SHALL be drawn first

### Requirement: Nergal reads kitty keys the emulator parser ignores

The system SHALL feed every PTY read to a second parser from the same `vtparse` revision that termwiz uses, and SHALL collect the data of every APC it ends. Each collected APC SHALL be kept only when termwiz's own kitty parser (`KittyImage::parse_apc`) accepts it, so the collected list matches the kitty actions that the termwiz parser produces from the same bytes. For each kept APC, the system SHALL read the `U` key and the `q` key from the raw keys, the last value winning when a key repeats. The system SHALL pair each parsed kitty action with the next collected record of the same read, and SHALL use the record only when its parsed image equals the action. When they differ, or no record is left, that action and every later kitty action of the read SHALL be handled as having no `U` key and as quiet, so none of them is ever answered whatever its keys say, and the mismatch SHALL be logged. Only a kitty action paired with an equal record SHALL be able to produce a query answer.

#### Scenario: The U key is read

- **WHEN** the PTY output carries `ESC _ G a=T,U=1,q=2,f=32,s=1,v=1,i=42,c=1,r=1 ; AAAAAA== ESC \`
- **THEN** the parsed kitty action SHALL be paired with a record whose `U` is `1`

#### Scenario: A sequence split across reads pairs once

- **WHEN** the bytes of the scenario above arrive in two PTY reads, split at any byte position
- **THEN** exactly one kitty action SHALL be parsed, and it SHALL be paired with a record whose `U` is `1`

#### Scenario: APCs the kitty parser rejects are not collected

- **WHEN** one PTY read carries `ESC _ X hello ESC \`, `ESC _ G a=t,q=9 ESC \` and then the `a=T,U=1` sequence above
- **THEN** the only collected record SHALL be the `a=T,U=1` one, paired with the only parsed kitty action

#### Scenario: A mismatched record is not used

- **GIVEN** a read whose parsed kitty action is `a=T,f=32,s=1,v=1,i=42,c=1,r=1` and whose collected record carries a different image with `U=1`
- **WHEN** the action is paired
- **THEN** the action SHALL be handled as having no `U` key, so the emulator places it at the cursor

#### Scenario: An unpaired query is never answered

- **GIVEN** a read whose parsed kitty action is the query `i=31,s=1,v=1,a=q,t=d,f=24` and whose collected record differs from it or is missing
- **WHEN** the action is paired and admitted
- **THEN** nothing SHALL be written to the PTY

#### Scenario: tmux control mode cannot trigger a reply

- **GIVEN** the PTY output entered termwiz's tmux control mode with `ESC P 1000 p`
- **WHEN** a later read carries malformed tmux lines and `ESC _ G i=31,s=1,v=1,a=q,t=d,f=24,q=2 ; AAAA ESC \`
- **THEN** no kitty reply SHALL be written to the PTY

### Requirement: Nergal keeps kitty virtual placements

A transmission with a virtual placement (`a=T` with `U=1`) and a virtual placement (`a=p` with `U=1`) SHALL never reach the emulator, SHALL never draw at the cursor and SHALL never move the cursor. The system SHALL keep, per terminal, a store from image id to the decoded image, its pixel width and height, and its virtual placement's columns and rows. A virtual transmission SHALL carry direct data, no compression, no image number and an image id of at least 1, assembled from its chunks by the gate. Its format SHALL be either 24-bit RGB, 32-bit RGBA or no format, with width and height in 1..=4096 and exactly width × height × bytes-per-pixel decoded bytes; or PNG (`f=100`), whose decoded bytes SHALL start with the PNG signature followed by an `IHDR` chunk whose width and height are each in 1..=4096, and SHALL be at most 64 MiB. The system SHALL NOT decode a PNG: it keeps the bytes as an encoded file, takes the size from `IHDR` and ignores `s` and `v`. Its placement SHALL leave `x` and `y` absent or 0 and `w` and `h` absent. Its columns and rows SHALL each be in 1..=297, the number of kitty row and column diacritics; when both `c` and `r` are absent, they SHALL be `ceil(width / cell width)` and `ceil(height / cell height)` of the image size, with the cell size of the `CSI 16 t` answer. A virtual transmission to an id the store holds SHALL replace that entry. An `a=p,U=1` SHALL carry an image id of at least 1, no image number, and explicit `c` and `r` in 1..=297; it SHALL change the columns and rows of a held image and SHALL change nothing for an id the store does not hold. The store keeps one virtual placement per image id; the placement id (`p`, underline color) is ignored. `U` on an `a=t` without a placement SHALL be ignored. An accepted delete of all images (`d=a`, `d=A`) SHALL empty the store, and an accepted delete by id (`d=i`, `d=I`) SHALL remove that id from the store, whether or not the delete also reaches the emulator.

#### Scenario: A virtual transmission draws nothing at the cursor

- **GIVEN** an 80x24 terminal with 800x480 pixel geometry (10x20 px cells) and the cursor at row 0, column 0
- **WHEN** the PTY output carries `a=T,U=1,q=2,f=32,s=20,v=40,i=42,c=2,r=2` with 3200 decoded bytes
- **THEN** the cursor SHALL stay at row 0, column 0, the next grid snapshot SHALL carry no image run, and the store SHALL hold image 42 with 2 columns and 2 rows

#### Scenario: Claude Code's chunked transmission is kept once

- **WHEN** the PTY output carries `a=T,U=1,q=2,f=32,s=20,v=40,i=42,c=2,r=2,m=1` with the first 4096 base64 characters of 3200 bytes, then `m=0,q=2` with the rest, split across several PTY reads
- **THEN** the store SHALL hold image 42 with those 3200 bytes, and nothing SHALL reach the emulator

#### Scenario: Missing columns and rows follow the image size

- **GIVEN** the 10x20 px cells above
- **WHEN** the PTY output carries `a=T,U=1,q=2,C=1,f=32,s=25,v=30,i=5` with 3000 decoded bytes
- **THEN** the store SHALL hold image 5 with 3 columns and 2 rows

#### Scenario: Invalid virtual placements are dropped

- **WHEN** the PTY output carries `a=T,U=1` transmissions of a valid 1x1 RGBA image with `c=298,r=1`, with `c=1,r=1,x=1`, with `c=1,r=1,w=1`, with `c=1` and no `r`, and with no `i`
- **THEN** the store SHALL stay empty and nothing SHALL reach the emulator

#### Scenario: A PNG virtual image is kept undecoded

- **WHEN** the PTY output carries `a=T,U=1,q=2,f=100,i=42,c=2,r=2` with the base64 of a valid 20x40 PNG, in two chunks
- **THEN** the store SHALL hold image 42 as an encoded file with those PNG bytes, size 20x40, 2 columns and 2 rows, and nothing SHALL reach the emulator

#### Scenario: Missing columns and rows follow the PNG header

- **GIVEN** the 10x20 px cells above
- **WHEN** the PTY output carries `a=T,U=1,q=2,f=100,s=1,v=1,i=5` with the base64 of a valid 25x30 PNG
- **THEN** the store SHALL hold image 5, size 25x30, with 3 columns and 2 rows

#### Scenario: Invalid PNG data is dropped

- **WHEN** the PTY output carries `a=T,U=1,q=2,f=100,i=42,c=1,r=1` with a valid PNG whose first signature byte is changed, with a PNG whose `IHDR` width is 4097, with a PNG whose `IHDR` height is 0, with the 8 signature bytes followed by an `IDAT` chunk, with the 8 signature bytes alone, with the signature followed by 10 bytes of an `IHDR` chunk, and with the first 23 bytes of a valid PNG
- **THEN** the store SHALL stay empty, nothing SHALL reach the emulator, and the app SHALL keep running

#### Scenario: A PNG placement without U is still dropped

- **WHEN** the PTY output carries `a=T,f=100,i=1,c=1,r=1` with the base64 of a valid 2x2 PNG
- **THEN** nothing SHALL reach the emulator, the store SHALL stay empty, and the grid SHALL carry no image run

#### Scenario: A virtual placement updates a held image

- **GIVEN** the store holds image 42 with 2 columns and 2 rows
- **WHEN** the PTY output carries `a=p,U=1,i=42,c=4,r=3`, then `a=p,U=1,i=99,c=1,r=1`
- **THEN** the store SHALL hold image 42 with 4 columns and 3 rows, and SHALL hold no image 99

#### Scenario: U on a transmission without a placement is ignored

- **WHEN** the PTY output carries `a=t,U=1,f=32,s=2,v=2,i=1` with the 2x2 RGBA image, then `a=p,i=1,c=1,r=1`
- **THEN** the emulator SHALL place image 1 at the cursor, and the store SHALL stay empty

#### Scenario: Deletes remove kept images

- **GIVEN** the store holds images 42 and 43
- **WHEN** the PTY output carries `a=d,d=I,i=42,q=2`
- **THEN** the store SHALL hold only image 43
- **AND WHEN** the PTY output then carries `q=2,a=d,d=A`
- **THEN** the store SHALL be empty

### Requirement: Placeholder cells draw kitty image tiles

When the grid snapshot reads a visible cell whose text starts with `U+10EEEE`, the system SHALL treat it as a kitty placeholder cell. Up to three combining characters after `U+10EEEE` SHALL be read as the row, the column and the most significant image-id byte, each as its index in kitty's row/column diacritic table (297 code points, `rowcolumn-diacritics.txt` in the kitty repository); a third index above 255, more than three combining characters, or a character outside the table SHALL make the cell malformed. The image id SHALL be the foreground color: a palette color gives its palette index (`38;5;N` gives `N`), a true color (`38;2;R;G;B`) gives `R * 65536 + G * 256 + B`, and the default foreground gives no image; the most significant byte, when present, SHALL be added as bits 24 to 31. Missing values SHALL be inherited from the placeholder cell directly to the left, by kitty's three rules: with no diacritics and the same foreground and underline colors, row and byte from the left cell and column plus one; with only a row diacritic equal to the left cell's row and the same colors, column plus one and the left byte; with row and column diacritics, the same row and colors, and the column one more than the left cell's, the left byte. A value no rule supplies SHALL be 0. The system SHALL fit the held image into its virtual placement's box (columns × cell width by rows × cell height), keeping its aspect ratio and centering it, and SHALL draw in each placeholder cell the part of the fitted image that falls inside that cell, as image runs with z 0. Adjacent placeholder cells of one row that show contiguous slices of the same image SHALL form one run. Every placeholder cell SHALL be sent with the text `" "`, so the glyph never shows. A malformed cell, a cell whose image id the store does not hold, and a cell outside the box or outside the fitted image SHALL carry no run.

#### Scenario: A 2x2 placeholder draws two runs

- **GIVEN** the store holds image 42, 20x40 px, with 2 columns and 2 rows, in a terminal with 10x20 px cells
- **WHEN** the PTY output carries `ESC [ H ESC [ 38 ; 5 ; 42 m`, then `U+10EEEE U+0305 U+0305 U+10EEEE U+0305 U+030D`, then `ESC [ 39 m CR LF ESC [ 38 ; 5 ; 42 m`, then `U+10EEEE U+030D U+0305 U+10EEEE U+030D U+030D ESC [ 39 m`
- **THEN** row 0 SHALL carry one run with column 0, span 2, `u0` 0, `u1` 1, `v0` 0, `v1` 0.5, padding 0 and z 0
- **AND** row 1 SHALL carry one run with column 0, span 2, `v0` 0.5 and `v1` 1
- **AND** the four cells SHALL be sent with the text `" "`

#### Scenario: A PNG virtual image draws

- **GIVEN** the store holds image 42 as a 20x40 PNG with 2 columns and 2 rows, in a terminal with 10x20 px cells
- **WHEN** the placeholder rows of the scenario above are printed
- **THEN** rows 0 and 1 SHALL carry the same runs as in the scenario above, with the hash of the PNG bytes

#### Scenario: Row diacritics alone are enough

- **GIVEN** the store holds image 42 with 3 columns and 2 rows
- **WHEN** the PTY output carries, in color `38;5;42`, `U+10EEEE U+0305 U+10EEEE U+10EEEE` on row 0 and `U+10EEEE U+030D U+10EEEE U+10EEEE` on row 1, from column 0
- **THEN** each row SHALL carry one run with column 0 and span 3, and row 0's run SHALL have `v1` 0.5

#### Scenario: The third diacritic adds the high byte

- **GIVEN** the store holds image 33554474 (`42 + (2 << 24)`) with 1 column and 1 row
- **WHEN** the PTY output carries `ESC [ 38 ; 5 ; 42 m U+10EEEE U+0305 U+0305 U+030E`
- **THEN** the cell SHALL carry a run for image 33554474

#### Scenario: A true color names a 24-bit id

- **GIVEN** the store holds image 658188 with 1 column and 1 row
- **WHEN** the PTY output carries `ESC [ 38 ; 2 ; 10 ; 11 ; 12 m U+10EEEE U+0305 U+0305`
- **THEN** the cell SHALL carry a run for image 658188

#### Scenario: A fitted image is centered

- **GIVEN** the store holds image 5, 25x30 px, with 3 columns and 2 rows, in a terminal with 10x20 px cells
- **WHEN** placeholders for rows 0 and 1, columns 0 to 2, are printed from row 0, column 0
- **THEN** row 0 SHALL carry one run with span 3, `pad_top` 2, `v0` 0 and `v1` 0.5
- **AND** row 1 SHALL carry one run with span 3, `pad_bottom` 2, `v0` 0.5 and `v1` 1

#### Scenario: Unknown images and malformed placeholders show blank

- **GIVEN** the store holds image 42 and no image 7
- **WHEN** the PTY output carries `ESC [ 38 ; 5 ; 7 m U+10EEEE U+0305 U+0305` and `ESC [ 38 ; 5 ; 42 m U+10EEEE U+0301`
- **THEN** neither cell SHALL carry a run, and both SHALL be sent with the text `" "`

#### Scenario: A deleted image leaves blank cells

- **GIVEN** the 2x2 placeholder scenario above is on screen
- **WHEN** the PTY output carries `a=d,d=I,i=42,q=2`
- **THEN** the next grid snapshot SHALL carry no run on rows 0 and 1, and the four cells SHALL be sent with the text `" "`

#### Scenario: yazi-style placeholders draw

- **GIVEN** a terminal with 10x20 px cells
- **WHEN** the PTY output carries `a=T,U=1,q=2,C=1,f=32,s=30,v=40,i=658188,m=0` with 4800 decoded bytes, then, for rows 0 and 1, `ESC [ <row+1> ; 1 H ESC [ 38 ; 2 ; 10 ; 11 ; 12 m` and three cells of `U+10EEEE`, the row diacritic and the column diacritic
- **THEN** rows 0 and 1 SHALL each carry one run with column 0 and span 3
- **AND WHEN** the PTY output then carries `q=2,a=d,d=A`
- **THEN** the next grid snapshot SHALL carry no run on rows 0 and 1

#### Scenario: Placeholders in the scrollback still draw

- **GIVEN** the 2x2 placeholder scenario above
- **WHEN** 30 more lines are printed and the view is scrolled back to the placeholder rows
- **THEN** those rows SHALL carry the same runs

### Requirement: Nergal answers the kitty graphics query

The system SHALL answer a kitty query (`a=q`) by writing `ESC _ G i=<id> ; OK ESC \` to the PTY only when all of these hold: the query was paired with an equal key record (requirement "Nergal reads kitty keys the emulator parser ignores"); it names an image id of at least 1; it has no `q` key or `q=0`; it is not chunked (`m` absent or 0); it is a transmission that the gate would forward (direct data, no compression, 24-bit RGB, 32-bit RGBA or no format, width and height in 1..=4096, no image number, exact decoded length); kitty is not turned off with `NERGAL_DISABLE_KITTY=1`; and the answer is not turned off with `NERGAL_KITTY_QUERY=0`. Both variables SHALL be read once, when the terminal is created. `NERGAL_KITTY_QUERY=0` SHALL change nothing else: kitty actions are still drawn, so a program that does not probe (chafa `-f kitty`) keeps working while probing programs fall back to their other protocols. A terminal that reached a kitty lifetime cap SHALL still answer, because virtual images follow their own live budget and still draw there. Every other query SHALL stay unanswered, including file, temp-file and shared-memory queries. A query SHALL never reach the emulator and SHALL never store an image. The answer SHALL go through the terminal's PTY write queue after the actions that come before the query in the same read are applied and before the actions after it are applied, so it reaches the PTY before any answer wezterm writes for sequences that follow the query.

#### Scenario: Claude Code's probe is answered before its DA1 answer

- **WHEN** one PTY read carries `ESC _ G i=31,s=1,v=1,a=q,t=d,f=24 ; AAAA ESC \` followed by `ESC [ c`
- **THEN** the bytes written to the PTY SHALL start with `ESC _ G i=31 ; OK ESC \`, followed by the DA1 answer `ESC [ ? 65 ; 4 ; 6 ; 18 ; 22 c`

#### Scenario: A split probe is answered once

- **WHEN** one PTY read ends inside the probe above and the next read carries the rest
- **THEN** `ESC _ G i=31 ; OK ESC \` SHALL be written to the PTY once

#### Scenario: The file probe is not answered

- **WHEN** the PTY output carries `ESC _ G i=31,s=1,v=1,a=q,t=f,f=32 ; <base64 of an existing file path> ESC \`, and the same query with `t=t` and `t=s`
- **THEN** nothing SHALL be written to the PTY, and the file SHALL still exist with its content unchanged

#### Scenario: Other queries are not answered

- **WHEN** the PTY output carries the probe above with `q=1`, with `q=2`, without `i`, with `f=100`, with `s=2,v=2` (wrong length), and with `m=1`
- **THEN** nothing SHALL be written to the PTY

#### Scenario: A disabled terminal does not answer

- **WHEN** a terminal of a Nergal started with `NERGAL_DISABLE_KITTY=1` receives the probe above
- **THEN** nothing SHALL be written to the PTY

#### Scenario: The answer can be turned off alone

- **GIVEN** a terminal of a Nergal started with `NERGAL_KITTY_QUERY=0`
- **WHEN** it receives the probe above, then `a=T,f=32,s=2,v=2,i=1,c=1,r=1` with the 2x2 image
- **THEN** nothing SHALL be written to the PTY, and the emulator SHALL place image 1 at the cursor

#### Scenario: A paused terminal still answers

- **GIVEN** a terminal that reached its kitty lifetime cap and shows the paused notice
- **WHEN** it receives the probe above
- **THEN** `ESC _ G i=31 ; OK ESC \` SHALL be written to the PTY

### Requirement: Nergal tells Claude Code that kitty images draw

Every PTY that Nergal spawns, session terminals and quake shells alike, SHALL get `CLAUDE_CODE_FORCE_TERMINAL_IMAGES=1` in its environment when kitty is on (no `NERGAL_DISABLE_KITTY=1`) and the query answer is on (no `NERGAL_KITTY_QUERY=0`). Otherwise the variable SHALL be absent from the PTY environment, also when Nergal's own environment sets it. The decision SHALL read both variables with the same rules as the kitty gate. Nergal SHALL NOT change its XTVERSION answer.

#### Scenario: Kitty and the answer are on

- **GIVEN** neither `NERGAL_DISABLE_KITTY=1` nor `NERGAL_KITTY_QUERY=0` is set
- **WHEN** Nergal builds the command for a PTY
- **THEN** the command environment SHALL hold `CLAUDE_CODE_FORCE_TERMINAL_IMAGES` with the value `1`

#### Scenario: Kitty is off

- **GIVEN** `NERGAL_DISABLE_KITTY=1`, with or without `NERGAL_KITTY_QUERY=0`
- **WHEN** Nergal builds the command for a PTY
- **THEN** the command environment SHALL NOT hold `CLAUDE_CODE_FORCE_TERMINAL_IMAGES`

#### Scenario: The answer is off

- **GIVEN** `NERGAL_KITTY_QUERY=0` and kitty on
- **WHEN** Nergal builds the command for a PTY
- **THEN** the command environment SHALL NOT hold `CLAUDE_CODE_FORCE_TERMINAL_IMAGES`

#### Scenario: A value inherited from the user is removed when off

- **GIVEN** a command whose environment already holds `CLAUDE_CODE_FORCE_TERMINAL_IMAGES=1`, and `NERGAL_KITTY_QUERY=0`
- **WHEN** Nergal applies the kitty switches to it
- **THEN** the command environment SHALL NOT hold `CLAUDE_CODE_FORCE_TERMINAL_IMAGES`

#### Scenario: Only the values 1 and 0 switch

- **GIVEN** `NERGAL_DISABLE_KITTY=true` and `NERGAL_KITTY_QUERY=no`
- **WHEN** Nergal reads the kitty switches
- **THEN** kitty SHALL be on and the answer SHALL be on, as the gate reads them

### Requirement: Virtual images stay under a live budget per terminal

The images in Nergal's virtual image store SHALL count while they exist, per terminal: each image at the larger of width × height × 4, its stored byte length and 4 KiB, and each image as one virtual placement. The live totals SHALL never exceed 256 MiB and 1024 images. Replacing an image (a virtual transmission to a held id) SHALL refund the old entry before the new one is checked, and a delete that removes images from the store (`d=a`, `d=A`, `d=i`, `d=I`) SHALL refund them. A virtual transmission that would take a live total past its limit SHALL be dropped, the held entry for that id SHALL stay unchanged, and the drop SHALL be logged; the terminal SHALL NOT count as having reached a cap and SHALL show no notice, because the budget recovers when images are deleted. Virtual images SHALL NOT count toward the lifetime totals and SHALL NOT be dropped by a terminal that reached a lifetime cap. A kitty delete by id SHALL reach the emulator, and count toward the lifetime delete cap, only once the terminal has forwarded at least one transmission to the emulator. A kitty delete of all images SHALL reach the emulator, and count, only when a transmission or a placement reached the emulator since the last delete of all images that reached it. A delete that does not reach the emulator SHALL only update the store. Reaching a lifetime cap SHALL NOT cancel a virtual transmission whose chunks are still arriving.

#### Scenario: A preview loop stays drawable

- **GIVEN** a terminal whose live budget is set to 4 images and 1 MiB
- **WHEN** a program transmits 500 images of 100x100 RGBA with `a=T,U=1,q=2,C=1,i=7`, each followed by its placeholder cells, and sends `q=2,a=d,d=A` between previews
- **THEN** every preview SHALL draw image runs, the store SHALL hold at most one image, and no notice SHALL be shown

#### Scenario: Repeated deletes of all images reach the emulator once

- **GIVEN** a terminal where `chafa` placed one image through the emulator
- **WHEN** a program then sends `q=2,a=d,d=A` 5000 times, with only virtual transmissions between them
- **THEN** exactly one of those deletes SHALL reach the emulator, and no notice SHALL be shown

#### Scenario: A cap reached mid-transfer keeps the virtual image

- **GIVEN** 8 images stacked on the cells at the cursor
- **WHEN** one read carries a ninth placement at the cursor and then the first chunk (`m=1`) of `a=T,U=1,q=2,f=32,s=20,v=40,i=42,c=2,r=2`, and the next read carries its final chunk (`m=0,q=2`)
- **THEN** the ninth placement SHALL be dropped and the notice shown, and the store SHALL hold image 42

#### Scenario: Replacing the same id refunds the old image

- **GIVEN** a terminal whose live budget is set to 1 MiB
- **WHEN** 100 images of 256x256 RGBA (256 KiB each) are transmitted with `a=T,U=1,c=1,r=1,i=9` and no delete
- **THEN** every one SHALL be kept in turn, and the live bytes SHALL stay at 256 KiB

#### Scenario: Live bytes never exceed the budget

- **GIVEN** a terminal whose live budget is set to 1 MiB
- **WHEN** 256x256 RGBA images are transmitted with `a=T,U=1,c=1,r=1` to ids 1 to 5
- **THEN** ids 1 to 4 SHALL be kept, id 5 SHALL be dropped, the live bytes SHALL be 1 MiB, and no notice SHALL be shown
- **AND WHEN** the program then sends `a=d,d=I,i=1` and transmits id 5 again
- **THEN** id 5 SHALL be kept

#### Scenario: The live image count is capped

- **GIVEN** a terminal whose live budget is set to 4 images
- **WHEN** 5 distinct 1x1 images are transmitted with `a=T,U=1,c=1,r=1`
- **THEN** the first 4 SHALL be kept and the last SHALL be dropped, with no notice

#### Scenario: The default budget holds 256 MiB and 1024 images

- **GIVEN** a terminal with the default limits
- **WHEN** 4096x4096 RGBA images (64 MiB each) are transmitted with `a=T,U=1,c=1,r=1` to ids 1 to 5, then all are deleted with `a=d,d=A`, then 1025 distinct 1x1 images are transmitted the same way
- **THEN** ids 1 to 4 SHALL be kept and id 5 dropped, and later the first 1024 small images SHALL be kept and the last dropped, with no notice

#### Scenario: Deletes without emulator images do not count

- **GIVEN** a terminal that has forwarded no kitty transmission to the emulator
- **WHEN** the PTY output carries `q=2,a=d,d=A` 5000 times
- **THEN** no delete SHALL reach the emulator and no notice SHALL be shown

### Requirement: Nergal bounds the body of every APC string

The system SHALL pass every PTY read through an APC guard before either parser sees it. The guard SHALL count, across reads, the APC body bytes that `vtparse` keeps (`0x00-0x17`, `0x19`, `0x1c-0x7f`). At 96 MiB (100,663,296 bytes) it SHALL replace the next kept byte with CAN (`0x18`) and drop the rest of that body. It SHALL forward unchanged the first ending byte: ESC, CAN, SUB, or `0x80-0x9f`. The cap SHALL apply to every APC, kitty or not.

#### Scenario: An oversized APC is cut and memory stays bounded

- **GIVEN** a terminal session with no APC open
- **WHEN** the PTY output carries `ESC _ X` followed by 200 MiB of `A` bytes and no terminator
- **THEN** the bytes the parsers receive SHALL hold at most 96 MiB of APC body followed by one CAN
- **AND** neither parser SHALL hold more than 96 MiB of APC data at any point

#### Scenario: The count carries across reads

- **GIVEN** an APC body of cap minus 10 bytes already received in earlier reads
- **WHEN** a later read carries 20 more body bytes
- **THEN** the first 10 bytes SHALL pass unchanged
- **AND** the eleventh byte SHALL become CAN, and the other 9 SHALL be dropped

#### Scenario: Text after the oversized APC renders

- **GIVEN** a read that carries an APC body of cap plus 1,000 bytes, then `ESC \`, then `hello`
- **WHEN** the session processes it
- **THEN** the grid SHALL show `hello` at the cursor
- **AND** the lone `ESC \` SHALL leave no visible character

#### Scenario: A new APC after the cut counts from zero

- **GIVEN** an oversized APC that the guard cut and ended with `ESC \`
- **WHEN** a normal APC of 100 bytes follows
- **THEN** the guard SHALL pass the 100 bytes unchanged

#### Scenario: A cut chunked kitty APC sends no reply

- **GIVEN** a session cap of 74 bytes and a kitty transmission `ESC _ G a=t,f=32,s=100,v=100,i=9,q=0,m=1 ;` (34 body bytes) with a base64 body past the cap and no terminator, so the cut chunk holds 40 base64 characters
- **WHEN** the guard cuts it and the session processes the result
- **THEN** the session SHALL queue no kitty reply to the PTY
- **AND** the gate SHALL hold an open transfer before the next kitty action arrives
- **AND** a later kitty action that is not a continuation, such as `ESC _ G a=d ESC \`, SHALL drop the open transfer, so a following `m=0` chunk SHALL NOT join it

#### Scenario: A cut chunked query sends no reply

- **WHEN** the same cut applies to `ESC _ G a=q,i=9,q=0,m=1 ;` (18 body bytes) with a session cap of 58 bytes and a body past the cap
- **THEN** the session SHALL queue no kitty reply to the PTY

### Requirement: The APC guard recognizes an APC opening the way the parser does

The guard SHALL treat `ESC _` as an APC opening even when bytes the parser's escape state ignores or executes come between `ESC` and `_`: `0x00-0x17`, `0x19`, `0x1c-0x1f`, `0x7f`, `0xa0-0xff`, and further ESC.

#### Scenario: An escape sequence split by controls still opens an APC

- **WHEN** the PTY output carries `ESC`, then `0x00`, then `_`, then a body past the cap
- **THEN** the guard SHALL treat it as an APC and cut it at the cap

#### Scenario: Bytes the escape state ignores still open an APC

- **WHEN** the PTY output carries `ESC`, then `0xff`, then `_`, then a body past the cap
- **THEN** the guard SHALL cut it at the cap
- **AND** the same holds with `0x7f` or `0xa5` in place of `0xff`

### Requirement: Both parsers receive the same guarded bytes

The guard SHALL hand the same guarded bytes to termwiz's parser and to the second `vtparse` parser that collects kitty keys, so both end an APC at the same byte. A body under the cap SHALL pass through byte for byte.

#### Scenario: A kitty image sent in one APC still works

- **GIVEN** a kitty transmission `ESC _ G a=T,f=32,s=512,v=512,i=7 ; <base64 of 1 MiB of raw RGBA> ESC \` in a single APC
- **WHEN** the PTY output carries it
- **THEN** the guard SHALL pass every byte unchanged
- **AND** termwiz SHALL produce one kitty action for image 7, as it does without the guard

#### Scenario: A chunked kitty image still works

- **GIVEN** a transmission split into APCs of 4096 payload bytes, with `m=1` on every chunk but the last
- **WHEN** the PTY output carries all chunks, in reads split at arbitrary byte positions
- **THEN** the guard SHALL pass every byte unchanged
- **AND** termwiz SHALL produce one kitty action per chunk

#### Scenario: The side collector stays aligned with termwiz

- **GIVEN** an oversized non-kitty APC followed by `ESC _ G a=T,U=1,q=2,f=32,s=1,v=1,i=42,c=1,r=1 ; AAAAAA== ESC \`
- **WHEN** the session processes the guarded bytes
- **THEN** exactly one kitty action SHALL be parsed
- **AND** it SHALL be paired with a record whose `U` is `1`

### Requirement: A sixel image that ends with a graphics newline moves the cursor one row lower

After the emulator draws a sixel image, the system SHALL apply one line feed with the emulator's line-feed rules, when all of these hold: sixel display mode (`?80`) is off; sixel-scrolls-right (`?8452`) is off; the emulator accepted the image (width and height above zero, width × height × 4 at most 100,000,000); and the image data ends with a graphics newline (`-`) after its last band, ignoring color and carriage-return items after it. The line feed puts the cursor on the row right after the image, whatever the cell height. The extra movement SHALL be at most one row per image. The system SHALL track `?80` and `?8452` from the parsed set and reset sequences, and SHALL turn both off on a full reset (`ESC c`). The extra row SHALL apply on every path that applies parsed actions, before any action that follows the image.

#### Scenario: chafa 1.8 sixel frames stay in place

- **GIVEN** a terminal with 8-pixel-high cells and the cursor at row 5, column 1
- **WHEN** the PTY output carries 50 frames, each a sixel with raster size `"1;1;16;16` whose data ends with `-` after its last band, followed by `ESC [ 2 A`
- **THEN** after every frame the cursor SHALL be at row 5, and the image runs SHALL cover only rows 5 and 6

#### Scenario: chafa 1.8 frames stay in place when the cell height is not a multiple of 6

- **GIVEN** a terminal with 17-pixel-high cells and the cursor at row 5, column 1
- **WHEN** the PTY output carries 20 frames, each a sixel with raster size `"1;1;32;66` (4 cell rows of 17 px is 68 px, which chafa 1.8 cuts down to a multiple of 6) of 11 bands, each band followed by `-`, then `ESC [ 4 A`
- **THEN** after every frame the cursor SHALL be at row 5, and the image runs SHALL cover only rows 5 to 8

#### Scenario: A trailing graphics newline adds one row

- **GIVEN** a terminal with 8-pixel-high cells and the cursor at row 1, column 3
- **WHEN** a 16x16 sixel whose data ends with `-` after its last band is drawn
- **THEN** the cursor SHALL be at row 3, column 3

#### Scenario: Without a trailing graphics newline the cursor stays on the last image row

- **GIVEN** a terminal with 8-pixel-high cells and the cursor at row 1, column 1
- **WHEN** a 16x16 sixel whose data has no `-` after its last band is drawn
- **THEN** the cursor SHALL be at row 2, column 1

#### Scenario: Many trailing graphics newlines add only one row

- **GIVEN** a terminal with 8-pixel-high cells and the cursor at row 1, column 1
- **WHEN** a 16x16 sixel whose data ends with ten `-` is drawn
- **THEN** the cursor SHALL be at row 3

#### Scenario: Sixel display mode adds no row

- **GIVEN** `ESC [ ? 80 h` was received and the cursor is at row 5, column 5
- **WHEN** a 16x16 sixel whose data ends with `-` is drawn
- **THEN** the cursor SHALL stay at row 5, column 5

#### Scenario: Sixel scrolls right adds no row

- **GIVEN** a terminal with 8x8-pixel cells and `ESC [ ? 8452 h` was received
- **WHEN** a 16x16 sixel whose data ends with `-` is drawn at row 1, column 1
- **THEN** the cursor SHALL be at row 2, column 3

#### Scenario: A full reset turns the modes off

- **GIVEN** `ESC [ ? 80 h` was received, then `ESC c`
- **WHEN** a 16x16 sixel whose data ends with `-` is drawn at row 1, column 1 with 8-pixel-high cells
- **THEN** the cursor SHALL be at row 3

#### Scenario: A rejected sixel adds no row

- **WHEN** a sixel with raster size `"1;1;0;0` and no data, ending with `-`, is received at row 1, column 1
- **THEN** the cursor SHALL stay at row 1, column 1

#### Scenario: The extra row comes before the next action

- **GIVEN** a terminal with 8-pixel-high cells and the cursor at row 1, column 1
- **WHEN** one PTY read carries a 16x16 sixel ending with `-` followed by `X`
- **THEN** `X` SHALL be printed at row 3, column 1

#### Scenario: The rule also applies to reads that carry kitty actions

- **GIVEN** a terminal with 8-pixel-high cells and the cursor at row 1, column 1
- **WHEN** one PTY read carries `a=d,d=a`, then a 16x16 sixel ending with `-`, then `X`
- **THEN** `X` SHALL be printed at row 3, column 1

#### Scenario: A mode set in one read applies in a later read with kitty actions

- **GIVEN** a terminal with 8-pixel-high cells
- **WHEN** one PTY read carries `ESC [ 5 ; 5 H ESC [ ? 80 h`, and the next read carries `a=d,d=a` and a 16x16 sixel ending with `-`
- **THEN** the cursor SHALL stay at row 5, column 5

### Requirement: The cell snapshot carries text attributes
Each cell in a grid snapshot SHALL carry, besides the existing fields, the attributes `dim`, `strike` and `hidden`, an `underline_style`, and an `underline_color`. The IPC payload SHALL omit each of them while it has its default value: `dim`, `strike` and `hidden` false, `underline_style` absent for no underline and for a single underline, `underline_color` absent for the default color. The existing boolean `underline` SHALL stay true for every underline style. `underline_style` SHALL be one of `double`, `curly`, `dotted` or `dashed`. SGR 2 SHALL set `dim`, SGR 9 SHALL set `strike`, SGR 8 SHALL set `hidden`, and `SGR 4:2`, `SGR 21`, `SGR 4:3`, `SGR 4:4`, `SGR 4:5` SHALL set the matching style. SGR 58 SHALL set `underline_color` as an RGBA value, and SGR 59 SHALL clear it. A palette-indexed underline color SHALL resolve through the active palette, like `fg` and `bg`. Bold and dim SHALL be mutually exclusive, because the emulator stores one intensity: `SGR 1` then `SGR 2` leaves dim only, and `SGR 2` then `SGR 1` leaves bold only. A kitty unicode placeholder cell SHALL carry no `dim`, `strike`, `hidden`, `underline_style` or `underline_color`. A frontend that receives a cell without these fields SHALL treat each as its default.

#### Scenario: Default cell stays lean
- **GIVEN** a session that received `hello`
- **WHEN** the snapshot is serialized to JSON
- **THEN** the first cell holds `ch`, `fg`, `bg`, `bold`, `italic`, `underline`, `reverse` and `hyperlink` and no `dim`, `strike`, `hidden`, `underline_style` or `underline_color` key

#### Scenario: Dim, strikethrough and hidden
- **GIVEN** a session that received `ESC[2mA ESC[0m ESC[9mB ESC[0m ESC[8mC ESC[0m`
- **WHEN** the snapshot is built
- **THEN** the cell `A` has `dim` true, the cell `B` has `strike` true, and the cell `C` has `hidden` true
- **AND** the cell after `ESC[0m` has all three false

#### Scenario: Underline styles
- **GIVEN** a session that received `ESC[4mA`, `ESC[4:2mB`, `ESC[4:3mC`, `ESC[4:4mD`, `ESC[4:5mE` and `ESC[21mF`, each followed by `ESC[0m`
- **WHEN** the snapshot is built
- **THEN** `A` has `underline` true and no `underline_style`
- **AND** `B` and `F` have `underline_style` `double`, `C` has `curly`, `D` has `dotted`, `E` has `dashed`, and all six have `underline` true

#### Scenario: Underline color
- **GIVEN** a session that received `ESC[4;58;2;255;0;0mA ESC[59mB`
- **WHEN** the snapshot is built
- **THEN** `A` has `underline_color` `[255, 0, 0, 255]`
- **AND** `B` has no `underline_color`

#### Scenario: Palette-indexed underline color
- **GIVEN** a session whose palette index 1 is `[204, 85, 85, 255]` and that received `ESC[4;58;5;1mA`
- **WHEN** the snapshot is built
- **THEN** `A` has `underline_color` `[204, 85, 85, 255]`

#### Scenario: Bold and dim exclude each other
- **GIVEN** a session that received `ESC[1;2mA` and `ESC[2;1mB`
- **WHEN** the snapshot is built
- **THEN** `A` has `dim` true and `bold` false, and `B` has `bold` true and `dim` false

#### Scenario: Placeholder cells carry no decorations
- **GIVEN** a kitty unicode placeholder cell whose underline color encodes the placement id and that also has `SGR 9` and `SGR 4:3` set
- **WHEN** the snapshot is built
- **THEN** the cell has no `underline_color`, no `strike`, no `underline_style`, and `underline` false
- **AND** the placeholder still resolves to its image tile

#### Scenario: Missing fields read as defaults
- **GIVEN** a cell object without `dim`, `strike`, `hidden`, `underline_style` and `underline_color`
- **WHEN** the frontend resolves its decorations
- **THEN** it draws no dimming, no strikethrough, no hiding, and a single line only when `underline` is true

### Requirement: The canvas draws text decorations
The canvas SHALL draw a dim cell at alpha 0.5 by drawing its glyph, its strikethrough and its underline under a global alpha of 0.5, whatever the foreground color format. It SHALL draw `strike` as a line through the vertical middle of the glyph box, using the foreground color and the underline thickness. It SHALL draw no glyph and no decoration for a `hidden` cell, while its background still paints. It SHALL draw the underline in `underline_color` when present, otherwise in the foreground color. It SHALL draw `double` as two lines, `curly` as a wave, `dotted` as dots, and `dashed` as dashes, all inside the cell box and contiguous across neighboring cells with the same style. The underline plan SHALL keep every line inside the cell box: its block starts at `min(baseline + 1, cellHeight - blockHeight)`, a `double` underline keeps its two lines one thickness apart, and a `curly` wave uses amplitude 1 px in a cell under 24 px high and 2 px otherwise. A wide cell (two columns) SHALL draw one decoration across its full width, and a `curly` wave SHALL use one period per column. A reverse cell SHALL keep swapping foreground and background before any of these apply.

#### Scenario: Dim is an alpha, not a color
- **GIVEN** a cell with `fg` `[200, 100, 50, 255]`, `dim` true, and the theme colors `fg` `#ededef` and `bg` `#0a0a0b`
- **WHEN** the decoration helper plans the cell
- **THEN** it returns `drawGlyph` true, `glyphColor` `rgb(200, 100, 50)` and `alpha` `0.5`

#### Scenario: Dim on the default foreground
- **GIVEN** a dim cell with `fg` null and the theme foreground `#ededef`
- **WHEN** the decoration helper plans the cell
- **THEN** it returns `drawGlyph` true, `glyphColor` `#ededef` and `alpha` `0.5`

#### Scenario: Reverse with default colors
- **GIVEN** a reverse cell with `fg` null and `bg` null, theme foreground `#ededef` and theme background `#0a0a0b`
- **WHEN** the decoration helper plans the cell
- **THEN** `glyphColor` is `#0a0a0b`, so the text reads dark on the foreground-colored cell background

#### Scenario: Reverse with dim
- **GIVEN** a reverse and dim cell with `fg` `[200, 100, 50, 255]` and `bg` null
- **WHEN** the decoration helper plans the cell
- **THEN** `glyphColor` is the theme background, `alpha` is `0.5` and `drawGlyph` is true

#### Scenario: Dim also dims the decorations
- **GIVEN** a dim cell with `strike` true and `underline` true
- **WHEN** the decoration helper plans the cell
- **THEN** the plan has one `alpha` of `0.5` that applies to the glyph, the strike line and the underline

#### Scenario: Hidden cell plans nothing over its background
- **GIVEN** a cell with `ch` `X`, `bg` `[0, 0, 255, 255]`, `underline` true, `strike` true and `hidden` true
- **WHEN** the decoration helper plans the cell
- **THEN** `drawGlyph` is false and the underline plan and the strike plan are null

#### Scenario: Underline geometry per style
- **GIVEN** a synthetic cell of 8 x 20 px at x 0, baseline 15 (the real baseline would be 16; the input is synthetic), underline thickness 1, free height defined as `cellHeight - (baseline + 1)`
- **WHEN** the decoration helper plans each style
- **THEN** `single` returns one segment `{x: 0, y: 16, w: 8, h: 1}`
- **AND** `double` returns two segments `{x: 0, y: 16, w: 8, h: 1}` and `{x: 0, y: 18, w: 8, h: 1}`
- **AND** `dotted` returns segments of width 1 at x 0, 2, 4 and 6 on row 16
- **AND** `dashed` returns segments of width 3 at x 0 and 4 on row 16, because dot and dash phase come from the absolute x (`origin + local x`) and the period divides 8
- **AND** `curly` returns the five points `(0,17) (2,16) (4,17) (6,18) (8,17)`, where the first and last point share the same y so neighbors connect

#### Scenario: Dotted and dashed stay even across neighboring cells
- **GIVEN** two neighboring cells of 9 x 20 px at origins x 0 and x 9, thickness 1
- **WHEN** the decoration helper plans `dotted` and `dashed` for each
- **THEN** `dotted` returns dots at local x 0, 2, 4, 6, 8 for the first cell and 1, 3, 5, 7 for the second, so no two dots touch at the border
- **AND** `dashed` returns `{x: 0, w: 3}`, `{x: 4, w: 3}`, `{x: 8, w: 1}` for the first cell and `{x: 0, w: 2}`, `{x: 3, w: 3}`, `{x: 7, w: 2}` for the second

#### Scenario: Underline clamps in a small cell
- **GIVEN** a cell of 8 x 15 px, baseline 12 (free height 2), thickness 1
- **WHEN** the decoration helper plans `double` and `curly`
- **THEN** `double` returns segments at y 12 and y 14, both inside the 15 px box
- **AND** `curly` uses amplitude 1 and every point has y between 12 and 14
- **AND** the block start is `min(baseline + 1, cellHeight - blockHeight)`, where `blockHeight` is `3 * thickness` for `double` and `2 * amplitude + thickness` for `curly`; amplitude is 1 for a cell under 24 px high and 2 otherwise

#### Scenario: Wide cell decorations
- **GIVEN** a wide cell (span 2) of 16 x 20 px total width, baseline 15, thickness 1
- **WHEN** the decoration helper plans `single` and `curly`
- **THEN** `single` returns one segment of width 16 and `curly` returns the nine points `(0,17) (2,16) (4,17) (6,18) (8,17) (10,16) (12,17) (14,18) (16,17)`

#### Scenario: Strikethrough geometry
- **GIVEN** a cell of 8 x 20 px and thickness 1
- **WHEN** the decoration helper plans `strike`
- **THEN** it returns one segment `{x: 0, y: 10, w: 8, h: 1}`, with `y = floor(cellHeight / 2)`

#### Scenario: Underline color wins over the foreground
- **GIVEN** a cell with `fg` red, `underline` true and `underline_color` green
- **WHEN** the decoration helper resolves colors
- **THEN** the glyph is red and the underline is green

### Requirement: The cursor honors DECSCUSR shape and blink
The cursor snapshot SHALL carry `shape` (`block`, `underline` or `bar`) and `blink` (boolean), taken from the last DECSCUSR the program sent. `DECSCUSR 0` and a program that never sent one SHALL give a steady block, as before. `DECSCUSR 1` and `2` SHALL give a blinking and a steady block, `3` and `4` an underline, `5` and `6` a bar. The canvas SHALL draw a block over the whole cell with the glyph inverted, except that a `hidden` cell keeps no glyph under the block, an underline as a bar at the cell bottom, and a bar as a vertical line at the cell left edge. The bar and underline thickness SHALL be `max(1, floor(cellHeight / 8))` px for the underline and `max(1, floor(cellWidth / 6))` px for the bar. A blinking cursor SHALL toggle visible and hidden every 530 ms while its pane has input focus, is on screen, and the cursor is visible. A pane without input focus, a pane off screen, and a cursor hidden by DECTCEM or by scrollback SHALL draw the cursor steady and visible without any timer running. The blink SHALL resume when a pane is shown again or the window regains focus, even when no `focus` event fires on the input surface. When `prefers-reduced-motion: reduce` matches, the cursor SHALL NOT blink. Any cursor movement, shape change or visibility change SHALL restart the blink in the visible phase, with a fresh 530 ms interval. When a blinking cursor stops blinking (blur, shape change to steady, reduced motion on, pane hidden), the canvas SHALL draw it in the visible phase at once. A snapshot without `shape` or `blink` SHALL read as a steady block.

#### Scenario: Shape mapping
- **WHEN** the session receives `CSI 0 SP q`, `CSI 1 SP q`, `CSI 2 SP q`, `CSI 3 SP q`, `CSI 4 SP q`, `CSI 5 SP q` and `CSI 6 SP q` in turn
- **THEN** the cursor snapshot after each is `block/steady`, `block/blink`, `block/steady`, `underline/blink`, `underline/steady`, `bar/blink`, `bar/steady`

#### Scenario: No DECSCUSR keeps the steady block
- **GIVEN** a fresh session that sent no DECSCUSR
- **WHEN** the snapshot is built
- **THEN** the cursor has shape `block` and blink false

#### Scenario: Shape change alone re-emits
- **GIVEN** a differ that emitted a snapshot with a `block` cursor
- **WHEN** the next snapshot differs only in cursor shape `bar`
- **THEN** the differ returns an update whose cursor shape is `bar`

#### Scenario: Blink phases
- **GIVEN** a blink scheduler with `shouldRun` true, a fake interval timer, and `reconcile(true)` called at 0 ms
- **WHEN** the timer advances to 529 ms, 530 ms, 1059 ms and 1060 ms
- **THEN** the phase reads visible, hidden, hidden, visible

#### Scenario: Unfocused pane does not blink
- **GIVEN** a blink scheduler whose `shouldRun` returns false because the pane has no input focus
- **WHEN** `reconcile(true)` is called and the timer advances 530 ms
- **THEN** no interval was created and the phase is visible

#### Scenario: Reduced motion does not blink
- **GIVEN** a blink scheduler whose `shouldRun` returns false because reduced motion matches
- **WHEN** `reconcile(true)` is called and the timer advances 530 ms
- **THEN** no interval was created and the phase is visible

#### Scenario: Hidden cursor does not run the timer
- **GIVEN** a blink scheduler whose `shouldRun` returns false because the cursor is not visible
- **WHEN** `reconcile(true)` is called
- **THEN** no interval was created

#### Scenario: Activity restarts the interval
- **GIVEN** a running scheduler with the timer at 500 ms
- **WHEN** `activity()` is called and the timer advances to 1029 ms and then 1030 ms
- **THEN** the phase reads visible at 1029 ms and hidden at 1030 ms

#### Scenario: Activity on a stopped scheduler does nothing
- **GIVEN** a stopped scheduler
- **WHEN** `activity()` is called
- **THEN** no interval is created and `repaint` is not called

#### Scenario: Stopping during the hidden phase shows the cursor
- **GIVEN** a running scheduler in the hidden phase
- **WHEN** `stop()` is called
- **THEN** the phase is visible and `repaint` ran once

#### Scenario: A pane that is no longer on screen stops the timer
- **GIVEN** a running scheduler in the hidden phase and a pane that loses input focus or is hidden without a `blur` event
- **WHEN** the next tick finds `shouldRun` false
- **THEN** the scheduler stops, the phase is visible, and `repaint` ran once

#### Scenario: Re-showing a pane resumes the blink without a focus event
- **GIVEN** a stopped scheduler whose pane was hidden while the input surface kept DOM focus
- **WHEN** the pane is shown again, `shouldRun` becomes true, and `reconcile(true)` is called, with no `focus` event
- **THEN** an interval starts and the phase toggles after 530 ms

#### Scenario: Disposing clears the timer without a repaint
- **GIVEN** a running scheduler
- **WHEN** `dispose()` is called
- **THEN** the interval is cleared and `repaint` is not called

#### Scenario: A hidden cell under a block cursor shows no glyph
- **GIVEN** a block cursor over a cell with `ch` `X` and `hidden` true
- **WHEN** the helper plans the cursor
- **THEN** the plan holds the block rectangle and no glyph

#### Scenario: Cursor rectangles per shape
- **GIVEN** a cell of 8 x 20 px at column 2, row 3
- **WHEN** the helper computes the cursor rectangle
- **THEN** `block` returns `{x: 16, y: 60, w: 8, h: 20}`, `underline` returns `{x: 16, y: 78, w: 8, h: 2}`, and `bar` returns `{x: 16, y: 60, w: 1, h: 20}`

### Requirement: A row re-emits when only a text attribute changes
The differ SHALL include `dim`, `strike`, `hidden`, `underline_style` and `underline_color` in the row hash, and the cursor shape and blink in the cursor comparison. A snapshot that differs from the last emission only in one of these fields SHALL produce an update.

#### Scenario: Attribute-only change re-emits the row
- **GIVEN** a differ that emitted a row of `A` with no attributes
- **WHEN** the next snapshot holds the same `A` with `dim` true
- **THEN** the update contains that row and no other row

#### Scenario: Underline color change re-emits the row
- **GIVEN** a differ that emitted a row of an underlined `A` with `underline_color` red
- **WHEN** the next snapshot holds the same cell with `underline_color` blue
- **THEN** the update contains that row

### Requirement: A cached glyph never marks another glyph
Every glyph the terminal caches SHALL paint only inside its own cell box in the glyph cache, whatever its width class (normal, scaled to fit, wide). Ink that a font draws outside the cell (an accent above a capital, a box-drawing stroke, a block element) SHALL be cut at the cell edge, so a glyph cached earlier next to it keeps its own pixels and the screen never shows a dot or hook under an unrelated letter.

#### Scenario: Normal glyph stays in its slot
- **GIVEN** a glyph cache of 8 x 16 px cells
- **WHEN** `É` is cached as a normal-width glyph at its natural size
- **THEN** its text is drawn only while the drawing area is limited to the 8 x 16 px box of its own slot

#### Scenario: Scaled and wide glyphs stay in their slots
- **GIVEN** a glyph cache of 8 x 16 px cells
- **WHEN** a Nerd Font symbol wider than the cell is cached scaled to fit, and an emoji is cached as a wide glyph
- **THEN** each is drawn only while the drawing area is limited to its own slot box, 8 x 16 px for the symbol and 16 x 16 px for the emoji

### Requirement: Plain-text URLs and file paths open with Ctrl+click
The frontend SHALL detect `http` and `https` URLs and file paths in the rendered row text. While Ctrl is held, hovering a detected link SHALL underline it and show the pointer cursor. Ctrl+click on a detected link with no drag SHALL open it and SHALL NOT forward the click to the running app. A plain click SHALL NOT open a detected link. Ctrl+Shift+click SHALL NOT open one either and SHALL behave as a click with no link: it is the bypass that lets the app receive the click. A detected link that wraps onto the next row SHALL be joined into one link when the backend marks the first row as wrapped, and both rows SHALL be underlined.

#### Scenario: URL under Ctrl hover
- **GIVEN** row 2 holds `docs: https://example.com/a?b=1, ok`
- **WHEN** the pointer is over the `x` of `example` with Ctrl held
- **THEN** the cells covering `https://example.com/a?b=1` SHALL be underlined
- **AND** the trailing `,` SHALL NOT be underlined
- **AND** the canvas cursor SHALL be `pointer`

#### Scenario: No Ctrl, no link
- **GIVEN** row 2 holds `https://example.com`
- **WHEN** the pointer is over the URL without Ctrl
- **THEN** no cell SHALL be underlined
- **AND** a plain click SHALL NOT open anything and SHALL leave text selection to a drag

#### Scenario: Ctrl pressed while the pointer rests
- **GIVEN** the pointer rests over `https://example.com` and Ctrl is up
- **WHEN** the user presses Ctrl without moving the pointer
- **THEN** the URL SHALL be underlined and the cursor SHALL be `pointer`

#### Scenario: Output moves under a resting pointer
- **GIVEN** the pointer rests over `https://a.test` with Ctrl held and the URL is underlined
- **WHEN** a grid update replaces that row with other text, or the wheel scrolls the view
- **THEN** the underline SHALL be recomputed for the text now under the pointer, or cleared if it holds no link
- **AND** Ctrl+click SHALL open only a link that is under the pointer in the current grid

#### Scenario: Hover clears on every exit
- **GIVEN** a link is underlined
- **WHEN** the pointer enters the container margin outside the canvas, a mouse press starts, or a drag begins
- **THEN** the underline SHALL be cleared and the cursor SHALL be `default`
- **AND** streaming output during the drag or in the margin SHALL NOT bring the underline back

#### Scenario: Ctrl released while the window was away
- **GIVEN** Ctrl was held and the window lost focus before Ctrl was released
- **WHEN** the next grid update arrives
- **THEN** no detected link SHALL be underlined

#### Scenario: Ctrl+click opens a URL
- **WHEN** the user Ctrl+clicks, without dragging, a cell of `https://example.com/a`
- **THEN** `https://example.com/a` SHALL be opened with the system handler
- **AND** no mouse report SHALL be sent to the running app

#### Scenario: Wrapped URL joins both rows
- **GIVEN** a 20-column terminal where row 4 holds `see https://example.c`, row 5 holds `om/long/path`, and row 4 is marked wrapped
- **WHEN** the pointer is over row 5 with Ctrl held
- **THEN** the cells of `https://example.c` on row 4 and `om/long/path` on row 5 SHALL be underlined
- **AND** Ctrl+click SHALL open `https://example.com/long/path`

#### Scenario: Unwrapped neighbor rows are not joined
- **GIVEN** row 4 holds `https://example.c`, row 5 holds `om/long`, and row 4 is not marked wrapped
- **WHEN** the pointer is over row 4 with Ctrl held
- **THEN** only `https://example.c` SHALL be the link

#### Scenario: Hover on the right half of a wide character
- **GIVEN** `✅ PR #12` is one OSC 8 link
- **WHEN** the pointer is over the right half of the emoji
- **THEN** the whole link, emoji included, SHALL be underlined

#### Scenario: A link after an emoji lines up
- **GIVEN** row 1 holds `🚀 https://a.test` and `✅ https://a.test`
- **WHEN** the pointer is over the `a` of `a.test` with Ctrl held
- **THEN** the cells of `https://a.test` on screen SHALL be underlined, starting at column 3 (the emoji fills columns 0 and 1 and the space is column 2)

#### Scenario: Shift bypasses a detected link
- **GIVEN** an app with mouse reporting on shows `https://a.test`
- **WHEN** the user Ctrl+Shift+clicks it
- **THEN** nothing SHALL open and the app SHALL receive the click with Ctrl and Shift held

#### Scenario: Ctrl+click on a path before the check answers
- **GIVEN** the pointer is over a path candidate whose existence check has not answered
- **WHEN** the user Ctrl+clicks it
- **THEN** the file SHALL open when the check reports an existing file
- **AND** when it reports a miss, in an alternate-screen app the press and release SHALL be forwarded to the app with Ctrl held, as if no link existed

#### Scenario: Ctrl+click on a path-shaped word that is not a file
- **GIVEN** an app with mouse reporting on shows `and/or` and the user Ctrl+clicks it
- **WHEN** the existence check reports a miss
- **THEN** the app SHALL receive the click with Ctrl held
- **AND** nothing SHALL open

**Limitation:** a Ctrl+click on a URL or a path already known to exist is consumed and never reaches the app. Programs that break long lines with explicit newlines (Claude Code) produce rows with `wrapped = false`. A long URL from them opens only the fragment on the hovered row.

### Requirement: File path candidates are detected in row text
A file path candidate SHALL have one of these forms: `src/foo.ts`, `./a/b.rs:42`, `main.rs:42` (a bare name with an extension and a line), `src/foo.ts:42:7`, an absolute path, `app/[slug]/page.tsx:12` (balanced brackets and parentheses inside the path), or a `file://` URI. A trailing `.`, `,`, `;`, `:` and an unbalanced bracket, parenthesis or quote at either end is not part of the candidate, and a path inside a URL is not a separate candidate. A candidate longer than 4096 characters SHALL be ignored.

#### Scenario: Bracketed route path
- **WHEN** the pointer hovers `app/[slug]/page.tsx:12` with Ctrl held and the file exists
- **THEN** the whole `app/[slug]/page.tsx:12` SHALL be underlined, not a fragment starting at `/page.tsx`

#### Scenario: Bare name with a line
- **WHEN** the pointer hovers `main.rs:42` with Ctrl held and `main.rs` exists in the session directory
- **THEN** `main.rs:42` SHALL be underlined

#### Scenario: Overlong candidate
- **WHEN** a run of path characters is 5000 characters long
- **THEN** it SHALL NOT be a candidate and no resolver call SHALL be made

### Requirement: File paths in terminal output open in the right panel
A candidate becomes a link only when the backend reports that it resolves to an existing file inside the session workspace. Relative paths SHALL resolve first against the session's last reported working directory, then against the session directory. A path outside the session workspace, a path containing `..`, a directory, and a missing file SHALL NOT become links. An absolute path SHALL be checked against the session directory by its text before the filesystem is touched, and a path that starts with `//` or `\\` (a network path) SHALL be rejected without any filesystem call, so hovering or clicking never opens a network connection. A file link SHALL open in the right panel file view at the given line; a column is ignored. When a tab for that file is already open, the open SHALL only activate it and move its line, SHALL NOT change the tab's session, and SHALL leave a tab with unsaved edits at its current line. Free shell panes have no session workspace, so they detect URLs only, and a `file://` link in one does nothing and logs one console warning.

#### Scenario: Existing relative path with line opens in the app
- **GIVEN** a session directory `/work/proj` and the file `/work/proj/src/foo.ts` exists
- **WHEN** the user Ctrl+clicks `src/foo.ts:42:7` in the terminal output
- **THEN** the right panel SHALL open `/work/proj/src/foo.ts` at line 42

#### Scenario: Network and outside paths are never resolved
- **WHEN** the terminal output holds `//host/share/x.ts` or an absolute path outside the session directory
- **THEN** the resolver SHALL report no file and SHALL NOT canonicalize that path

#### Scenario: Already open file moves to the new line
- **GIVEN** the tab for `src/foo.ts` of this session is open at line 10 with no unsaved edits
- **WHEN** the user Ctrl+clicks `src/foo.ts:42`
- **THEN** the same tab SHALL become active and show line 42
- **AND** the tab's session SHALL be unchanged

#### Scenario: A tab opened elsewhere is the same tab
- **GIVEN** the user opened `src/foo.ts` from the file browser (tab path `src/foo.ts`), or a deep link opened `/work/proj/src/foo.ts` for the same session
- **WHEN** the user Ctrl+clicks `src/foo.ts:42` in that session's terminal
- **THEN** exactly one tab for the file SHALL exist, active and at line 42
- **AND** a tab of another session with the same relative path SHALL NOT be touched or reused

#### Scenario: Unsaved edits are never lost
- **GIVEN** the tab for `src/foo.ts`, opened from the file browser, has unsaved edits
- **WHEN** the user Ctrl+clicks `src/foo.ts:42`, from this or another session's terminal
- **THEN** the tab SHALL become active with its edits and its line unchanged
- **AND** the tab's session SHALL be unchanged

#### Scenario: An edit typed in the file view counts as unsaved
- **GIVEN** the tab for `src/foo.ts`, opened from the file browser, is at line 10 and the user typed ` EDITX` on line 6 without saving
- **WHEN** the user Ctrl+clicks `src/foo.ts:30`
- **THEN** the tab SHALL be listed as having unsaved edits and SHALL become active with ` EDITX` kept and its line still 10
- **AND** after the user saves the file the tab SHALL be listed without unsaved edits, and a Ctrl+click on `src/foo.ts:30` SHALL move it to line 30

#### Scenario: Repeated Ctrl+click on the same line
- **GIVEN** the tab for `src/foo.ts` is open at line 42
- **WHEN** the user scrolls the editor away and Ctrl+clicks `src/foo.ts:42` again
- **THEN** the tab SHALL become active and the editor view SHALL NOT scroll again, because the line did not change

#### Scenario: Trailing punctuation is not part of the path
- **WHEN** the pointer hovers `src/foo.ts:42,` or `(src/foo.ts)` or `'src/foo.ts'` with Ctrl held, and the file exists
- **THEN** only `src/foo.ts:42`, `src/foo.ts` and `src/foo.ts` SHALL be underlined, without the punctuation

#### Scenario: Missing file is not a link
- **GIVEN** `src/gone.ts` does not exist in the session directory
- **WHEN** the pointer hovers `src/gone.ts:3` with Ctrl held
- **THEN** no cell SHALL be underlined and the cursor SHALL stay `default`

#### Scenario: Path outside the workspace is not a link
- **GIVEN** the session directory is `/work/proj` and `/etc/hosts` exists
- **WHEN** the pointer hovers `/etc/hosts` with Ctrl held
- **THEN** no cell SHALL be underlined

#### Scenario: Parent traversal is not a link
- **WHEN** the pointer hovers `../secret.txt` with Ctrl held
- **THEN** no cell SHALL be underlined

#### Scenario: Directory is not a link
- **GIVEN** `src` is a directory in the session directory
- **WHEN** the pointer hovers `src/` with Ctrl held
- **THEN** no cell SHALL be underlined

### Requirement: Opened links pass a scheme allowlist
Every URI the terminal opens, from OSC 8 or from detection, SHALL have one of the schemes `http`, `https`, `mailto` or `file`, compared case-insensitively. A `file` URI SHALL have an empty host or `localhost`, and SHALL open through the in-app file flow, never through the OS handler. A URI with any other scheme, or one that does not parse, SHALL NOT be opened and SHALL log a console warning naming the scheme.

#### Scenario: Allowed schemes open
- **WHEN** the user clicks OSC 8 links with the URIs `https://a.test`, `HTTP://a.test`, and `mailto:me@a.test`
- **THEN** each one SHALL be passed to the system handler

#### Scenario: Other schemes are refused
- **WHEN** the user clicks an OSC 8 link whose URI is `tel:+1555`, `javascript:alert(1)`, `ssh://host`, or `vscode://file/x`
- **THEN** nothing SHALL open
- **AND** one console warning SHALL be logged

#### Scenario: Scheme case is normalized
- **WHEN** the user clicks an OSC 8 link whose URI is `HTTP://a.test`
- **THEN** the system handler SHALL receive the normalized `http://a.test/`

#### Scenario: Malformed percent escape is refused
- **WHEN** the user clicks an OSC 8 link whose URI is `file:///work/a%zz.ts`
- **THEN** nothing SHALL open and no error SHALL surface beyond one console warning

#### Scenario: Remote file host is refused
- **WHEN** the user clicks an OSC 8 link whose URI is `file://other-host/etc/passwd`
- **THEN** nothing SHALL open

### Requirement: Grid rows are indexed by screen column
Each grid row sent to the frontend SHALL hold one cell per screen column, so that index `i` is column `i`. The cell after a double-width character SHALL be an empty continuation cell with an empty `ch`. Copy text built from cells SHALL therefore not gain a space after a wide character.

#### Scenario: Continuation cell follows a wide character
- **GIVEN** the program writes `✅ x`
- **WHEN** the row is snapshotted
- **THEN** cell 0 SHALL hold `✅`, cell 1 SHALL have an empty `ch`, cell 2 SHALL hold a space and cell 3 SHALL hold `x`

#### Scenario: Continuation inherits the attributes of its wide cell
- **GIVEN** the program writes `✅` inside an OSC 8 link to `https://a.test` with a red background
- **WHEN** the row is snapshotted
- **THEN** cell 1 SHALL carry the same hyperlink and background as cell 0

#### Scenario: CJK text keeps two columns per character
- **GIVEN** the program writes `中文`
- **WHEN** the row is snapshotted
- **THEN** cells 0 to 3 SHALL hold `中`, empty, `文`, empty
- **AND** the canvas SHALL draw each character across two cells, with no gap and no default-background band

#### Scenario: Row with no wide characters is unchanged
- **WHEN** the program writes `abc`
- **THEN** cells 0, 1 and 2 SHALL hold `a`, `b` and `c`

### Requirement: Grid rows report whether they wrap
Each grid row sent to the frontend SHALL carry a `wrapped` flag that is true when the emulator marked the row as continuing on the next row. The grid-update contract SHALL keep sending only changed rows, and a change of the flag alone SHALL count as a row change.

#### Scenario: Wrapped row is flagged
- **GIVEN** a terminal with 10 columns
- **WHEN** the program writes 15 characters without a newline
- **THEN** the first row SHALL be sent with `wrapped = true`
- **AND** the second row SHALL be sent with `wrapped = false`

#### Scenario: Flag change alone re-sends the row
- **GIVEN** the differ already emitted a row with identical cells and `wrapped = false`
- **WHEN** the same cells are snapshotted with `wrapped = true`
- **THEN** the differ SHALL include that row in the next update

### Requirement: OSC 52 writes reach the system clipboard
When a program in the PTY writes an OSC 52 sequence that sets the clipboard selection, the emulator SHALL hand the decoded text to Nergal, and Nergal SHALL write it to the system clipboard through the same path as copy-on-select. The write SHALL accept the `c` selection and the empty selection. A write to the primary selection (`p`) SHALL be ignored, and so SHALL a write whose decoded text is empty. Any other selection letter reaches the clipboard path as the emulator reports it, which is the clipboard. A payload larger than 1 MiB (1,048,576 bytes) decoded SHALL be dropped without touching the clipboard. A write that reaches the clipboard SHALL raise a toast that names the writing session, "<session name> wrote to the clipboard" (a terminal with no session name reads "A terminal"), and the toast of one session SHALL NOT be deduplicated against another session or against the "Copied to clipboard" toast of the user's own copy. A dropped write SHALL raise the toast "Clipboard write blocked: over 1 MiB". Several writes in one chunk of PTY output SHALL produce one clipboard write holding the last text, and writes from different chunks SHALL reach the clipboard in the order the program sent them. An OSC 52 clear (`ESC]52;c BEL`), an empty write (`ESC]52;c;BEL`), and an OSC 52 query (payload `?`), SHALL NOT change the clipboard and SHALL NOT write any reply to the PTY. The toast SHALL NOT take keyboard focus away from whatever held it, be it a terminal or a find bar input. Aux shells and free shells SHALL behave like agent sessions.

#### Scenario: Text is copied
- **WHEN** the PTY output contains `ESC ] 52 ; c ; aGVsbG8= BEL`
- **THEN** the system clipboard SHALL hold `hello`
- **AND** the toast "<session name> wrote to the clipboard" SHALL show

#### Scenario: Writers are not merged
- **WHEN** sessions `a` and `b` each write through OSC 52 within 1 second
- **THEN** two toasts SHALL show, "a wrote to the clipboard" and "b wrote to the clipboard"

#### Scenario: Empty selection field is accepted
- **WHEN** the PTY output contains `ESC ] 52 ; ; aGVsbG8= ESC \`
- **THEN** the system clipboard SHALL hold `hello`

#### Scenario: Primary selection is ignored
- **WHEN** the PTY output contains `ESC ] 52 ; p ; aGVsbG8= BEL`
- **THEN** the system clipboard SHALL NOT change
- **AND** no toast SHALL show

#### Scenario: Oversized payload is dropped
- **WHEN** the PTY output carries an OSC 52 payload that decodes to 1,048,577 bytes
- **THEN** the system clipboard SHALL NOT change
- **AND** the toast "Clipboard write blocked: over 1 MiB" SHALL show

#### Scenario: Payload at the cap is accepted
- **WHEN** the PTY output carries an OSC 52 payload that decodes to exactly 1,048,576 bytes
- **THEN** the system clipboard SHALL hold that text

#### Scenario: Query gets no answer
- **WHEN** the PTY output contains `ESC ] 52 ; c ; ? BEL`
- **THEN** the emulator SHALL write nothing to the PTY
- **AND** the system clipboard SHALL NOT change

#### Scenario: Clear does not touch the clipboard
- **GIVEN** the clipboard holds `keep`
- **WHEN** the PTY output contains `ESC ] 52 ; c BEL`
- **THEN** the system clipboard SHALL hold `keep`

#### Scenario: Empty write does not touch the clipboard
- **GIVEN** the clipboard holds `keep`
- **WHEN** the PTY output contains `ESC ] 52 ; c ; BEL`
- **THEN** the system clipboard SHALL hold `keep`
- **AND** no toast SHALL show

#### Scenario: Writes land in order
- **WHEN** a 1 MiB OSC 52 write is followed in a later chunk by the write `small`
- **THEN** the system clipboard SHALL hold `small` once both complete

#### Scenario: Toast keeps the focus where it was
- **GIVEN** the user types in terminal A while a background session B emits an OSC 52 write
- **WHEN** the toast appears
- **THEN** terminal A SHALL still hold keyboard focus, and so SHALL a find bar input that held it

#### Scenario: Last write in a chunk wins
- **WHEN** one chunk of PTY output contains OSC 52 writes of `one` then `two`
- **THEN** the system clipboard SHALL hold `two` after a single write

### Requirement: Triple click selects a logical line
A triple click (the third left press of a click series, `MouseEvent.detail` equal to 3) on a terminal cell SHALL select the whole logical line under the pointer and copy it to the system clipboard with the toast "Copied to clipboard". The logical line is the chain of rows linked by the per-row `wrapped` flag, limited to the rows the frontend holds. With no wrapped link, the logical line is the visual row. The copied text SHALL join the rows of a wrapped chain without a newline, SHALL drop trailing blanks of the last row only, and SHALL copy a double-width character once (its empty continuation cell adds no text). The selection highlight SHALL cover the chain from column 0 of its first row to the last column of its last row. A double click SHALL keep selecting one word, and the third press SHALL replace the double-click selection. A triple click SHALL NOT send a mouse report to the running app.

#### Scenario: One row line
- **GIVEN** row 5 holds `cargo test --all` followed by blanks and is not wrapped
- **WHEN** the user triple-clicks any cell of row 5
- **THEN** row 5 SHALL be highlighted
- **AND** the clipboard SHALL hold `cargo test --all`

#### Scenario: Wrapped line is one selection
- **GIVEN** a 10-column terminal where row 2 holds `0123456789` marked wrapped and row 3 holds `abc`
- **WHEN** the user triple-clicks a cell of row 3
- **THEN** rows 2 and 3 SHALL be highlighted
- **AND** the clipboard SHALL hold `0123456789abc` with no newline

#### Scenario: Blank row
- **GIVEN** row 7 holds only blanks
- **WHEN** the user triple-clicks row 7
- **THEN** the clipboard SHALL NOT change and no toast SHALL show

#### Scenario: Double click still selects a word
- **GIVEN** row 5 holds `cargo test --all`
- **WHEN** the user double-clicks the `t` of `test`
- **THEN** `test` SHALL be selected and copied

#### Scenario: Triple click over a mouse-reporting TUI
- **GIVEN** the running app has mouse tracking on in the alt screen
- **WHEN** the user triple-clicks a row
- **THEN** the row SHALL be selected and copied
- **AND** no mouse press and no mouse release SHALL be reported for the third click
- **AND** the first two clicks SHALL still reach the app as ordinary clicks

#### Scenario: Double-width characters copy once
- **GIVEN** a row holding the cells `中`, an empty continuation cell, `文` and an empty continuation cell
- **WHEN** the user triple-clicks that row
- **THEN** the clipboard SHALL hold `中文`

### Requirement: The terminal searches the screen and the scrollback
The backend SHALL provide a search over one terminal's screen and scrollback, given a query and a case-sensitivity flag. It SHALL return every match in order from the oldest row to the newest, each match as one segment per row it touches: a stable row index, a start column and an end column (inclusive). The stable row index SHALL stay valid while new output arrives and SHALL stop resolving once the row leaves the scrollback. A match SHALL be found across the rows of a wrapped chain. Matching is by character, case-insensitive unless the flag is set. An empty query, and a query longer than 256 characters, SHALL return no matches. The result SHALL hold at most 10,000 matches and SHALL report when it was truncated. The result SHALL report whether it came from the alternate screen and the reflow epoch of the terminal, a counter that increases whenever the column count changes (a column change rewraps the scrollback, so stable rows then point at other content). A second command SHALL take a stable row and the epoch of the search it came from. It SHALL scroll the primary screen so that the row sits in the middle of the viewport, clamped to the available history, and answer `scrolled`. It SHALL change nothing and answer `stale` when the epoch differs or the row is outside the scrollback, and answer `unavailable` on the alt screen. The command SHALL validate the row before use, so a row far outside the scrollback never panics the session.

#### Scenario: Find in scrollback
- **GIVEN** a 5-row terminal that printed `line1` to `line20`, so `line1` is in scrollback
- **WHEN** the search runs with query `line1` and case-insensitive
- **THEN** the matches SHALL be `line1`, `line10` to `line19`, in oldest-to-newest order
- **AND** the first match SHALL have a stable row index lower than the first visible row

#### Scenario: Case-insensitive by default
- **GIVEN** the screen holds `Error: boom` and `error again`
- **WHEN** the search runs with query `ERROR` and case-sensitive off
- **THEN** it SHALL return two matches
- **AND** with case-sensitive on it SHALL return none

#### Scenario: Match across a wrapped row
- **GIVEN** a 10-column terminal where the program wrote `hello world`, so row 0 holds `hello worl` marked wrapped and row 1 holds `d`
- **WHEN** the search runs with query `world`
- **THEN** it SHALL return one match with two segments: row 0 columns 6 to 9 and row 1 column 0

#### Scenario: Wide characters keep column positions
- **GIVEN** a row holding `ab` + a double-width character + `cd`
- **WHEN** the search runs with query `cd`
- **THEN** the segment SHALL start at column 4 and end at column 5

#### Scenario: Alt screen is searched
- **GIVEN** the program is on the alternate screen showing `menu: save`
- **WHEN** the search runs with query `save`
- **THEN** it SHALL return one match and report `altScreen`

#### Scenario: Overlong query
- **WHEN** the search runs with a query of 257 characters
- **THEN** it SHALL return no matches

#### Scenario: Empty query
- **WHEN** the search runs with an empty query
- **THEN** it SHALL return no matches

#### Scenario: Match cap
- **GIVEN** more than 10,000 rows each holding `x`
- **WHEN** the search runs with query `x`
- **THEN** it SHALL return 10,000 matches and report `truncated`

#### Scenario: Scroll to a match
- **GIVEN** a 5-row terminal with 100 rows of history and a match 50 rows above the live bottom
- **WHEN** the scroll command runs for that match's stable row
- **THEN** the row SHALL be visible at viewport row index 2

#### Scenario: Scroll survives output that arrived before it
- **GIVEN** a terminal scrolled up, with 5 new lines of output since the last snapshot
- **WHEN** the scroll command runs for a stable row and the next snapshot is taken
- **THEN** that row SHALL be visible at viewport row index 2, not moved up by the 5 new lines

#### Scenario: Scroll to the oldest row
- **GIVEN** the same terminal and a match on the oldest history row
- **WHEN** the scroll command runs for that row
- **THEN** the scroll offset SHALL clamp to the maximum offset
- **AND** the row SHALL be visible at viewport row index 0

#### Scenario: Scroll to a vanished row
- **WHEN** the scroll command runs for a stable row that scrolled out of the scrollback
- **THEN** it SHALL answer `stale` and the scroll offset SHALL NOT change

#### Scenario: Scroll with an out-of-range row
- **WHEN** the scroll command runs with the stable row `-1`, the minimum or the maximum 64-bit value
- **THEN** it SHALL answer `stale`, the session SHALL stay usable and the scroll offset SHALL NOT change

#### Scenario: Scroll after a column resize
- **GIVEN** a search ran at 80 columns and the terminal was then resized to 60 columns
- **WHEN** the scroll command runs with the epoch of that search
- **THEN** it SHALL answer `stale` and the scroll offset SHALL NOT change

#### Scenario: Scroll on the alt screen
- **GIVEN** the program is on the alternate screen
- **WHEN** the scroll command runs
- **THEN** it SHALL answer `unavailable` and the scroll offset SHALL NOT change

### Requirement: The find bar drives the search
The find bar SHALL be a small bar anchored to the top right of the terminal it searches. It SHALL hold a text input, a match counter, a case toggle, previous and next buttons, and a close button. Typing SHALL search after a pause of at most 150 ms, with the query as written. The counter SHALL read `n of m`, or `No results` for a non-empty query with no match. When the search is truncated the counter SHALL read `n of 10000+`. The search is a snapshot: matches are computed when the query or the case toggle changes, and on Enter and Shift+Enter when the snapshot is stale. New output SHALL NOT change the matches, the counter or the viewport. Matches of the snapshot that are inside the visible viewport SHALL be highlighted on the canvas, and the current match SHALL be drawn in a stronger color. Enter SHALL go to the next match and Shift+Enter to the previous, wrapping around. Enter and Shift+Enter SHALL navigate only from the input: on a focused button of the bar, Enter SHALL activate that button. Enter pressed while an input method is composing SHALL NOT navigate. Only a query change, Enter and Shift+Enter SHALL scroll the viewport to a match. For a new query the current match SHALL be the newest match at or above the last visible row, or the first match when every match is below it. The snapshot is stale when the reflow epoch or the screen (primary versus alternate) differs from the one it was taken on, or when the scroll command answers `stale`. The reflow epoch counts column changes, so a column change followed by a return to the same column count is still stale. While it is stale no highlight SHALL show, and Enter or Shift+Enter SHALL run a new search, as for a new query, and go to the match it picks, with no further step. Enter pressed while a typed query is still waiting for its search SHALL run that search at once and go to the match it picks. Only the latest search request SHALL be applied: a response for an older request, for a closed bar or for a removed terminal SHALL be ignored, and at most one search SHALL run at a time. Esc SHALL close the bar, remove every highlight and return keyboard focus to the terminal. `Ctrl+Shift+F` with the bar already open SHALL focus the input and select its text, keeping the query. The bar SHALL keep the input focused against zone changes and clicks on the bar, and a click on the bar SHALL set the focus zone and the focused pane of the terminal it belongs to. A terminal hidden without a blur event SHALL NOT keep the focus guard on. Tab SHALL move focus inside the bar in the center terminal and in the quake shell. While the bar is open the scroll indicator SHALL move below it. Typing, Tab and Esc in the bar SHALL NOT reach the PTY. A click on any control of the bar, or Tab onto one, SHALL keep keyboard focus in the bar, and an explicit request to focus the terminal (`Ctrl+Ñ`, the focus-terminal shortcut, `leader .`) SHALL move focus to the terminal and leave the bar open. When the scroll command answers `unavailable` (alt screen) Enter SHALL still advance the current match and the counter, repaint the current highlight and not scroll. Enter pressed while the search for the typed query is in flight SHALL go to that search's picked match when it arrives and SHALL NOT navigate the previous query's matches. The bar and its state SHALL belong to one terminal: another terminal's search is not affected.

#### Scenario: Type to search and highlight
- **GIVEN** the find bar is open over a terminal showing `build ok` and `build failed`
- **WHEN** the user types `build`
- **THEN** the counter SHALL read `2 of 2`, the newest match at or above the last visible row being current
- **AND** both words SHALL be highlighted, `build failed` in the current-match color

#### Scenario: Next and previous wrap around
- **GIVEN** the counter reads `2 of 2`
- **WHEN** the user presses Enter
- **THEN** the counter SHALL read `1 of 2`
- **AND** pressing Shift+Enter SHALL return to `2 of 2`

#### Scenario: Next scrolls into scrollback
- **GIVEN** the only match for `deploy` is 300 rows above the viewport
- **WHEN** the user types `deploy`
- **THEN** the viewport SHALL scroll so that match is visible
- **AND** the scroll indicator SHALL show

#### Scenario: No results
- **WHEN** the user types `zzzzqq` and nothing matches
- **THEN** the counter SHALL read `No results`
- **AND** no highlight SHALL show

#### Scenario: Escape closes and refocuses
- **GIVEN** the find bar is open with highlights
- **WHEN** the user presses Esc
- **THEN** the bar SHALL close and the highlights SHALL disappear
- **AND** the next typed character SHALL reach the terminal

#### Scenario: Enter on a focused button activates it
- **GIVEN** the find bar shows `1 of 3` and the user moved focus with Tab to the close button
- **WHEN** the user presses Enter
- **THEN** the bar SHALL close
- **AND** the counter SHALL NOT have moved to `2 of 3` before closing

#### Scenario: Keys stay in the bar
- **GIVEN** the find bar input has focus
- **WHEN** the user types `ls` and presses Tab
- **THEN** the PTY SHALL receive no input

#### Scenario: Case toggle
- **GIVEN** the screen holds `Error: boom` and `error again`, and the query is `error`
- **WHEN** the user turns the case toggle on
- **THEN** the counter SHALL read `1 of 1`
- **AND** the one highlighted match SHALL be the one in `error again`

#### Scenario: New output does not touch the snapshot
- **GIVEN** the find bar shows `1 of 1` for `ok` and the viewport is scrolled to that match
- **WHEN** the program prints 50 more lines, 10 of them containing `ok`
- **THEN** the counter SHALL still read `1 of 1`
- **AND** the viewport and the highlights SHALL NOT change because of the output
- **AND** pressing Enter SHALL NOT yet search again, because the snapshot is not stale

#### Scenario: Enter after a column resize searches again
- **GIVEN** the bar shows `2 of 5` for `deploy` at 80 columns
- **WHEN** the terminal is resized to 60 columns
- **THEN** the highlights SHALL disappear and the counter SHALL stay `2 of 5`
- **AND** pressing Enter SHALL run a new search and go to the match it picks, with the counter showing the new total

#### Scenario: Enter after the match scrolled out of the scrollback
- **GIVEN** the bar shows `1 of 3` and the first match is the oldest row
- **WHEN** later output pushes that row out of the scrollback and the user presses Shift+Enter
- **THEN** the scroll command SHALL answer `stale`
- **AND** a new search SHALL run and the viewport SHALL go to the match it picks

#### Scenario: Column round trip is still stale
- **GIVEN** the bar shows `2 of 5` at 80 columns
- **WHEN** the terminal is resized to 60 columns, receives output, and is resized back to 80 columns
- **THEN** the highlights SHALL stay hidden and pressing Enter SHALL run a new search

#### Scenario: Click on a bar button keeps the focus
- **GIVEN** the right panel holds focus and the bar is open
- **WHEN** the user clicks the next button
- **THEN** the focus zone SHALL become `terminal` and keyboard focus SHALL stay in the bar, so a following Enter reaches the bar and not the PTY

#### Scenario: Focus the terminal on request
- **GIVEN** the find input holds focus
- **WHEN** the user presses `Ctrl+Ñ` or the focus-terminal shortcut
- **THEN** the terminal SHALL take keyboard focus and the bar SHALL stay open

#### Scenario: Enter while the typed query is searching
- **GIVEN** the bar shows matches for `dep` and the search for `deploy` is in flight
- **WHEN** the user presses Enter
- **THEN** no scroll SHALL happen for the `dep` matches and no second search SHALL start
- **AND** when the `deploy` search answers, the viewport SHALL go to the match it picks

#### Scenario: Enter on the alternate screen
- **GIVEN** the bar holds matches taken on the alternate screen and the scroll command answers `unavailable`
- **WHEN** the user presses Enter
- **THEN** the counter and the current highlight SHALL advance and the viewport SHALL NOT scroll

#### Scenario: Screen switch hides the highlights
- **GIVEN** the bar shows `2 of 5` on the primary screen
- **WHEN** the program enters the alternate screen
- **THEN** the highlights SHALL disappear and the counter SHALL stay `2 of 5`
- **AND** pressing Enter SHALL search the alternate screen

#### Scenario: Enter before the debounce fires
- **GIVEN** the user typed `deploy` 50 ms ago
- **WHEN** the user presses Enter
- **THEN** the search SHALL run at once and the viewport SHALL go to the match it picks
- **AND** exactly one search SHALL have run for the query

#### Scenario: Stale response is dropped
- **GIVEN** a search for `ab` is in flight and the user types `abc`
- **WHEN** the response for `ab` arrives after the response for `abc`
- **THEN** the counter SHALL still show the result for `abc`

#### Scenario: Current match at the live bottom
- **GIVEN** the viewport is at the live bottom and every match for `deploy` is in history
- **WHEN** the user types `deploy`
- **THEN** the current match SHALL be the newest match, and the viewport SHALL scroll to it

#### Scenario: Open from another zone keeps the input focus
- **GIVEN** the right panel holds focus
- **WHEN** the user presses `Ctrl+Shift+F`
- **THEN** the find input SHALL hold focus after the zone change settles
- **AND** a click on the bar SHALL NOT move focus to the terminal

#### Scenario: Click on the bar sets the zone
- **GIVEN** the right panel holds focus and a find bar is open in the second pane
- **WHEN** the user clicks the bar input
- **THEN** the focus zone SHALL be `terminal` and the focused pane SHALL be the second pane

#### Scenario: Open bar and Ctrl+Shift+F
- **GIVEN** the bar is open with the query `deploy` and the input is not focused
- **WHEN** the user presses `Ctrl+Shift+F`
- **THEN** the input SHALL hold focus with `deploy` selected and no search SHALL run

#### Scenario: Hidden terminal does not keep the focus guard
- **GIVEN** the find input holds focus and the user switches to another session, hiding the terminal without a blur event
- **WHEN** the terminal is shown again and the focus zone becomes `terminal`
- **THEN** the terminal's own input SHALL receive focus

#### Scenario: Tab stays in the bar
- **GIVEN** the find bar is open over a quake shell
- **WHEN** the user presses Tab
- **THEN** focus SHALL move to the next control of the bar and the PTY SHALL receive no input

#### Scenario: Works in an aux shell
- **GIVEN** an aux shell in the quake overlay with output
- **WHEN** the find bar opens there and the user types a query
- **THEN** the matches SHALL come from that shell's own screen and scrollback

### Requirement: Grid updates report the first visible row
Each grid update and snapshot SHALL carry `viewportTop`, the stable row index of the first row of the visible window, so the frontend can place search matches, and `reflowEpoch`, the counter that increases whenever the column count changes. The differ SHALL treat a change of either as a reason to emit an update.

#### Scenario: Viewport top follows scrolling
- **GIVEN** a terminal at the live bottom with `viewportTop` equal to V
- **WHEN** the user scrolls 3 lines up
- **THEN** the next update SHALL carry `viewportTop` equal to V - 3

#### Scenario: Reflow epoch follows column changes
- **GIVEN** a terminal at 80 columns with `reflowEpoch` equal to E
- **WHEN** it is resized to 60 columns and back to 80 columns
- **THEN** the next update SHALL carry `reflowEpoch` equal to E + 2, and a rows-only resize SHALL leave it unchanged

#### Scenario: Viewport top follows output
- **GIVEN** a terminal pinned to the live bottom with a full scrollback ring that discards its oldest rows
- **WHEN** one new line scrolls in
- **THEN** the next update SHALL carry the stable index of the new first visible row

### Requirement: End returns a scrolled-back view to the live bottom
While the primary screen is scrolled back (scroll offset above 0) and the terminal has focus, End with no modifier SHALL move the view to the live bottom and SHALL NOT send a byte to the PTY. At offset 0, End SHALL reach the PTY. Any other key the terminal sends to the PTY, and a paste, SHALL also move the view to the live bottom, in agent panes, free shell panes and quake shells alike; the key or the paste still reaches the PTY. A key the terminal does not send (a lone modifier, an app shortcut) SHALL NOT move the view. The scroll indicator SHALL read `Scrolled — type or press End to return`, or `Scrolled — Esc closes search, then End returns` while the find bar is open, since End there moves the input caret.

#### Scenario: End while scrolled back returns to the live bottom
- **GIVEN** a terminal scrolled 30 rows into history, with keyboard focus in the terminal
- **WHEN** the user presses End
- **THEN** the view SHALL move to scroll offset 0
- **AND** no byte SHALL reach the PTY

#### Scenario: End at the live bottom reaches the shell
- **GIVEN** a terminal at scroll offset 0 with keyboard focus in the terminal
- **WHEN** the user presses End
- **THEN** the key SHALL reach the PTY and the view SHALL stay at offset 0

#### Scenario: Typing while scrolled back returns to the live bottom
- **GIVEN** a free shell pane, an agent pane or a quake shell scrolled 30 rows into history, with keyboard focus in the terminal
- **WHEN** the user types `e`
- **THEN** the view SHALL move to scroll offset 0
- **AND** `e` SHALL reach the PTY

#### Scenario: A paste while scrolled back returns to the live bottom
- **GIVEN** a terminal scrolled 30 rows into history
- **WHEN** the user pastes `echo typed`
- **THEN** the view SHALL move to scroll offset 0 and the pasted text SHALL reach the PTY

#### Scenario: The scroll indicator names the keys that work
- **GIVEN** a terminal scrolled back into history
- **WHEN** the find bar is closed
- **THEN** the scroll indicator SHALL read `Scrolled — type or press End to return`
- **AND** with the find bar open it SHALL read `Scrolled — Esc closes search, then End returns`

### Requirement: Terminal alerts reach Nergal
Every terminal SHALL install an alert handler on its wezterm-term `Terminal` for BEL, and SHALL read toast notifications from the parsed actions: OSC 9 (including text that contains `;`), OSC 777;notify and OSC 99. Each alert SHALL carry the terminal key (`<session>` for the agent terminal, `<session>::<shell>` for an auxiliary shell, `free::<shell>` for a free shell pane), the owning session id (`null` for a free shell) and the pty id. Toast text SHALL have control characters and invisible format characters (bidi controls such as U+202E, zero-width characters, the byte order mark) removed; the title SHALL be cut to 80 characters and the body to 400. A toast whose title and body are both empty after cleaning SHALL be dropped. An OSC 9 whose whole text is a number from 1 to 12 is a ConEmu command, not a notification, and SHALL be dropped; so SHALL `OSC 9;<n>;...` for `n` from 1 to 12 except 4. The body of OSC 777;notify SHALL keep `;` characters after the title. A toast from the agent terminal of a Claude Code session SHALL be dropped, because Claude Code notifies through Nergal hooks (`Notification`, `Stop`, plan and question hooks). A toast from the agent terminal of a Codex session SHALL be kept: Codex installs no `Notification` or permission hook, so its OSC 9 approval request is the only signal. Toasts from auxiliary shells and free shells SHALL be kept. BEL and progress SHALL apply to every terminal.

#### Scenario: OSC 9 becomes a program notification
- **GIVEN** an auxiliary shell `S1::x1` of session `S1`
- **WHEN** the PTY output contains `ESC ] 9 ; Build finished BEL`
- **THEN** the terminal SHALL report one notify alert with no title, body `Build finished`, terminal key `S1::x1` and owner `S1`

#### Scenario: OSC 777 notify carries a title
- **WHEN** a shell terminal receives `ESC ] 777 ; notify ; Deploy ; Done in 12s BEL`
- **THEN** it SHALL report one notify alert with title `Deploy` and body `Done in 12s`

#### Scenario: OSC 777 body keeps semicolons
- **WHEN** a shell terminal receives `ESC ] 777 ; notify ; Deploy ; step 1; step 2 BEL`
- **THEN** the body SHALL be `step 1; step 2`

#### Scenario: OSC 9 text with a semicolon is kept whole
- **WHEN** a shell terminal receives `ESC ] 9 ; step 1; step 2 BEL`
- **THEN** it SHALL report one notify alert with body `step 1; step 2`

#### Scenario: ConEmu commands are not notifications
- **WHEN** a shell terminal receives `ESC ] 9 ; 9 ; /srv/app BEL`, `ESC ] 9 ; 12 BEL`, `ESC ] 9 ; 5 BEL` and `ESC ] 9 ; 1 ; 100 BEL`
- **THEN** it SHALL report no notify alert

#### Scenario: Control characters are removed
- **WHEN** a shell terminal receives an OSC 9 whose body is `ok`, TAB, `done`, DEL (0x7f)
- **THEN** the reported body SHALL be `okdone`

#### Scenario: Long text is cut
- **WHEN** an OSC 777 notify carries a 200-character title and a 1000-character body
- **THEN** the reported title SHALL have 80 characters and the body 400

#### Scenario: Claude Code terminal toasts are dropped
- **GIVEN** the agent terminal of a Claude Code session
- **WHEN** it receives `ESC ] 9 ; Needs input BEL`, an OSC 777 notify and an OSC 99 notification
- **THEN** no notify alert SHALL be emitted to the frontend
- **AND** a BEL and an `OSC 9;4;1;50` on the same terminal SHALL still be emitted

#### Scenario: Codex terminal toasts are kept
- **GIVEN** the agent terminal of a Codex session
- **WHEN** it receives `ESC ] 9 ; approval-requested BEL`
- **THEN** one notify alert SHALL be emitted to the frontend

#### Scenario: Free shell has no owner
- **WHEN** the terminal `free::x9` receives `ESC ] 9 ; Done BEL`
- **THEN** the notify alert SHALL carry owner `null` and terminal key `free::x9`

### Requirement: Alerts are limited with a trailing edge
The terminal SHALL apply flood limits when alerts are drained, from a drain loop that wakes at the next deadline, so a held alert is delivered even when no more PTY bytes arrive. Notify alerts SHALL pass at most one per 2 seconds per terminal: the first passes at once, later ones in the window replace one held alert, and the held alert (the newest) SHALL pass when the window ends. Bell alerts SHALL pass at most one per second, extras dropped. Progress alerts SHALL pass at most one per 100 ms whatever their type: the first outside the window passes at once, any later event, a state change or a removal included, replaces the held one, and the held event (the newest) SHALL pass when the window ends. Not-yet-drained raw progress events SHALL be coalesced the same way, so a flood cannot grow the queue. The final drain after the terminal closes SHALL release every held and every not-yet-drained toast at once, in order, before the progress removal, and SHALL discard a held progress update.

#### Scenario: Burst keeps the last toast
- **WHEN** a shell terminal receives `ESC ] 9 ; Step 1 done BEL` at t=0 and `ESC ] 9 ; Build finished BEL` at t=1.0 s
- **THEN** it SHALL pass `Step 1 done` at t=0 and `Build finished` at t=2.0 s, and nothing else

#### Scenario: Twenty toasts in one second
- **WHEN** a shell terminal receives 20 OSC 9 toasts within 1 second
- **THEN** it SHALL pass exactly two: the first at once and the last at the end of the 2-second window

#### Scenario: Bell burst is debounced
- **WHEN** 50 BEL bytes arrive within 200 ms
- **THEN** the terminal SHALL pass one bell alert

#### Scenario: A removal replaces the held update
- **WHEN** a terminal receives `ESC ] 9 ; 4 ; 1 ; 99 BEL` at t=0, `ESC ] 9 ; 4 ; 1 ; 100 BEL` at t=10 ms and `ESC ] 9 ; 4 ; 0 BEL` at t=20 ms
- **THEN** the alerts SHALL be 99 at t=0 and the removal at t=100 ms, and nothing SHALL pass after the removal

#### Scenario: A state change replaces the held update
- **WHEN** a terminal receives `ESC ] 9 ; 4 ; 1 ; 50 BEL` at t=0, `ESC ] 9 ; 4 ; 1 ; 60 BEL` at t=10 ms and `ESC ] 9 ; 4 ; 2 BEL` at t=20 ms
- **THEN** the alerts SHALL be 50 at t=0 and the error state at t=100 ms, and nothing SHALL pass after it

#### Scenario: Alternating states cannot flood
- **WHEN** a terminal receives 1000 alternations of `ESC ] 9 ; 4 ; 3 BEL` and `ESC ] 9 ; 4 ; 0 BEL` within 50 ms, ending with the removal
- **THEN** at most 2 progress alerts SHALL pass and the last SHALL be the removal

#### Scenario: Toasts not yet drained pass when the terminal closes
- **WHEN** a shell terminal receives two OSC 9 toasts within 100 ms, no drain runs between them, and its PTY closes
- **THEN** the final drain SHALL pass both toasts in order, then the progress removal if a state existed, with no wait for the 2-second window

#### Scenario: Fast progress ends on the last value
- **WHEN** 100 sequences `ESC ] 9 ; 4 ; 1 ; N BEL` with N from 1 to 100 arrive within 50 ms and no more bytes follow
- **THEN** the terminal SHALL pass at most 2 progress alerts
- **AND** the last passed alert SHALL have percent 100 within 150 ms of the last byte

### Requirement: OSC 99 basic notifications
The terminal SHALL parse OSC 99 (kitty desktop notifications) as `ESC ] 99 ; <metadata> ; <payload> ST`. Metadata is colon-separated `key=value` pairs; unknown keys (`u`, `f`, `t`, `w`, `n`, `s`, `o`, `a`, `c` and others) SHALL be tolerated and have no effect. A sequence with `p` absent or `p=title` SHALL set the title; `p=body` SHALL set the body. A payload with `e=1` SHALL be decoded from base64 as UTF-8; an invalid one SHALL be ignored. Chunks that share an `i` value and carry `d=0` SHALL be held and joined with the next sequence of that `i`; the notification SHALL pass on the sequence without `d=0`. At most one chunk SHALL stay held per terminal, for at most 2 seconds, and the held title and body SHALL each be cut to the 80 and 400 character limits as chunks arrive. A sequence with `p` other than `title` or `body` (for example `p=?`, `p=close`, `p=buttons`, `p=icon`) SHALL be ignored, and the terminal SHALL write nothing to the PTY for any OSC 99. The payload MAY contain `;`.

#### Scenario: Title only
- **WHEN** a shell terminal receives `ESC ] 99 ; ; Hello world ST`
- **THEN** it SHALL report one notify alert with title `Hello world` and an empty body

#### Scenario: Held chunks stay bounded
- **WHEN** a shell terminal receives 50 chunks `ESC ] 99 ; i=1:d=0:p=title ; <500 characters> ST` and 50 body chunks of 2000 characters
- **THEN** the held text SHALL not exceed 80 title characters and 400 body characters

#### Scenario: Title chunk then body chunk
- **WHEN** a shell terminal receives `ESC ] 99 ; i=7:d=0:p=title ; Tests ST` then `ESC ] 99 ; i=7:p=body ; 3 failed ST`
- **THEN** it SHALL report exactly one notify alert with title `Tests` and body `3 failed`

#### Scenario: Base64 payload
- **WHEN** a shell terminal receives `ESC ] 99 ; e=1 ; SGVsbG8= ST`
- **THEN** it SHALL report one notify alert with title `Hello`

#### Scenario: Payload with a semicolon and unknown keys
- **WHEN** a shell terminal receives `ESC ] 99 ; u=1:a=-focus:o=unfocused ; a;b ST`
- **THEN** the reported title SHALL be `a;b`

#### Scenario: Unsupported forms are ignored
- **WHEN** a shell terminal receives `ESC ] 99 ; i=1:p=? ; ST` or `ESC ] 99 ; p=buttons ; Yes ST` or `ESC ] 99 ; e=1 ; !!! ST`
- **THEN** it SHALL report no notify alert and write nothing to the PTY

#### Scenario: A stale chunk is dropped
- **GIVEN** a title chunk `i=7:d=0:p=title` arrived 3 seconds ago
- **WHEN** `ESC ] 99 ; i=7:p=body ; late ST` arrives
- **THEN** the terminal SHALL report a notify alert with body `late` and no title

### Requirement: BEL raises a bell signal
A BEL byte (0x07) outside an OSC string SHALL raise a bell alert for the terminal. The terminal SHALL NOT play a sound.

#### Scenario: One bell
- **WHEN** the PTY output contains a single `0x07`
- **THEN** the terminal SHALL report one bell alert

#### Scenario: BEL that ends an OSC is not a bell
- **WHEN** a session is fed `ESC ] 0 ; title BEL` through `advance_bytes`
- **THEN** it SHALL report no bell alert

### Requirement: OSC 9;4 progress parsing
The terminal SHALL parse the ConEmu and Windows Terminal progress sequence `ESC ] 9 ; 4 ; <st> ; <pr> ST` and keep one progress state per terminal. `st` 0 SHALL remove the state. `st` 1 SHALL set a normal state with `pr` as percent, clamped to 0..=100, with a missing `pr` read as 0. `st` 2 SHALL set an error state, `st` 3 an indeterminate state with no percent, and `st` 4 a paused state. For `st` 2 and 4 a missing `pr` SHALL keep the previous percent, or 0 when there is none. An unknown `st` or a `pr` that is not a number SHALL be ignored. A progress sequence SHALL NOT produce a notification. A removal with no state SHALL produce no alert. A sequence that repeats the current state SHALL be reported again when 5 seconds passed since the last report, so the frontend can tell the program is alive.

#### Scenario: Normal progress
- **WHEN** the PTY output contains `ESC ] 9 ; 4 ; 1 ; 40 BEL`
- **THEN** the progress state SHALL be normal with percent 40
- **AND** no notify alert SHALL be reported

#### Scenario: Percent is clamped
- **WHEN** the PTY output contains `ESC ] 9 ; 4 ; 1 ; 250 BEL`
- **THEN** the percent SHALL be 100

#### Scenario: Indeterminate
- **WHEN** the PTY output contains `ESC ] 9 ; 4 ; 3 BEL`
- **THEN** the progress state SHALL be indeterminate with no percent

#### Scenario: Error keeps the previous percent
- **GIVEN** the progress state is normal with percent 60
- **WHEN** the PTY output contains `ESC ] 9 ; 4 ; 2 BEL`
- **THEN** the state SHALL be error with percent 60

#### Scenario: Remove
- **GIVEN** the progress state is paused with percent 30
- **WHEN** the PTY output contains `ESC ] 9 ; 4 ; 0 BEL`
- **THEN** the terminal SHALL have no progress state
- **AND** a removal alert SHALL be reported

#### Scenario: Removal with no state is silent
- **GIVEN** the terminal has no progress state
- **WHEN** the PTY output contains `ESC ] 9 ; 4 ; 0 BEL` at every prompt
- **THEN** no alert SHALL be reported

#### Scenario: Invalid forms are ignored
- **WHEN** the PTY output contains `ESC ] 9 ; 4 ; 9 ; 10 BEL` or `ESC ] 9 ; 4 ; 1 ; abc BEL`
- **THEN** the progress state SHALL not change

#### Scenario: Unchanged state is repeated as a heartbeat
- **GIVEN** the state is normal with percent 99, reported at t=0
- **WHEN** the same sequence arrives at t=2 s and at t=6 s
- **THEN** the terminal SHALL report nothing at t=2 s and one alert at t=6 s

#### Scenario: Exit clears progress
- **GIVEN** the progress state is normal with percent 80
- **WHEN** the PTY of that terminal closes
- **THEN** a removal alert SHALL be reported even for an agent terminal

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

### Requirement: Text and basic keys are written directly while kitty keys are active
Kitty keys are active when the flags of the active screen include bit 1 (disambiguate) or bit 8 (report all keys). Flags that hold neither (for example 2, 4 or 16 alone) SHALL behave as flags 0 for every key. While kitty keys are active, a lone modifier key SHALL send nothing. Text from an IME (event code `IME`) and text typed with no Ctrl, Alt or Super SHALL be written as the typed UTF-8 text, never through the modifyOtherKeys form, so Shift+Space and Shift+É stay text. A text key is a single printable character; control characters are not text. Unmodified Enter, Tab and Backspace SHALL be written as `0x0d`, `0x09` and `0x7f`.

#### Scenario: Shifted text stays text
- **GIVEN** the app pushed flags 5
- **WHEN** the user presses Shift+a and Shift+Space
- **THEN** the PTY SHALL receive `A` and a space

#### Scenario: IME text is not escaped
- **GIVEN** the app pushed flags 9
- **WHEN** the frontend sends the composed text `é` with event code `IME`
- **THEN** the PTY SHALL receive the UTF-8 bytes of `é`

#### Scenario: Plain Enter, Tab and Backspace under flags 5
- **GIVEN** the app pushed flags 5
- **WHEN** the user presses Enter, Tab and Backspace
- **THEN** the PTY SHALL receive `0x0d`, `0x09` and `0x7f`

### Requirement: Kitty key encoding while flags are active
While kitty keys are active, the terminal SHALL decide the remaining keys in this order, first match wins:
1. With flag 8 set, unmodified unshifted text, Enter, Tab and Backspace SHALL use the kitty encoder, which leaves ASCII letters, digits and punctuation as text unless flag 4 is also set (then `a` is `ESC[97;1u`) and escapes the space and other characters (`ESC[32;1u`, `ESC[233;1u`); Shift-only text and IME text stay text.
2. Escape with no modifier, flag 1 set and flag 8 not set SHALL encode as `ESC[27u`.
3. Enter, Tab, Backspace and Escape with at least one of Shift, Ctrl, Alt or Super, and every Escape under flag 8, SHALL use the kitty encoder.
4. Text with Ctrl, Alt or Super, and F13 to F24, SHALL use the kitty encoder.
5. Keypad keys SHALL use the kitty encoder only with flag 8 set; without it, keypad digits are their text and NumpadEnter is Enter, so Ctrl+NumpadEnter encodes exactly like Ctrl+Enter.
6. Everything else, including arrows, Home, End, Insert, Delete, Page keys and F1 to F12 with or without modifiers, SHALL use the legacy encoder, whatever the flags (Delete stays `ESC[3~` under flag 8).

#### Scenario: Ctrl+Enter, Shift+Enter, Alt+Enter with flags 5
- **GIVEN** the app pushed flags 5
- **WHEN** the user presses Ctrl+Enter, Shift+Enter and Alt+Enter
- **THEN** the PTY SHALL receive `ESC[13;5u`, `ESC[13;2u` and `ESC[13;3u`

#### Scenario: Ctrl+NumpadEnter matches Ctrl+Enter without flag 8
- **GIVEN** the app pushed flags 5
- **WHEN** the user presses Ctrl+NumpadEnter and Shift+NumpadEnter
- **THEN** the PTY SHALL receive `ESC[13;5u` and `ESC[13;2u`

#### Scenario: Alt+a and Ctrl+c with flags 1
- **GIVEN** the app pushed flags 1
- **WHEN** the user presses Alt+a and Ctrl+c
- **THEN** the PTY SHALL receive `ESC[97;3u` and `ESC[99;5u`

#### Scenario: Plain Delete keeps its legacy form
- **GIVEN** the app pushed flags 1
- **WHEN** the user presses Delete with no modifier
- **THEN** the PTY SHALL receive `ESC[3~`

#### Scenario: Escape is disambiguated
- **GIVEN** the app pushed flags 1
- **WHEN** the user presses Escape
- **THEN** the PTY SHALL receive `ESC[27u`

#### Scenario: Escape with a modifier keeps the modifier
- **GIVEN** the app pushed flags 1
- **WHEN** the user presses Ctrl+Escape, Alt+Escape and Shift+Escape
- **THEN** the PTY SHALL receive `ESC[27;5u`, `ESC[27;3u` and `ESC[27;2u`

#### Scenario: Shift+Tab with flags 1
- **GIVEN** the app pushed flags 1
- **WHEN** the user presses Shift+Tab
- **THEN** the PTY SHALL receive `ESC[9;2u`

#### Scenario: Arrows and function keys stay legacy
- **GIVEN** the app pushed flags 5
- **WHEN** the user presses Up, Ctrl+Up and F1
- **THEN** the PTY SHALL receive `ESC[A`, `ESC[1;5A` and `ESC O P`

#### Scenario: F13 uses the kitty code
- **GIVEN** the app pushed flags 1
- **WHEN** the user presses F13
- **THEN** the PTY SHALL receive `ESC[57376;1u`

#### Scenario: Report all keys encodes the basic keys
- **GIVEN** the app pushed flags 9
- **WHEN** the user presses Enter, Escape, Tab, Backspace and Space
- **THEN** the PTY SHALL receive `ESC[13;1u`, `ESC[27;1u`, `ESC[9;1u`, `ESC[127;1u` and `ESC[32;1u`

#### Scenario: Keypad with flag 8
- **GIVEN** the app pushed flags 9
- **WHEN** the user presses Numpad1 (typed key `1`) and NumpadEnter
- **THEN** the PTY SHALL receive `ESC[57400;129u` and `ESC[57414;1u`

#### Scenario: Keypad without flag 8 is text
- **GIVEN** the app pushed flags 5
- **WHEN** the user presses Numpad1 (typed key `1`)
- **THEN** the PTY SHALL receive `1`

#### Scenario: Flags without disambiguate behave as flags 0
- **GIVEN** the app pushed flags 2
- **WHEN** the user presses Ctrl+Enter in a Claude Code session
- **THEN** the PTY SHALL receive `ESC[27;5;13~` once

### Requirement: Kitty mode takes precedence over modifyOtherKeys
Claude Code writes `ESC[>4;2m` (modifyOtherKeys 2) and `ESC[>5u` together. While kitty keys are active, the modifyOtherKeys level SHALL have no effect on any key: text is written as UTF-8 and chords use the kitty form. The level SHALL apply whenever kitty keys are not active on the current screen (including a level set while they were active, seen from another screen), until it is cleared as the requirement "The shell after an agent exits receives legacy keys" says.

#### Scenario: Shift+Space and Shift+accented text under both modes
- **GIVEN** the app wrote `ESC[>4;2m` and `ESC[>5u`
- **WHEN** the user presses Shift+Space and Shift+É
- **THEN** the PTY SHALL receive a space and `É`
- **AND** no `ESC[27;2;32~` or `ESC[27;2;201~` SHALL be written

#### Scenario: Chords under both modes
- **GIVEN** the app wrote `ESC[>4;2m` and `ESC[>5u`
- **WHEN** the user presses Ctrl+Enter and Ctrl+c
- **THEN** the PTY SHALL receive `ESC[13;5u` and `ESC[99;5u`

#### Scenario: Popping the kitty flags also ends modifyOtherKeys
- **GIVEN** the app wrote `ESC[>4;2m`, `ESC[>5u` and `ESC[<u`
- **WHEN** the user presses Ctrl+c
- **THEN** the PTY SHALL receive `0x03`

### Requirement: The shell after an agent exits receives legacy keys
The modifyOtherKeys level SHALL end with the kitty lifetime, decided per parsed action and never per read chunk. For each kitty push, pop, set or full reset (`ESC c`) the terminal received, if the active kitty flags go from active to not active across that one action, it SHALL clear the modifyOtherKeys level locally, as if `ESC[>4m` had been received, before the next action runs, and without writing anything to the PTY. Entering or leaving the alternate screen is not such an action and never clears the level. The result is the same however the bytes are split across reads. After an agent exits, the shell prompt SHALL therefore receive Ctrl+C as `0x03`, Ctrl+R as `0x12` and Ctrl+Backspace as `0x17`, whether or not the agent reset modifyOtherKeys itself. Claude Code resets it (it writes `ESC[<u` and `ESC[>4m` on exit), so this is a guarantee for crashes and other programs. A program that is suspended or killed without popping keeps its flags and level until it resumes or `reset`, as before.

#### Scenario: Claude Code exit sequence
- **GIVEN** the app wrote `ESC[>4;2m` and `ESC[>5u`, and later `ESC[<u` then `ESC[>4m`
- **WHEN** the user presses Ctrl+c, Ctrl+r and Ctrl+Backspace
- **THEN** the PTY SHALL receive `0x03`, `0x12` and `0x17`

#### Scenario: Agent that forgets to reset modifyOtherKeys
- **GIVEN** the app wrote `ESC[>4;2m`, `ESC[>5u` and `ESC[<u` and never `ESC[>4m`
- **WHEN** the user presses Ctrl+c
- **THEN** the PTY SHALL receive `0x03`

#### Scenario: Push, set and pop in one write
- **WHEN** the app writes `ESC[>5u ESC[>4;2m ESC[<u` in a single write and the user presses Ctrl+c
- **THEN** the PTY SHALL receive `0x03`

#### Scenario: Pushing inactive flags over active ones
- **WHEN** the app writes `ESC[>5u ESC[>4;2m ESC[>2u` in a single write and the user presses Ctrl+c
- **THEN** the PTY SHALL receive `0x03`

#### Scenario: A later set survives an earlier pop
- **GIVEN** the app wrote `ESC[>5u`
- **WHEN** the app writes `ESC[<u ESC[>4;2m` in a single write and the user presses Ctrl+c
- **THEN** the PTY SHALL receive `ESC[27;5;99~`

#### Scenario: Full reset clears it too
- **GIVEN** the app wrote `ESC[>4;2m` and `ESC[>5u`
- **WHEN** the terminal receives `ESC c` and the user presses Ctrl+c
- **THEN** the PTY SHALL receive `0x03`

#### Scenario: Entering the alternate screen does not clear it
- **GIVEN** the app wrote `ESC[>4;2m` and `ESC[>5u` on the main screen
- **WHEN** the app writes `ESC[?1049h` and the user presses Ctrl+Enter in a non-Claude-Code session
- **THEN** the PTY SHALL receive `ESC[27;5;13~`

#### Scenario: modifyOtherKeys without kitty is untouched
- **GIVEN** the app wrote `ESC[>4;2m` and never pushed kitty flags
- **WHEN** the user presses Ctrl+c
- **THEN** the PTY SHALL receive `ESC[27;5;99~`

### Requirement: Keys use the legacy encoding when kitty keys are not active
While kitty keys are not active (flags 0, flags without bit 1 or 8, or `NERGAL_DISABLE_KITTY_KEYBOARD=1`), every key SHALL encode as it did before kitty support: the wezterm-term encoder, the modifyOtherKeys form after `ESC[>4;2m`, Ctrl+Backspace as `0x17`, and the key hacks of the requirement "Kitty encoding takes precedence over the legacy key hacks".

#### Scenario: Plain shell chords
- **GIVEN** no kitty flags are active
- **WHEN** the user presses Enter, Ctrl+Enter, Escape, Ctrl+Backspace, Alt+a and Ctrl+c
- **THEN** the PTY SHALL receive `0x0d`, `0x0d`, `0x1b`, `0x17`, `ESC a` and `0x03`

#### Scenario: Flags return to zero
- **GIVEN** the app pushed flags 5 and then popped them
- **WHEN** the user presses Ctrl+Backspace
- **THEN** the PTY SHALL receive `0x17`

#### Scenario: modifyOtherKeys still works
- **GIVEN** no kitty flags are active and the app wrote `ESC[>4;2m`
- **WHEN** the user presses Ctrl+Enter in a non-Claude-Code session
- **THEN** the PTY SHALL receive `ESC[27;5;13~`

#### Scenario: Kill switch keeps Ctrl+Enter as before
- **GIVEN** `NERGAL_DISABLE_KITTY_KEYBOARD=1` when the session is created
- **WHEN** the app writes `ESC[>5u` and the user presses Ctrl+Enter
- **THEN** the PTY SHALL receive `0x0d` in a plain session and `ESC[27;5;13~` in a Claude Code session

### Requirement: Kitty encoding takes precedence over the legacy key hacks
Nergal keeps three key hacks for programs that do not use kitty keys: the Claude Code Ctrl+Enter override (`ESC[27;5;13~`), the Shift+Enter line feed (`0x0a`) and the Ctrl+Backspace to Ctrl+W remap. They SHALL apply only while kitty keys are not active. While kitty keys are active, the kitty rules decide every key and none of the three hacks SHALL fire.

#### Scenario: Claude Code before it pushes flags
- **GIVEN** a Claude Code session with kitty flags 0
- **WHEN** the user presses Ctrl+Enter
- **THEN** the PTY SHALL receive `ESC[27;5;13~` once

#### Scenario: Claude Code after it pushes flags 5
- **GIVEN** a Claude Code session whose app wrote `ESC[>5u`
- **WHEN** the user presses Ctrl+Enter, then Shift+Enter
- **THEN** the PTY SHALL receive `ESC[13;5u`, then `ESC[13;2u`
- **AND** no `ESC[27;5;13~` and no `0x0a` SHALL be written

#### Scenario: Shift+Enter in a plain shell
- **GIVEN** a session with kitty flags 0
- **WHEN** the user presses Shift+Enter
- **THEN** the PTY SHALL receive exactly `0x0a`

### Requirement: Keys written in kitty mode keep their typed order
While kitty keys are active, text, unmodified Enter, Tab and Backspace, and every kitty-encoded key SHALL reach the PTY in the order the user pressed them. Arrows, Home, End, Insert, Delete, Page keys and F1 to F12 go through the wezterm-term writer and MAY overtake or trail a key pressed within the same few milliseconds.

#### Scenario: Text then Shift+Enter then text
- **GIVEN** the app pushed flags 5
- **WHEN** the user presses `h`, `i`, Shift+Enter and `x` in quick succession
- **THEN** the PTY SHALL receive `h`, `i`, `ESC[13;2u` and `x` in that order

### Requirement: The first kitty keyboard version reports key presses only
The terminal SHALL send no key release or repeat event, whatever the flags say. It SHALL send nothing for a modifier key pressed alone. It SHALL set the Num Lock bit of the modifier field only for keypad digit keys under flag 8, derived from the typed key (a single digit means Num Lock on; a navigation name such as `End` means off and the key uses the legacy encoder), and it SHALL never set the Caps Lock bit. Under flag 8 the terminal deviates from the protocol in two ways: unmodified ASCII letters, digits and punctuation (without flag 4), and Shift-only text, stay text instead of becoming escape codes. These limits SHALL hold whether or not flag 2 or flag 8 is active.

#### Scenario: Flag 2 gives presses only
- **GIVEN** the app pushed flags 3
- **WHEN** the user presses and releases Ctrl+Enter
- **THEN** the PTY SHALL receive `ESC[13;5u` once and nothing on release

#### Scenario: A lone modifier sends nothing
- **GIVEN** the app pushed flags 9
- **WHEN** the user presses and releases Shift alone
- **THEN** the PTY SHALL receive nothing

#### Scenario: Keypad with Num Lock off uses the legacy form
- **GIVEN** the app pushed flags 9
- **WHEN** the user presses Numpad1 with typed key `End`
- **THEN** the PTY SHALL receive `ESC[F`
