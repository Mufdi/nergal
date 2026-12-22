# Implementation Plan: terminal-clipboard-search

> **Build order: `terminal-links` (FRI-681) lands first.** It provides `entry.wrapped`, column-indexed rows with an empty continuation cell, and `rowChain`/`chainText` in `linkDetect.ts`, which triple click reuses.
>
> Grounded in the codebase of branch `mufdidev/fri-678-terminal-capabilities` at commit 5c302e31, symbols verified 2026-12-09. Line numbers drift once `terminal-links` lands; re-anchor by symbol name. Build `terminal-links` first: triple click uses its `wrapped` row flag.

## Builder coordination

Shared files with `terminal-links` and other changes of the FRI-678 batch. Builders run one after the other on one branch.

- `src/components/terminal/terminalService.ts`: this change edits `Entry` (new `viewportTop`, `find` controller, `findRoot`), `mousedown` (triple click), the `dblclick` copy tail, `applyUpdate`, `paintAll`, `destroy` and `dropShellEntry`. `terminal-links` edits `Entry`, `applyUpdate`, `paintRow`, the container `mousemove` handler and `finishSelectionDrag`. Put new logic in new modules; keep edits in the shared file to short call sites. Re-read it before editing.
- `src-tauri/src/terminal/types.rs` (`GridUpdate`) and `session.rs` (`grid_snapshot`, `with_config_and_pixels`, the `#[path]` test module list near line 1586): this change adds `viewport_top`, a clipboard inbox, `search` and `scroll_to_stable_row`. `terminal-links` adds `wrapped` to `GridSnapshot` and `GridRow`. Both touch the struct literals in `differ.rs`, `differ_image_tests.rs`, `differ_mouse_tracking_tests.rs`; whoever lands second rebases them.
- `src-tauri/src/terminal/differ.rs`: `compute_update` and the "changed" condition.
- `terminal-alerts-progress` and `terminal-kitty-keyboard` (same batch): both edit `with_config_and_pixels` (handler installation and the writer wrapper), and alerts adds a drain in the same reader block as `take_clipboard_writes` (`pty.rs` near `take_kitty_capped_notice`). Install this change's clipboard handler next to theirs without replacing the shared `terminal` binding or the writer, add the drain as its own statement in that block, and rebase whoever lands second. Re-read `with_config_and_pixels` and the reader block before editing.
- `src-tauri/src/pty.rs` (reader loop near `take_kitty_capped_notice`, `terminal_clipboard_write`, new commands after `terminal_scroll_to_bottom`) and `src-tauri/src/lib.rs` (command list near line 538).
- `src/lib/types.ts` (`GridUpdate`), `src/stores/hooks.ts`, `src/stores/shortcuts.ts`, `src/components/layout/TopBar.tsx`, `src/hooks/useKeyboardShortcuts.ts`, `docs/shortcuts.md`, `docs/patterns.md`.

## Verified codebase facts (do not re-assume)

