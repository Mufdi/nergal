## MODIFIED Requirements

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

## ADDED Requirements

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
