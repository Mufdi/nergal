Linear: FRI-685

## Why

Programs in the terminal cannot reach the system clipboard. `tmux`, `vim` and remote shells copy with OSC 52, and Nergal drops it. Selecting a whole line takes a drag, and the terminal has no search at all. A long agent session fills the scrollback, and finding an earlier message means scrolling by hand.

## What Changes

- OSC 52 write: a program in the PTY that writes OSC 52 copies the text to the system clipboard. The decoded text is capped at 1 MiB and a larger payload is dropped and reported; the cap does not bound the parser's own buffer, which predates this change. Writes land in order through one worker; an empty payload is ignored. The same "Copied to clipboard" toast as copy-on-select appears. OSC 52 read (the `?` query) stays denied: no reply is sent.
- Triple click selects the whole logical line and copies it, mirroring double-click word select. It uses the per-row `wrapped` flag that `terminal-links` adds, so a wrapped line is one selection. Without a wrapped chain it selects the visual row.
- In-terminal search: the global `Ctrl+Shift+F` opens a find bar over the focused terminal. Outside a terminal it first focuses the focused pane's terminal. Typing searches the screen and the scrollback. Matches of the snapshot that are in view are highlighted. Enter and Shift+Enter go to the next and previous match. Esc closes the bar and returns focus to the terminal. Search is case-insensitive by default, with a toggle. Regex is out of scope.
- The search is a snapshot, like `less` and `tmux`: matches are computed when the query changes or on Enter and Shift+Enter. New output never updates the matches, the counter or the viewport. If the content moved (a column resize rewraps the scrollback, or the match scrolled out of the scrollback), Enter searches again before it navigates.
- The search runs in the backend, because the frontend holds only the viewport. A new command returns match positions in stable scrollback coordinates plus a reflow epoch, and a second command scrolls the viewport to one and answers `stale` when the content moved.
- The OSC 52 toast no longer takes keyboard focus from a terminal or a find bar input.
- Out of scope, with a follow-up: with a full scrollback ring and the viewport scrolled up, the existing scroll anchor lets the view slide by one row per new output line (it only compensates growth, which stops at capacity). Highlights stay correct because they derive from `viewportTop`.
- The grid update carries the stable index of the first visible row, so the frontend can map matches to viewport rows.
- **Moves an existing binding**: the Files panel (`open-files`) leaves `Ctrl+Shift+F` for `leader Shift+F`. `terminal-find` takes `Ctrl+Shift+F`. The TopBar Files hint, `docs/shortcuts.md`, `docs/patterns.md` section 1 and the `keyboard-shortcuts` spec follow.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `terminal-wezterm`: ADDED `OSC 52 writes reach the system clipboard`, `Triple click selects a logical line`, `The terminal searches the screen and the scrollback`, `The find bar drives the search`, `Grid updates report the first visible row`.
- `keyboard-shortcuts`: MODIFIED `Panel opening shortcuts` (Files moves to the leader layer). ADDED `In-terminal search shortcut`.

## Impact

- Backend: `src-tauri/src/terminal/session.rs` (clipboard handler, `search`, `scroll_to_stable_row`, `viewport_top`), `types.rs`, `differ.rs`, `src-tauri/src/pty.rs` (drain OSC 52 writes in the reader, search and scroll commands, shared clipboard writer), `src-tauri/src/lib.rs`.
- Frontend: `src/components/terminal/terminalService.ts` (mousedown triple click, match painting, find controller), new pure helpers and a find bar component in `src/components/terminal/`, `src/stores/shortcuts.ts`, `src/components/layout/TopBar.tsx` (Files hint), `src/stores/hooks.ts` (OSC 52 toast), `src/lib/types.ts`, `docs/shortcuts.md`, `docs/patterns.md`.
- No dependency, migration or capability file change.
- Depends on `terminal-links` (FRI-681), which lands first: the `wrapped` row flag, column-indexed rows and the `rowChain`/`chainText` helpers. Shares `terminalService.ts`, `session.rs`, `types.rs` and `differ.rs` with it and with other changes of the FRI-678 batch.