- The OSC 52 write path: `OperatingSystemCommand::SetSelection(selection, data)` calls `self.set_clipboard_contents(selection_to_selection(selection), Some(data))` and `ClearSelection` calls it with `None`; `QuerySelection` does nothing (`term/src/terminalstate/performer.rs:766-775` in the wezterm checkout, tag 20240203-110809-5046fc22). With no handler installed the call is a no-op (`term/src/terminalstate/mod.rs:704-713`). `set_clipboard(&mut self, &Arc<dyn Clipboard>)` is at `mod.rs:609`. The trait is `Clipboard: Send + Sync { fn set_contents(&self, selection: ClipboardSelection, data: Option<String>) -> anyhow::Result<()> }` (`term/src/terminal.rs:13-19`). `Terminal` derefs mutably to `TerminalState` (`terminal.rs:88-92`).
- The OSC parser base64-decodes the payload and requires UTF-8 (`termwiz/src/escape/osc.rs:173-174`). `selection_to_selection`: `p` becomes `PrimarySelection`; `c`, none and every other letter become `Clipboard` (`performer.rs:1064-1075`).
- `Terminal::new(size, Arc::new(config), "nergal", version, writer)` is built in `TerminalSession::with_config_and_pixels` (`src-tauri/src/terminal/session.rs:211-235`); the `terminal` binding there is immutable today. Nergal installs no clipboard or alert handler.
- Existing drain pattern: `take_kitty_capped_notice` (`session.rs:302`) and `take_query_seen` (`session.rs:313`) are called in the PTY reader right after `advance_bytes` (`src-tauri/src/pty.rs:1394-1402`), which then emits `terminal:kitty-capped` (`pty.rs:1405-1415`). The reader holds `reader_session.lock()` only for that block.
- `terminal_clipboard_write(text)` runs `arboard::Clipboard::new()?.set_text(text)` inside `spawn_blocking` (`pty.rs:2715-2724`); registered at `src-tauri/src/lib.rs:538`.
- `src/stores/hooks.ts:502-508` listens for `terminal:kitty-capped` and sets `toastsAtom`; the pure decision lives in `src/stores/kittyCapped.ts`. Toast shape: `{ message, description?, type }` (`src/stores/toast.ts:18`).
- Scrollback: `screen.scrollback_rows()` counts all physical rows including the visible screen; `max_scroll_offset = scrollback_rows - physical_rows` (`session.rs:707-712`). `grid_snapshot` reads `end = total_rows - scroll_offset`, `start = end - physical_rows` and calls `screen.lines_in_phys_range(start..end)` (`session.rs:844-875`). `set_scroll_offset` clamps to the max (`:715`). Scroll commands call `differ.invalidate()` and `handle.wake()` after changing the offset (`pty.rs:3150-3165`).
- Stable rows: `Screen::phys_to_stable_row_index(phys) -> StableRowIndex (isize)` and `stable_row_to_phys(stable) -> Option<usize>` (`term/src/screen.rs:519-531`); `Line::last_cell_was_wrapped()` (`termwiz/src/surface/line/line.rs:1064`); `Line::visible_cells()` yields cells that exist, with `cell_index()` and `str()` (used at `session.rs:884-923`).
- `with_phys_lines` slices a wrapped ring buffer out of range, so single lines are read one by one in `stack_is_full` (`session.rs:560-575`). `lines_in_phys_range` is the safe reader (`session.rs:681-695`, `:870`).
- The scrollback size is 10,000 lines (`src-tauri/src/terminal/config.rs:56`).
- Session tests: `session_with_writer(cols, rows)` returns a session and a `CapturedWriter` with `drain()` (`session.rs:1152-1200`). Larger test groups live in their own files declared with `#[cfg(test)] #[path = "..."] mod ...;` at the end of `session.rs` (`:1586-1590`).
- `grid_snapshot` adds scrollback growth to a non-zero offset using `last_scrollback_rows`, updated only inside `grid_snapshot` (`session.rs:857-867`). The test `anchor_keeps_view_stable_when_new_lines_arrive` shows that `scroll_by` before any snapshot makes the offset jump.
- `terminal_scroll_to_bottom` is a sync command holding `state.instances` while it locks the session (`pty.rs:3297-3305`); `terminal_input` takes the same `instances` lock (`pty.rs:2981`). A sync command runs on the main thread in Tauri 2.
- `Screen::for_each_phys_line` reads lines without cloning (`screen.rs:961`); `lines_in_phys_range` clones every `Line` (`screen.rs:888-895`).
- `Screen::resize` rewraps the scrollback (`rewrap_lines`, `term/src/screen.rs:97,190`) without changing `stable_row_index_offset`, so after a column change the same stable row names other content. `TerminalSession::resize_with_pixels` is at `session.rs:592`.
- `grid_snapshot` adds growth to a non-zero offset only while the ring grows; once full, `scrollback_rows()` is constant and the anchor never adjusts (`session.rs:857-867`). Out of scope here, see the proposal.
- `TerminalHandle` holds `differ` and `notify` next to `session` (`src-tauri/src/terminal/emitter.rs:38-45`); scroll commands call `differ.invalidate()` and `handle.wake()` outside the `instances` guard.
- WebKitGTK does not reliably fire `blur` when a container becomes `display:none` (comment at `terminalService.ts:939-941`); `hideEntry` is at `:345`, `setRegionVisible` at `:364`; `hideResources` is imported from `./entryLifecycle` and takes the narrow `HideTarget` type (`entryLifecycle.ts:1-4`), which has no `find`. `GridUpdate` literals exist in `src/components/terminal/gatedSpawn.test.ts:27` and `gatedSpawnReview.test.ts`; `tsconfig` includes `src`. `fit()` writes `entry.cols` before `sendResize` (`terminalService.ts:1589-1597`), and `rewrap_lines` does not trim to capacity (`term/src/screen.rs:175-185`).
- `TerminalPane.tsx:150-157` runs `focusActive`, `focusPane` and `setFocusZone` on pane `mousedown`.
- termwiz parses `52;c;` as `SetSelection(c, "")` and only the two-field `52;c` as `ClearSelection` (`osc.rs:173-176`). vtparse's OSC buffer has no size limit (`vtparse/src/lib.rs:307-327`).
- `TerminalManager.tsx:104-108` calls `focusActive()` whenever the zone becomes `terminal`; `TerminalPane.tsx:150-157` calls it on every pane `mousedown`. `src/main.tsx:22-29` wraps the app in jotai `Provider` and `TooltipProvider delay={0}`.
- The canvas `mouseup` handler sends a left release when `!isDragging && isAltScreen` (`terminalService.ts:1173-1180`). The scroll indicator sits at `top:8px; right:12px` (`terminalService.ts:638-656`).
- `useKeyboardShortcuts.ts` has a Tab branch for the terminal zone (`:143-150`) and one for the quake zone (`:154-160`).
- Frontend: `mousedown` handler `terminalService.ts:1066-1095` (sets `entry.selection`, `selectionScrollOffset`, `selectionAnchorText`, `selectionVisible`, `isDragging`); `dblclick` handler `:1216-1240` copies through `invoke("terminal_clipboard_write", { text })` and raises `appStore.set(toastsAtom, { message: "Copied to clipboard", type: "success" })`; `wordRangeAt` `:1322`; `serializeSelection` joins selected rows with `"\n"` (`:1382-1399`); `paintAll` `:1674-1680`; `applyUpdate` `:1602-1662`; the scroll indicator is built with inline CSS at `:638-656`; entries are created at `:699-731`; `destroy` `:813-824`; `dropShellEntry` `:831-840`.
- The container is re-parented between panes and the quake host with `appendChild` (`setHost` `:302-318`, `setPaneHost` `:375-391`), so anything inside `entry.container` travels with the terminal.
- The terminal `textarea` keydown handler ignores bare modifiers (`terminalService.ts:957-963`). `Workspace.tsx:298` and `:338` find terminal inputs with `[data-focus-zone='terminal'] textarea`.
- `useKeyboardShortcuts.ts:143-150`: Tab with a target inside `[data-focus-zone='terminal']` is forwarded to the PTY.
- `open-files` is `keys: "ctrl+shift+f"` at `src/stores/shortcuts.ts:596`; `toggle-reading-mode` is plain `leader f` (`:547`); shift-form leader entries exist (`leader shift+b` at `:525`, `leader shift+w` at `:585`). The only literal UI mention of the Files combo is `{ type: "file", label: "Files", shortcut: "Ctrl+Shift+F" }` at `src/components/layout/TopBar.tsx:250`; `docs/`, other components and other specs hold none (grep of `ctrl+shift+f` and `Shift+F`). The `keyboard-shortcuts` spec names it in `Panel opening shortcuts` (`F` files, spec line 148). `Ctrl+Shift+F` is not on the never-bind list.
- `docs/patterns.md` sections 1.2 and 1.3 and `docs/shortcuts.md` enumerate layers and leader bindings; none names Files on `Ctrl+Shift+F`.
- `TERM_THEME` (`src/components/terminal/theme.ts:6-12`) holds `selectionBackground`; selection is painted by `paintSelection` after rows (`imageSelection.ts:57-67`).
- Design primitives: `docs/design.md` sections 3.1 Button, 3.3 Input, 3.4 Kbd, 3.7 Tooltip; tokens `--card`, `--border`, `--input`, `--primary`. Project rule: no native `title` tooltips (`docs/patterns.md` section 6).
- `pnpm test` is `vitest run`, node environment (`package.json:17`).

