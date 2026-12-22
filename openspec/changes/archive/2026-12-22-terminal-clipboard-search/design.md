## Context

OSC 52 reaches the emulator. `performer.rs:771-775` in the wezterm-term checkout calls `set_clipboard_contents(selection, data)` for a write, ignores `QuerySelection`, and calls it with `None` for a clear. `set_clipboard_contents` forwards to a `Clipboard` handler only when one is installed (`term/src/terminalstate/mod.rs:704-713`). Nergal installs none, so every OSC 52 is dropped. The OSC parser decodes the base64 payload before it reaches the handler (`termwiz/src/escape/osc.rs:173-174`), and `selection_to_selection` maps `p` to `PrimarySelection` and every other letter or none to `Clipboard` (`performer.rs:1064-1075`).

The copy-on-select path is the frontend command `terminal_clipboard_write` (`src-tauri/src/pty.rs:2715`), which runs `arboard` inside `spawn_blocking`. The PTY reader thread (`pty.rs:1380-1425`) already drains small flags from the session after each `advance_bytes` (`take_query_seen`, `take_kitty_capped_notice`) and emits Tauri events (`terminal:kitty-capped`). `src/stores/hooks.ts:502` turns that event into a toast.

The frontend keeps only the viewport (`entry.grid`). The backend screen holds the scrollback (10,000 lines, `config.rs:56`). `grid_snapshot` reads the visible window as physical rows `start..end` from the ring (`session.rs:869-875`). A scroll offset of 0 is the live bottom.

Double click selects a word (`terminalService.ts:1216-1240`, `wordRangeAt` at `:1322`). `mousedown` starts a drag selection for every left press (`:1066-1095`).

## Goals / Non-Goals

**Goals:**
- A program can copy to the clipboard with OSC 52, with a cap and a visible toast.
- Triple click copies a logical line.
- `Ctrl+Shift+F` searches the screen and the scrollback of the focused terminal, with highlight, next and previous.

**Non-Goals:**
- OSC 52 read or any reply to it (denied by the user).
- OSC 52 to the primary selection.
- Regex search, search history, replace.
- A search across several terminals at once.
- A setting to turn OSC 52 off. The toast and the cap are the guard for now.
- Highlighting matches in the selection copy text.

## Decisions

### D1. OSC 52 goes through a queue and one ordered writer

`Session` installs a `Clipboard` handler at construction through `terminal.set_clipboard`. The handler holds an `Arc<Mutex<ClipboardInbox>>` shared with the session. `set_contents` ignores `None` (the real `ClearSelection` form `ESC]52;c BEL`), ignores `PrimarySelection`, and **ignores an empty string**: termwiz parses `ESC]52;c;BEL` (three fields, empty payload) as `SetSelection(c, "")`, not as a clear (`termwiz/src/escape/osc.rs:173-176`), and an empty write must not empty the clipboard. For non-empty text it drops text longer than `OSC52_MAX_BYTES = 1_048_576` and records the drop. Otherwise it keeps the text, replacing an earlier one from the same chunk.

