## ADDED Requirements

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