## Execution order

1. Backend OSC 52: clipboard inbox and handler, drain in the reader, shared clipboard writer, event.
2. Frontend OSC 52 toast listener.
3. Backend search: `search`, `scroll_to_stable_row`, `viewport_top`, commands, registration.
4. Pure frontend helpers: `lineSelect.ts`, `findState.ts`, `findPaint.ts` rect math.
5. Triple click wiring.
6. Find controller, `TerminalFindBar`, canvas highlight, shortcut, Tab guard.
7. Docs and registry entry.

## Plan

### Backend: OSC 52
- `session.rs`: a private `ClipboardInbox { text: Option<String>, dropped: bool }` behind `Arc<Mutex<_>>`, and a private `OscClipboard(Arc<Mutex<ClipboardInbox>>)` implementing `Clipboard`. `set_contents` ignores `None`, `PrimarySelection` and an empty string; text longer than `OSC52_MAX_BYTES = 1_048_576` sets `dropped`; otherwise it replaces `text`. In `with_config_and_pixels` make `terminal` mutable and call `terminal.set_clipboard(&handler)`. Store the inbox `Arc` on the session.
- `TerminalSession::take_clipboard_writes(&mut self) -> ClipboardWrite { text: Option<String>, dropped: bool }` swaps the inbox out.
- `pty.rs`: extract `write_system_clipboard(text: String) -> Result<(), String>` and call it from `terminal_clipboard_write`, which becomes an `async` command that enqueues a `user` job on the same worker and awaits a oneshot (no event for it), so a user copy never overtakes or is overtaken by an OSC 52 write. Add a `clipboard_worker()` that starts one thread on first use behind a `OnceLock<mpsc::Sender<ClipboardJob>>`; the thread writes jobs in order and then emits `terminal:clipboard`. The reader, after its existing drains, sends a job when `text` is present or `dropped` is set. A pure `clipboard_events(&ClipboardWrite) -> Vec<ClipboardOutcome>` maps a drained result to `copied` and `blocked`; the worker emits one event per outcome. A failed write logs through `tracing::warn!` and emits nothing.
- Tests in `src-tauri/src/terminal/session_clipboard_tests.rs` and a small test module in `pty.rs` for `clipboard_events`.