The reader thread calls `take_clipboard_writes()` after each `advance_bytes`, next to the existing drains. It sends the result to **one dedicated clipboard worker** (a `std::sync::mpsc` channel consumed by a single thread, started on first use). The worker writes through the function extracted from `terminal_clipboard_write` and then emits `terminal:clipboard` with `{ session_id, outcome }` (a job from the reader is wrapped with its session id; the payload is built by the pure `clipboard_payload`). One worker keeps writes in order: with a thread per chunk, a slow 1 MiB write could finish after a later small one and leave the older text on the clipboard. The same applies to the user's own copies: `terminal_clipboard_write` (copy-on-select and `dblclick`/triple click) also goes through this worker, as a job of kind `user` that answers its caller through a oneshot and emits no `terminal:clipboard` event; otherwise a slow OSC 52 write could finish after the user's selection copy and overwrite it. The command stays `async` and awaits the oneshot. **The queue is bounded by coalescing.** After each write the worker drains what arrived meanwhile and collapses it before running anything: only the latest pending OSC 52 write survives, an OSC 52 write queued before a user copy is dropped (the user's copy would overwrite it at once), user copies are never dropped, and repeated `blocked` notices collapse to one per session. So a `cat` of a log full of OSC 52 sequences leaves at most one pending write (up to 1 MiB) and a user copy waits behind at most the write already in flight. The job being written is never coalesced, which keeps the ordering above. A pure function `clipboard_events(write) -> Vec<Outcome>` maps an inbox result to the events to emit, so the mapping is unit-tested without a Tauri app.

Why a queue: the emulator calls the handler from inside `advance_bytes`, under the session mutex, and the session has no `AppHandle`. Writing the clipboard there would block the reader on Wayland I/O.

The cap is checked on the decoded text. The OSC parser buffers the whole sequence and decodes base64 before it calls the handler, and its buffer has no limit (`vtparse/src/lib.rs:307-327`). So the 1 MiB cap bounds what reaches the clipboard, not the memory a hostile stream can make the parser hold. That gap predates this change and is left as a follow-up.

Alternatives: (a) give the handler an `AppHandle` and write directly. Rejected: arboard blocks inside the reader's lock. (b) A thread per write. Rejected: ordering. (c) Send the text to the frontend. Rejected: an extra IPC round trip with up to 1 MiB, and a hidden webview would not copy.

### D2. The toast comes from an event, deduplicated in the frontend

The event reuses the listener style of `terminal:kitty-capped` in `src/stores/hooks.ts`. The listener sets `toastsAtom` with "Copied to clipboard" (type `success`) or "Clipboard write blocked: over 1 MiB" (type `error`). A program that loops OSC 52 would flood toasts, so the listener drops a toast when the previous one of the same outcome was under 1 second ago. In WebKitGTK a toast mount can steal focus for a frame, and OSC 52 arrives while the user types (a yank in vim or tmux). The element that loses focus is not the emitting entry's: it is whatever holds focus now, such as another terminal while a background session yanks, or a find bar input. So the listener calls `captureFocus()` from a small `focusRestore.ts` before it sets the toast. `captureFocus` returns a restore function, or a no-op when `document.activeElement` is neither a terminal textarea nor a `[data-terminal-find]` input. The listener calls the restore function right after setting the toast and again in the next animation frame, mirroring the copy-on-select path (`terminalService.ts:1156-1170`). The module takes the document as a parameter so a test needs no DOM. The clipboard write itself is not throttled; the one-per-chunk coalescing bounds it.

### D3. OSC 52 is on by default and visible

A silent clipboard write from untrusted output is a known risk (`cat` of a hostile file replaces the clipboard). The default is on, because the user asked for it, and every write shows a toast. A setting stays out of scope; see Risks.

### D4. Triple click handles itself on `mousedown`

`mousedown` with `e.detail === 3` selects the logical line, copies, sets `entry.suppressRelease = true` and returns before the drag bookkeeping, leaving `isDragging` false. The canvas `mouseup` handler sends a left release to the app when `!isDragging && isAltScreen` (`terminalService.ts:1173-1180`). A pure `mouseUpAction({ isDragging, isAltScreen, suppressRelease })` decides that. `isDragging` has precedence: `{ isDragging: true, suppressRelease: true }` gives `finish-drag`, so a flag left set cannot swallow a later real drag. Otherwise `suppressRelease` gives `none`, so a triple click over a mouse-reporting TUI sends no report. The flag can stay set when the user releases outside the canvas and the `mouseup` handler never runs, so every `mousedown` that does not set it clears it. Only the third press is suppressed: the first two clicks still reach a mouse-reporting TUI as ordinary clicks (`finishSelectionDrag` sends press and release for a click), which is the existing behavior. The browser fires `dblclick` only for the second click, so the two handlers do not overlap. The second click still starts a one-cell drag that `dblclick` replaces; the third press replaces that. A fourth press (`detail` 4) starts a normal selection.

`logicalLineRange` and the joined text reuse `rowChain` and `chainText` from `src/components/terminal/linkDetect.ts` (`terminal-links`) instead of duplicating them. This change therefore **builds after `terminal-links`**: it needs `entry.wrapped`, the column-indexed rows with an empty continuation cell, and those helpers. A wrapped row keeps its trailing blanks, because the line really filled the row; the last row is trimmed. The selection is `anchor = (first, 0)`, `head = (last, cols - 1)`, so the existing highlight paints it. The drag bookkeeping fields are set for the **first** row of the chain: `selectionAnchorText = rowText(entry, first)` and `selectionScrollOffset = entry.scrollOffset`. `syncSelectionToContent` (`terminalService.ts:1331-1356`, alt screen only) relocates the anchor by searching `selectionAnchorText`; copying the `dblclick` tail (`rowText` of the clicked row) would, for a click on the last row of a chain, store the text of `last` for an anchor on `first`, and the selection would slide down `last - first` rows on the next update. The copy text does not use `serializeSelection`, which joins rows with a newline. The code shares the copy-and-toast tail with `dblclick` through one helper.

Alternatives: (a) count clicks with a timer. Rejected: `detail` is the platform click count. (b) Change `serializeSelection` to join wrapped rows. Rejected: it changes drag-copy for every user.

### D5. Search and scroll: one backend model over stable rows

The user decided the search model (2026-12-09): **a snapshot search**, like `less` and `tmux`. Matches are computed when the query or the case toggle changes and on Enter or Shift+Enter when the snapshot is stale. New output never updates the matches, the counter or the viewport. If the content moved (a resize rewrap or scrollback eviction), Enter searches again before it navigates. This removes every refresh mechanism of the earlier draft: no throttle, no max wait, no refresh sequencing, no hidden-entry refresh.

The frontend holds only the viewport, so the backend owns the search and the scroll target.

**Compact snapshot, then match off the lock.** `Session::collect_logical_lines(&self) -> LogicalLines` reads every physical row with `Screen::for_each_phys_line` (no per-line clone, unlike `lines_in_phys_range`, `screen.rs:888-895`) and joins rows linked by `last_cell_was_wrapped()` into logical lines. Each `LogicalLine` keeps one **raw** `String` (not case-folded) with trailing blanks trimmed, `cols: Vec<u16>` (the screen column of each char, one entry per char), and `row_starts: Vec<(i64 stable_row, usize char_index)>` (where each physical row begins in the text). `LogicalLines` also carries `alt_screen` and the `reflow_epoch`. For 10,000 rows of 200 columns that is about 2 MB of text and 4 MB of columns, instead of the 40 MB of a `Vec<char>` plus a `(i64, usize)` per char. The copy runs under the session lock. The lock is then released and `find_matches(&LogicalLines, query, case_sensitive) -> SearchResult` runs on the copy in `spawn_blocking`. The raw text is stored because the snapshot does not know `case_sensitive`: a folded copy would make a case-sensitive search compare the raw query to lowercase text. Folding happens off the lock, inside `find_matches`, only when `case_sensitive` is false: per char (`to_lowercase` keeping the first char), so chars stay one to one with `cols`, and the query is folded the same way. Matching uses std `str::find` (two-way) on the (folded) `String`, which is linear, instead of a char loop. Byte offsets from `find` become char indexes through a cursor that only moves forward across the matches of one line, so the conversion stays linear. Matches do not overlap. The query is capped at 256 chars.

**Budget and fallback (decided now, so the build never stalls).** The lock holds only a straight copy of raw text and `u16` columns, with no folding. The first backend task is a spike: measure `collect_logical_lines` on 10,000 rows of 200 columns (release build, ignored test that prints the timing) and record the number in the commit message. Rule: at most **10 ms** under the lock is accepted as is (a keystroke or a PTY chunk waits at most that long, once per user-triggered search). If the measured time is over 10 ms the builder ships the pre-decided fallback instead of stopping: copy in **chunks of physical rows (500 shipped; 1,000 was the first guess and measured 10.08 ms, over the gate)**, locking the session once per chunk and releasing it between chunks. Each chunk is read by stable row index (`stable_row_to_phys`; a row that was evicted meanwhile is skipped). A chunk boundary moves forward to the end of a wrapped chain, so a logical line is never split. The chunked copy records `reflow_epoch` at its first chunk and compares it, and the alt-screen flag, at every later chunk; on a change of either it restarts, at most 2 restarts, and the third attempt returns the result of a single full-lock copy. The epoch in the result is the one of the first chunk, so a stale snapshot is still caught by the scroll command. This costs one extra task (3.8b), written as conditional on the measured number. Spike numbers (release build, LTO off, 10,000 rows of 200 columns, noisy machine): single-lock copy 64.17, 85.80 and 69.12 ms; `find_matches` off the lock 25.30, 32.72 and 25.29 ms; chunked copy at 1,000 rows, longest lock hold 10.08 ms over 11 chunks; chunked copy at 500 rows, longest hold 3.90 ms over 21 chunks (71.76 ms total), which is what ships. Searches are single-flight (D7), so the cost cannot pile up. A search runs only on a user action, so a hidden or idle terminal costs nothing.

**Commands never hold the global map.** `terminal_search` and `terminal_scroll_to_row` are `async`. Each resolves the PTY, clones the `Arc` of the terminal's `session` and, for scroll, also `handle.differ` and `handle.notify` (`emitter.rs:38-45`), then drops the `state.instances` and `session_ptys` guards before it locks anything else (the `session` lock, `invalidate()` and `wake()` all run outside `instances`). The `terminal_scroll_to_bottom` shape (sync command, `instances` held while locking the session, `pty.rs:3297-3305`) is not copied: in Tauri 2 a sync command runs on the main thread, and `terminal_input` takes the same `instances` lock for every PTY (`pty.rs:2981`), so it would stall keystrokes in all terminals.

**The scroll command checks staleness.** `terminal_scroll_to_row(session_id, stable_row, epoch) -> ScrollOutcome` with `scrolled`, `stale` and `unavailable`. The session holds `reflow_epoch: u64`, bumped in `resize_with_pixels` whenever the column count changes, because `Screen::resize` rewraps the scrollback without touching `stable_row_index_offset` (`screen.rs:97,190`), so a stable row then names other content. `scroll_to_stable_row` first compares the epoch, then validates `stable_row` against the stored range `[phys_to_stable_row_index(0), phys_to_stable_row_index(total - 1)]` with ordinary `i64` compares, before it calls `stable_row_to_phys`. That avoids the subtraction overflow that a webview-supplied `i64::MIN` would cause (a debug panic with the session mutex held poisons the mutex and kills the terminal). Epoch mismatch or an out-of-range row gives `stale`; the alt screen gives `unavailable`. Check and scroll happen under one session lock, so no resize or eviction can land between them.

The offset is `end = (phys + rows - rows / 2)` bounded with `max(rows)` then `min(total)` (explicit, never `clamp`, which panics when `rows > total`) and `scroll_offset = total - end`. `last_scrollback_rows = total` is set in the same step, because `grid_snapshot` adds the growth since its own last call to a non-zero offset (`session.rs:857-867`), so output that arrived since the last snapshot must not be added on top. Its test goes through `grid_snapshot()` (visible row index and `viewport_top`), not through `scroll_offset()`.

**Known limit, out of scope.** The anchor compensates scrollback growth only. When the ring is full, `scrollback_rows()` stays constant while the oldest rows are discarded (`last_scrollback_rows` never grows), so a viewport scrolled up slides by one row per new output line. This predates the change. A fix anchors the offset on the stable row of the viewport top. It is tracked as a follow-up issue and the walk notes it. Highlights stay correct meanwhile, because they derive from `viewportTop` (D6). This change does not claim to fix the anchor in that case.

**Search results say which screen they came from.** `SearchResult` carries `alt_screen`. Stable rows of the primary and alternate screens are not comparable, so the controller treats a snapshot whose `altScreen` differs from the entry's current value as stale (D7).

**Only a user action scrolls or searches.** The viewport moves for a query change, Enter and Shift+Enter. Streaming output never drags the view.

Stable row indexes survive new output and scrollback trimming (`Screen::stable_row_to_phys` returns `None` once a row is gone).

Alternatives: (a) mirror the scrollback to the frontend. Rejected: 10,000 rows of cells per terminal in JS. (b) Physical rows. Rejected: they shift when the ring drops rows. (c) Hold the lock for the whole match. Rejected: the reader waits on the same lock. (d) Live refresh of matches. Rejected by the user (2026-12-09): it needs a backend signal for content outside the viewport, a throttle with a max wait, and a refresh for hidden terminals, all to track what `less` and `tmux` do not track.

### D6. The grid update carries `viewportTop`

The frontend needs the stable index of its first visible row to place the highlights of the snapshot. `grid_snapshot` computes it as `phys_to_stable_row_index(start)` and the differ sends it as `viewport_top` on every update, and counts a change as a reason to emit. The frontend stores `entry.viewportTop`. A match segment shows at viewport row `stable_row - viewportTop` when that is between 0 and `rows - 1`.

Alternative: return `viewportTop` only from the search command. Rejected: scrolling would leave highlights misplaced until the next search.

### D7. The find bar is a React component mounted per terminal entry

The bar lives inside `entry.container`, because the container is moved between panes and the quake region by `appendChild`. A `FindController` per entry holds the state: the draft query, the case flag, the snapshot (`query`, `caseSensitive`, `matches`, `truncated`, `altScreen`, `epoch`, `current`), `open`, the pending-focus window and the search state. It notifies subscribers. A React root, created on the first open, renders `TerminalFindBar` into a host `div` inside the container. A separate root has no providers, so it renders inside `<Provider store={appStore}><TooltipProvider delay={0}>` exactly like `src/main.tsx:22-29`, otherwise tooltips fall back to the base-ui delay. The component uses `Input`, `Button`, `Kbd`, `Tooltip` and the tokens of `docs/design.md` sections 1.1, 3.1, 3.3, 3.4 and 3.7, no native `title`. The root unmounts when the entry is disposed.

The input is a plain `<input>`, never a `<textarea>`, because `Workspace.tsx:298` and `:338` query `[data-focus-zone='terminal'] textarea`. The bar carries `data-terminal-find`. Key handlers match `event.code` (`Enter`, `NumpadEnter`, `Escape`, `Tab`); Shift comes from `e.shiftKey`.

**Search flow, snapshot model.**
- A query or case change schedules a search after a 150 ms debounce. The result replaces the snapshot, `pickCurrent` chooses the current match, and the controller scrolls to it.
- Enter and Shift+Enter, in this order: (1) when a debounce is pending, flush it now (cancel the timer, run the search, go to the match it picks, no extra step). (2) When the draft (`query`, `caseSensitive`) differs from the snapshot's and a `terminal_search` is already in flight or queued, set `navigateOnArrival` and issue nothing: the arriving response goes to its picked match, once. Navigating the previous query's matches first would scroll twice. (3) When the snapshot is usable and matches the draft, step with `stepIndex` and call `terminal_scroll_to_row(stableRow, epoch)`. (4) When the snapshot is stale, search again as a new query and go to the match `pickCurrent` picks, no extra step. A `stale` answer from the scroll command takes path 4. An `unavailable` answer (alt screen) is not an error: the stepped index and the counter stay, the current highlight is repainted, and no scroll happens.
- Stale means: `snapshot.epoch !== entry.reflowEpoch`, `snapshot.altScreen !== entry.isAltScreen`, or the scroll command answered `stale`. `entry.reflowEpoch` is the backend `reflow_epoch` carried by every `GridSnapshot` and `GridUpdate` (the differ counts a change as a reason to emit). The frontend `cols` is not used: `fit()` writes `entry.cols` before the backend applies the resize (`terminalService.ts:1589-1597`, `sendResize` after), so a search landing in that window would look usable while its matches use the old wrap. A column round trip (panel opened, then closed, with output in between and a full ring) returns to the same `cols` while stable rows point at other content, but the epoch has counted both changes, so it still marks the snapshot stale. The two checks are a pure `snapshotUsable(snapshot, { reflowEpoch, isAltScreen })` that also hides the highlights, so a wrapped line never shows a highlight on the wrong cells. The counter keeps its text; it is the snapshot's.
- Output, scrolling by the user and the cursor never touch the snapshot.
- **Single-flight.** At most one `terminal_search` runs. A request made while one runs replaces the single queued request (latest wins) and is issued when the running one returns. Every request carries a sequence number; a response is applied only when it is the latest requested, the bar is open and the entry is still registered. The scroll command is sent after the search that picked its target, in order.

**Focus.** Two things take focus away from the input today. `TerminalManager.tsx:104-108` runs `focusActive()` when the zone flips to `terminal`, after the handler, and `TerminalPane.tsx:150-157` runs `focusActive()`, `focusPane(index)` and `setFocusZone("terminal")` on every `mousedown` inside the pane, which includes the bar. The fix has four parts:
1. The bar host stops native `mousedown` propagation (React events of a second root still reach the first root's fiber through DOM bubbling, so it is a native listener on the host). Because that stop also cuts the pane handler's work, the host listener first does it: it calls an `onBarMouseDown` callback that the service wires to the same zone update (`focusPane(index)` and `setFocusZone("terminal")` for a center entry, the quake zone for a quake shell), then stops propagation. Without that, a click on the bar of an unfocused pane, or back on the bar after the right panel held focus, would leave a stale zone and pane.
2. `focusActive` returns early when `findOwnsFocus(entry)` is true.
3. `findOwnsFocus` is computed **live**, not kept from focus and blur events: `pendingUntil > now` (a focus request, valid 300 ms) or `document.hasFocus() && host.contains(document.activeElement)`. It covers the whole bar, not only the input: a click on `next` or a Tab onto a button must not lose focus to the terminal either. The pending window opens on `open` and on every bar `mousedown` (`onBarMouseDown` calls `controller.requestFocus()` after it sets the zone), because the zone change runs `focusActive()` from `TerminalManager.tsx:104-108` before the clicked button holds focus, and without the window the textarea would take it and the next Enter would reach the shell. WebKitGTK does not reliably fire `blur` when a container becomes `display:none` (`terminalService.ts:939-941`), so an event-maintained flag could stay true forever after a session switch and make `focusActive()` return early for good. The bar host is injected into the controller as `isBarFocused()` (`document.hasFocus() && host.contains(document.activeElement)`) so the check is testable. **Explicit requests win:** `focusActive(region, { force })` takes a `force` flag; the user-action paths that mean "go to the terminal" (`focus-terminal`, `Ctrl+Ñ`, `leader .` in raw mode, the zone effect only when the zone changed from a non-terminal zone is NOT forced) pass `force: true`, which calls `entry.find?.releaseFocus()` and focuses the textarea; the bar stays open. Without it, with the find input focused those shortcuts would do nothing and only Esc or a click would leave.
4. `hideEntry` and `setRegionVisible` (`terminalService.ts:345` and `:364`; `hideResources` takes the narrow `HideTarget` type in `entryLifecycle.ts:1-4`, which has no `find`, so the call goes in these two, not in `hideResources`) call `entry.find?.releaseFocus()`, which clears the pending window, so a hidden entry holds no guard even when the live check would pass. Esc clears the state and focuses the textarea explicitly. Clicking the canvas with the bar open moves focus to the textarea through `focusCanvas`, which does not go through `focusActive`, and the bar stays open.

`Ctrl+Shift+F` with the bar already open calls `controller.focusInput()`: it focuses the input and selects its text, and runs no search and resets no state.

**Tab.** `useKeyboardShortcuts.ts` has two Tab branches, the terminal zone (`:143-150`) and the quake zone (`:154-160`). Both get an early return for targets inside `[data-terminal-find]`. The bar then handles Tab itself with `preventDefault` and keeps focus inside: input, previous, next, case toggle, close, back to the input (Shift+Tab reverses). Tab never reaches the PTY and never leaves the bar by the browser's native traversal.

**Layout.** The bar anchors to the top right. The scroll indicator sits at `top: 8px; right: 12px` (`terminalService.ts:638-656`) and must show when a match scrolls into history, so while the bar is open the indicator moves down by the bar height (`top: 44px`) and returns on close. A match clamped to viewport rows 0 to 1 near the right edge can sit under the bar; this is accepted and documented.

**Highlights** are drawn by `paintFindMatches(entry, ys)` called from inside `paintOverlays(entry, ys)` before the selection, and paints only the rows in `ys`. That is the real code since 72b838fb (`terminal-text-attributes-cursor`): the pure `repaintRows(ys, rows, cursorY, painters)` in `src/components/terminal/repaintRows.ts` filters out-of-range rows, runs `paintRow` for each, `paintOverlays` once, then `paintCursor` only when the cursor row is among them; `terminalService.ts` wraps it as `repaintRows(entry, ys)` (`:1735`) and `paintOverlays(entry, ys)` (`:1731`) currently calls `paintSelectionRows`. This change adds `paintFindMatches(entry, ys)` there, before the selection. A translucent overlay painted on a row that was not repainted would darken it again. A find-state change (new snapshot, current match, close, snapshot becoming unusable) repaints the affected rows through `repaintRows`. While the bar is open, **any** change of `viewportTop` repaints every row that held a highlight before and every row that holds one after. Content-identical rows (repeated lines, blanks) are not resent by the differ on a scroll, so they would keep an old highlight otherwise. `findRects` uses `cellSpan` from `terminal-links` for the width of a wide cell. Colors are `findMatchBackground` and `findCurrentBackground` in `TERM_THEME`.

**Current match.** `pickCurrent(matches, viewportTop, rows)`: for a new query, pick the newest match whose first row is at or above the last visible row (`viewportTop + rows - 1`); when every match is below, pick the first. At the live bottom with every match in history this picks the newest match, which is what "type and jump back to the last occurrence" needs. Order is oldest to newest, Enter moves to the next index and wraps. There is no "keep the previous match": with no refresh, the current match changes only through navigation or a new search.

Alternatives: (a) imperative DOM like the scroll indicator. Rejected: it cannot reuse `Tooltip`, `Input` and the tokens. (b) One bar in `TerminalPane` per pane. Rejected: quake shells have no `TerminalPane`.

```mermaid
flowchart TD
  K["Ctrl+Shift+F"] --> H[terminal-find handler]
  H --> T{findTarget: quake zone, else focused center entry, exists?}
  T -- no --> N0[do nothing, zone unchanged]
  T -- yes --> OPEN{bar already open?}
  OPEN -- yes --> FI[focus input, select text]
  OPEN -- no --> Z[center only: set zone terminal] --> O[open bar, request input focus]
  O --> Q[type: debounce 150 ms] --> SF[single-flight terminal_search]
  SF --> L[collect compact lines under lock, match off lock]
  L --> R[snapshot: matches, epoch, altScreen]
  R --> P[pickCurrent] --> G[terminal_scroll_to_row stable_row, epoch]
  E[Enter / Shift+Enter] --> PD{debounce pending?}
  PD -- yes --> SF
  PD -- no --> IF{draft differs and a search is in flight?}
  IF -- yes --> NA[navigate on arrival, no new request]
  IF -- no --> US{snapshot usable? epoch and screen match}
  US -- no --> SF
  US -- yes --> G
  G --> OUT{outcome}
  OUT -- stale --> SF
  OUT -- scrolled --> U[grid update with viewportTop] --> PF[repaintRows -> paintOverlays -> paintFindMatches]
  NO[new output] -. never touches the snapshot .-> R
  X[Esc] --> C[close, clear highlights, focus textarea]
```

### D8. The shortcut is a global `Ctrl+Shift+F`; Files moves to `leader Shift+F`

User decision (2026-12-09), replacing the earlier `leader /`. `Ctrl+Shift+F` is a global in the Surfaces layer, matched by `event.code` `KeyF`. It is not on the never-bind list in `docs/shortcuts.md`. It is taken today by `open-files` (`src/stores/shortcuts.ts:596`), so this change **moves an existing binding**: `open-files` becomes `keys: "leader shift+f"`, following `leader shift+b` and `leader shift+w`. `leader shift+f` is free: the only `f` leader entry is `toggle-reading-mode` on plain `leader f` (`shortcuts.ts:547`), and the shift form has a different signature.

The handler works in this order, so a failed lookup changes nothing. A pure `findTarget({ zone, quakeEntryExists, centerEntryExists }) -> "quake" | "center" | null` decides: zone `quake` with a quake entry gives `quake`; otherwise a focused center entry gives `center`; otherwise `null`. For `null` the handler returns without touching the zone. For `quake` it opens the bar and leaves the zone alone. For `center` it sets the zone to `terminal` when it is not, then opens the bar with a pending focus request (D7), so the zone effect's `focusActive()` does not steal focus from the input.

References to the old Files binding found by grep: the registry entry, the TopBar tab hint `shortcut: "Ctrl+Shift+F"` (`src/components/layout/TopBar.tsx:250`) and `F files` in the `keyboard-shortcuts` spec `Panel opening shortcuts`. `docs/shortcuts.md`, `docs/patterns.md`, other components and the which-key popover (derived live from the registry) hold no literal reference to it; the docs still gain the new bindings.

Alternative: keep `leader /`. Superseded by the user in favour of the familiar find key.

## Risks / Trade-offs

- [Muscle memory for `Ctrl+Shift+F` = Files] → The TopBar hint and the command palette show `leader Shift+F`; the move belongs in the changelog.
- [`Ctrl+Shift+F` is global, so it also fires from an editor or input] → Accepted by the user; the handler only moves focus when a terminal exists.
- [OSC 52 write lets any program replace the clipboard] → 1 MiB cap, a toast per write, primary selection ignored, query denied. A setting to disable it is a follow-up if the user wants it.
- [Search holds the session lock] → Only the compact raw-text copy runs under the lock (at most 10,000 rows, about 6 MB); folding and matching run off the lock in `spawn_blocking`. Acceptance: at most 10 ms under the lock on 10,000 rows of 200 columns, measured first by a spike; over it, the chunked copy of D5 ships instead of stopping. Searches run only on user action and are single-flight.
- [The snapshot goes stale while output streams] → Deliberate (user decision, like `less` and `tmux`): the counter and highlights stay as searched; Enter searches again when the content moved. Highlight positions derive from `viewportTop`, and any `viewportTop` change repaints the old and new highlight rows.
- [Resize reflow makes stable rows point at other content] → Reflow epoch in the result and in the scroll command, plus a frontend `cols` check that hides highlights; Enter searches again.
- [A full scrollback ring lets a scrolled-up view slide] → Pre-existing, out of scope with a follow-up; the walk notes it.
- [A webview-supplied stable row overflows] → Range check with `i64` compares before `stable_row_to_phys`; a test with `i64::MIN` and `i64::MAX`.
- [A match clamped to viewport rows 0 to 1 sits under the bar] → Accepted and documented.
- [The OSC parser buffer is unbounded, so the 1 MiB cap does not bound memory] → Predates this change; recorded as a follow-up, not fixed here.
- [The match counter stalls on very large result sets] → Capped at 10,000, shown as `10000+`.
- [Wide or multi-character cells misalign columns] → Segments use `cell_index()`; tests cover a wide character.
- [The find input loses focus to the terminal (zone effect, pane `mousedown`, WebKitGTK paint)] → `findOwnsFocus` guard in `focusActive`, native `mousedown` stop on the bar host (after it sets the zone and pane), pending-focus request on open; verified in the walk.
- [A stale `inputFocused` flag blocks `focusActive` forever when WebKitGTK skips `blur` on `display:none`] → `findOwnsFocus` is a live check (`document.hasFocus()` and `host.contains(activeElement)`), plus `releaseFocus()` in `hideEntry` and `setRegionVisible`; a Red test covers the hidden-without-blur case.
- [`focusActive` swallows explicit focus requests while the find input is focused] → `force` flag for `focus-terminal` and `leader .`; a Red test and a walk row.
- [A column round trip makes `cols` equal again while stable rows moved] → The check uses `reflow_epoch` from the backend, not `cols`; a Red test for the round trip.
- [The OSC 52 toast steals focus from whatever holds it] → `captureFocus()` before the toast, restore at once and on the next frame; covers another terminal and the find input.
- [Triple click overlapping the double-click toast] → The third press replaces the selection and raises its own toast.
- [Another builder lands in the same files] → See Builder coordination in `implementation.md`.

## Open Questions

- Whether a Settings toggle for OSC 52 is wanted. Default chosen: always on.

## Revision 1: typing returns a scrolled-back view to the live bottom (2026-12-21)

The close checks found the scroll indicator promising `type or press End to return` while typing left a free shell pane scrolled back (close checks 2). The text dates from the first scrollback commit (40acefbd), which also decided the opposite in code: `terminal_input_for_agent` (`src-tauri/src/pty.rs`) carries a comment that it deliberately does not snap to the bottom on input, so a user can read history while typing, with Shift+End or Escape as the opt-in snap. Nothing snapped on typing in any pane kind: agent panes, free shell panes and quake shells all write through the same `terminal_input` path, and `grid_snapshot` keeps a scrolled-back view anchored while output grows. The hint was wrong everywhere; the walk just saw it first in a free shell pane. This change's own spec (requirement "End returns a scrolled-back view to the live bottom") states the hint text, and the walk fix D1 locked it in a test.

Decision: the behavior follows the hint, as in xterm (`scrollTtyKeypress`), GNOME Terminal ("scroll on keystroke"), kitty, Alacritty and WezTerm (`scroll_to_bottom_on_input`). The backend resets the scroll offset before it writes a key from `terminal_input_for_agent` or a paste from `terminal_paste_inner`, and invalidates the differ the way `terminal_scroll_to_bottom` does, so the next update repaints the live screen. It is one place for every pane kind. Lone modifiers never reach the backend (the frontend drops them), so holding Ctrl or Shift to copy or to scroll keeps the view. The End and Escape keys keep their frontend rule (snap without a PTY byte).

Alternatives: (a) keep the April decision and change the hint to `press End to return`. Rejected: the spec and the locked test of D1 state the typing hint, the walk expected typing to return, and every mainstream terminal does so; reading history while typing stays possible with the find bar, whose input does not reach the PTY. (b) Snap in the frontend before `sendKeyEvent` and the paste call. Rejected: three senders (keys, IME text, paste) and a second IPC round trip per key, against one reset next to the write in the backend.
