Linear: FRI-681

## Why

The terminal stores OSC 8 hyperlinks per cell but never draws them as links. A plain `https://...` URL or a `src/foo.ts:42` path printed by an agent or a compiler cannot be opened. Users copy and paste them by hand. Opening a link or a file from terminal output is a basic terminal feature.

## What Changes

- OSC 8 links become visible: hovering any cell of a link underlines the whole contiguous run of that link on the row and shows the pointer cursor. A plain click still opens it.
- Plain-text `http(s)` URLs and file paths become openable with Ctrl+click. While Ctrl is held, hovering one underlines it and shows the pointer. Plain click keeps selecting text and clicking TUIs.
- Detection is a pure frontend helper over the rendered row text. A URL or path that wraps onto the next row is joined when the backend marks the row as wrapped. This adds a per-row `wrapped` flag to the grid payload.
- Anything the terminal opens passes a scheme allowlist: `http`, `https`, `mailto`, `file`. Other schemes do nothing and log a console warning. This closes `tel:` and any other scheme the shell plugin scope would still accept.
- File paths (`src/foo.ts`, `./a/b.rs:42`, `src/foo.ts:42:7`, absolute paths, `file://` URIs) resolve against the session directory. Only paths that exist inside the session workspace become links. They open in the right panel file view at the line.
- A small backend command resolves a path candidate against the session workspace and reports whether it is an existing file. It runs off the main thread and never holds the database lock during file I/O.
- Grid rows become column-indexed: the cell after a double-width character is an empty continuation cell. Today the snapshot skips it, so a link after an emoji would be misplaced.
- `file://` URIs from OSC 8 open in Nergal, not through the OS handler. The OS handler never accepted them: the shell plugin scope allows only `http(s)`, `mailto` and `tel`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `terminal-wezterm`: MODIFIED `OSC 8 hyperlinks` (hover underline, allowlist, `file://` routing). ADDED `Plain-text URLs and file paths open with Ctrl+click`, `File path candidates are detected in row text`, `File paths in terminal output open in the right panel`, `Opened links pass a scheme allowlist`, `Grid rows report whether they wrap`, `Grid rows are indexed by screen column`.

## Impact

- Frontend: `src/components/terminal/terminalService.ts` (hover, click, paint), new pure helpers in `src/components/terminal/`, `src/stores/rightPanel.ts` (open an existing file tab at a new line), `src/lib/types.ts`.
- Backend: `src-tauri/src/terminal/types.rs`, `session.rs` (wrapped flag, column-indexed rows), `differ.rs`, new `src-tauri/src/commands/terminal_links.rs` (path resolver command), `src-tauri/src/commands/mod.rs`, `src-tauri/src/lib.rs` (register command).
- No new dependency, no migration, no capability file change. The shell plugin scope stays as it is.
- Shares `terminalService.ts`, `session.rs` and `types.rs` with `terminal-clipboard-search` and other changes of the FRI-678 batch.