### Frontend: OSC 52 toast
- New `src/stores/terminalClipboard.ts` with a pure `clipboardNotice(lastShown, outcome, now)` returning `{ toast | null, next }` (1 second dedupe per outcome), tested in `terminalClipboard.test.ts`. `hooks.ts` adds `listen("terminal:clipboard", ...)` next to the kitty listener. Before setting the toast it calls `captureFocus(document)` from the new `src/stores/focusRestore.ts`, which returns a restore function (a no-op unless `document.activeElement` is a terminal `textarea` or a `[data-terminal-find]` input); the listener calls it right after the toast and again in `requestAnimationFrame`.

### Backend: search and scroll
- `types.rs`: `SearchSegment { stable_row: i64, start_col: usize, end_col: usize }`, `SearchMatch { segments }`, `SearchResult { matches, truncated, alt_screen, epoch }` and `ScrollOutcome { Scrolled, Stale, Unavailable }` (camelCase, `Serialize`). Add `viewport_top: i64` and `reflow_epoch: u64` to `GridUpdate` and to `GridSnapshot`.
- `session.rs`:
  - `reflow_epoch: u64` on the session, bumped in `resize_with_pixels` only when the column count changes.
  - `collect_logical_lines(&self) -> LogicalLines`: reads rows with `Screen::for_each_phys_line` (`screen.rs:961`), joins rows linked by `last_cell_was_wrapped()`, and keeps per logical line one **raw** `String` with trailing blanks trimmed (no folding under the lock), `cols: Vec<u16>` (one per char; a multi-char cell maps every char to its column) and `row_starts: Vec<(i64, usize)>` (stable row, char index), plus `alt_screen` and `epoch`.
  - `find_matches(lines: &LogicalLines, query: &str, case_sensitive: bool) -> SearchResult`: a free function, no session access. When `case_sensitive` is false it folds the query and the text (per char, off the lock) and otherwise compares raw; it uses `str::find` on the (folded) `String`, and converts byte offsets to char indexes with a forward-only cursor per line. Query over 256 chars or empty returns no matches. Matches are non-overlapping, split into per-row segments, capped at 10,000 with `truncated`.
  - `scroll_to_stable_row(&mut self, stable: i64, epoch: u64) -> ScrollOutcome`: `Unavailable` on the alt screen; `Stale` when `epoch` differs from `reflow_epoch` or `stable` is outside `[phys_to_stable_row_index(0), phys_to_stable_row_index(total - 1)]` (compared as `i64` before `stable_row_to_phys`, no subtraction on the raw value) or `stable_row_to_phys` is `None`. Otherwise `end = (phys + rows - rows / 2).max(rows).min(total)` (never `clamp`), `scroll_offset = total - end`, `last_scrollback_rows = total`, and `Scrolled`.
  - `grid_snapshot` fills `viewport_top = phys_to_stable_row_index(start)`.
- `differ.rs`: copy `viewport_top` and `reflow_epoch` into `GridUpdate` (both are also on `GridSnapshot`); track `last_viewport_top` and `last_reflow_epoch`, include both in the emit condition, reset them in `invalidate`.
- `pty.rs`: `async fn terminal_search(state, session_id, query, case_sensitive) -> Result<SearchResult, String>` and `async fn terminal_scroll_to_row(state, session_id, stable_row, epoch) -> Result<ScrollOutcome, String>`. Each resolves the PTY id and clones what it needs out of the handle: `session` for both, plus `differ` and `notify` for scroll. It then **drops the `instances` and `session_ptys` guards** and runs in `tokio::task::spawn_blocking`: lock the session, `collect_logical_lines`, unlock, `find_matches` (search); lock, `scroll_to_stable_row`, unlock, then `differ.invalidate()` and `notify`/wake when the outcome is `Scrolled` (scroll). Register both in `lib.rs`.
- Tests in `src-tauri/src/terminal/session_search_tests.rs`; a `differ.rs` test for `viewport_top` as an emit reason; an ignored timing spike (first task of the section) with the 10 ms gate and the pre-decided chunked-copy fallback of design D5.
- `src/lib/types.ts`: `GridUpdate.viewportTop: number`; search result types.

### Frontend: pure helpers (in `src/components/terminal/`)
- `lineSelect.ts`: thin wrapper over `rowChain` and `chainText` from `linkDetect.ts` (`terminal-links`); exports `logicalLineSelection(wrapped, grid, row, cols) -> { first, last, text }`. No second chain implementation.
- `mouseUpAction.ts`: `mouseUpAction({ isDragging, isAltScreen, suppressRelease }) -> "finish-drag" | "send-release" | "none"`; `isDragging` wins over `suppressRelease`.
- `findState.ts`: `stepIndex`, `pickCurrent(matches, viewportTop, rows)`, `snapshotUsable(snapshot, { reflowEpoch, isAltScreen })`, `viewportSegments(snapshot, viewportTop, rows, usable)`, `counterText`, `findTarget({ zone, quakeEntryExists, centerEntryExists })`.
- `findPaint.ts`: `findRects(segments, metrics)` pure, using `cellSpan` from `terminal-links` for wide cells; `paintFindMatches(entry, ys)` paints only rows in `ys`.
- `terminalFind.ts`: `FindController` with injected `invoke`, clock, timers and `isBarFocused()` (the whole bar host, not only the input): 150 ms input debounce, flush on Enter, single-flight with one queued request, request sequence, snapshot and its staleness check, `navigateOnArrival` (Enter while the draft's search is in flight), `open` and pending-focus state (opened by `open` and by `requestFocus()` from the bar `mousedown`), `findOwnsFocus()` (live), `releaseFocus()`, `focusInput()`. No refresh path exists.
- `src/stores/focusRestore.ts`: `captureFocus(doc)` returning a restore function.

### Frontend: wiring
- `terminalService.ts`: `Entry` gets `viewportTop`, `find`, `findRoot`, `suppressRelease`. `applyUpdate` stores `update.viewportTop`, stores `update.reflowEpoch` in `entry.reflowEpoch`, passes `reflowEpoch` and `isAltScreen` to the controller (which only recomputes whether the snapshot is usable; it never searches) and, while the bar is open and `viewportTop` changed (any change), repaints every row holding an old or new highlight. `paintFindMatches(entry, ys)` is called from inside `paintOverlays(entry, ys)` before the selection. The real code (since 72b838fb): `paintOverlays(entry, ys)` (`terminalService.ts:1731`) calls `paintSelectionRows`; add `paintFindMatches` before it. `repaintRows(entry, ys)` (`:1735`) wraps the pure `repaintRows(ys, rows, cursorY, painters)` in `src/components/terminal/repaintRows.ts`, which filters `ys` to range, calls `paintRow` per row, `paintOverlays` once, then `paintCursor` only when the cursor row is among them. Nothing is created; never add direct overlay calls in `paintAll` or `applyUpdate`. Find-state changes repaint through `repaintRows`.
- `mousedown` triple-click branch (`e.detail === 3`) before the drag bookkeeping, setting `suppressRelease`; the canvas `mouseup` handler goes through `mouseUpAction`. The copy-and-toast tail is shared with `dblclick`.
- `focusActive` returns early when `entry.find?.findOwnsFocus()` (live check). `focusActive(region, { force })` skips the guard and calls `releaseFocus()` when `force` is true, passed by `focus-terminal`, `Ctrl+Ñ` and the raw-mode `leader .` path. `hideEntry` and `setRegionVisible` call `entry.find?.releaseFocus()` (not `hideResources`). The bar host's `mousedown` calls `controller.requestFocus()` after setting the zone. Exported `openTerminalFind(region)`, which focuses the input and selects its text when the bar is already open. The bar host's native `mousedown` listener first calls the service's zone update for the entry (`focusPane(index)` and `setFocusZone("terminal")` for center, the quake zone for quake) and then stops propagation. `destroy` and `dropShellEntry` close the controller and unmount the root. While the bar is open the scroll indicator `top` is `44px`, otherwise `8px`.
- `TerminalFindBar.tsx` renders inside `<Provider store={appStore}><TooltipProvider delay={0}>` (as `src/main.tsx:22-29`); `Input` (plain input), counter, case toggle `Button`, previous and next `Button`s with `Tooltip`, close `Button`. Keys by `event.code` (`Enter`, `NumpadEnter`, `Escape`, `Tab`) with `e.shiftKey`; `stopPropagation`; Tab cycles inside the bar. The host `div` has `data-terminal-find` and a native `mousedown` listener that stops propagation.
- `theme.ts`: add `findMatchBackground` and `findCurrentBackground`.
- `shortcuts.ts`: change `open-files` to `keys: "leader shift+f"` with `group: "surfaces"`. Add `{ id: "terminal-find", label: "Find in Terminal", keys: "ctrl+shift+f", category: "action", keywords: ["find", "search", "terminal", "scrollback"], handler }`. The handler computes `findTarget` first and returns on `null` without touching the zone; for `center` it sets the zone to `terminal` if needed, then opens the bar with a pending focus request; for `quake` it leaves the zone alone.
- `useKeyboardShortcuts.ts`: early return for targets inside `[data-terminal-find]` in both Tab branches (terminal zone `:143-150`, quake `:154-160`).
- `TopBar.tsx:250`: the Files hint becomes the leader form, matching how neighbours write leader hints (check them first).
- Docs: `docs/shortcuts.md` and `docs/patterns.md` sections 1.2/1.3: `Ctrl+Shift+F` find in terminal, `leader Shift+F` Files.

## Per-phase risk

- [Making `terminal` mutable and adding a handler changes every session construction] → One constructor path (`with_config_and_pixels`); `cargo test` covers all session tests.
- [OSC 52 flood] → One write per chunk, one ordered worker, frontend toast dedupe.
- [The scroll anchor undoes the scroll] → `last_scrollback_rows = total` inside `scroll_to_stable_row`; the Red test asserts through `grid_snapshot()`.
- [A sync command stalls every terminal] → Both commands are `async`, clone the session `Arc` and drop the global guards first.
- [Search cost under the lock] → Compact copy only (about 6 MB for 10,000x200); budget 10 ms under the lock, measured by an ignored spike that runs first; over budget the pre-decided chunked copy ships (design D5), the build does not stop. Single-flight, user-triggered only.
- [Out-of-order responses] → Sequence number, open check, entry-registered check, single-flight.
- [Output changes the snapshot or drags the viewport] → There is no refresh path; the property test `snapshot invariant` asserts it.
- [Stale rows after resize or eviction] → Reflow epoch plus range check in the scroll command, frontend `reflowEpoch` (from `GridUpdate`) and `altScreen` check; Enter searches again.
- [Highlights stale after any `viewportTop` change or partial repaints] → Repaint old and new highlight rows on every `viewportTop` change; every repaint goes through `repaintRows`.
- [The find input loses focus, or its guard sticks after a hidden entry] → Live `findOwnsFocus`, `releaseFocus()` in the hide paths, native `mousedown` handler that sets zone and pane before stopping; walk step.
- [A full ring lets a scrolled-up view slide] → Out of scope, follow-up; walk row notes it.
- [Tab or Esc leaking to the PTY from the bar] → Guards in both Tab branches, bar handles Tab, `stopPropagation`; walk step in center and quake.
- [Triple click still releases to a TUI] → `suppressRelease` and `mouseUpAction`, tested.
- [Toast steals focus] → `captureFocus` before the toast, restore at once and on the next frame.
- [The React root lacks providers] → Wrap with `Provider` and `TooltipProvider delay={0}`.

## Verification

- `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && rtk proxy cargo fmt --check`
- `npx tsc --noEmit`
- `pnpm test`
- Manual walk: see the walk group in `tasks.md`.
