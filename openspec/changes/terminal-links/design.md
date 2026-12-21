## Context

The backend sends each visible row as `CellSnapshot[]`. A cell carries `hyperlink: Option<String>` (OSC 8 URI), built at `src-tauri/src/terminal/session.rs:923`. The frontend keeps only the viewport grid in `entry.grid`. Hover sets the pointer cursor and nothing else (`terminalService.ts:1114-1119`). A plain click without drag opens the URI through `@tauri-apps/plugin-shell` `open` (`terminalService.ts:1130-1137`). `paintRow` underlines a cell only for the SGR underline attribute (`terminalService.ts:1714-1722`).

The shell plugin runs `open` through a default scope regex that accepts only `http(s)://`, `mailto:` and `tel:` (`tauri-plugin-shell` 2.3.5, `src/lib.rs:152`). `src-tauri/tauri.conf.json` sets no override. So `file://` links never worked, and `tel:` works. The frontend applies no scheme filter.

Files open in the right panel as a tab `file:<path>` with `data: { path, sessionId, line }`, and the openers disagree on what `<path>` is: the file browser uses the relative path that `list_directory` returns (`FileBrowser.tsx:143`), the activity drawer uses the action path as given (`ActivityDrawer.tsx:250,316`), and the deep link uses the URL path (`deepLinkRouter.ts:435`). `RightPanel.tsx:476-481` passes `line` to `CodeEditor` as `gotoLine`. `openTabAction` (`src/stores/rightPanel.ts:142`) only re-activates a tab with the same id and ignores new `data`; with different spellings of one file two tabs would exist over the same file. The file commands confine paths to the session base with `fs_guard::resolve_within_base`, which rejects `..` and any path whose canonical form leaves the base (`src-tauri/src/fs_guard.rs:34-52`).

The emulator knows which rows wrap (`Line::last_cell_was_wrapped`), but the snapshot does not carry it.

## Goals / Non-Goals

**Goals:**
- OSC 8 links are visibly links on hover.
- Plain URLs and existing workspace files open with Ctrl+click.
- One scheme allowlist guards every open.
- Detection and hover logic are pure helpers with vitest coverage.

**Non-Goals:**
- Always-on link underline or a hover tooltip showing the URI.
- Detecting links in scrollback beyond the rows the frontend holds. Hover works on the viewport.
- Opening files outside the session workspace, or opening a directory.
- Column positioning in the editor. `CodeEditor` takes a line only.
- OSC 8 `id=` grouping. The snapshot carries the URI only.
- Changing how drag selection serializes wrapped rows.

## Decisions

### D1. Hover underline is a paint-time overlay, not a cell attribute

The frontend keeps `entry.linkHover = { spans, uri, kind }` where `spans` is a list of `{ row, startCol, endCol }`. `paintRow` underlines a cell when the SGR underline is set or the cell is inside a hover span of that row. Moving the pointer repaints only the rows of the old and new spans through the shared `repaintRows(entry, ys)` contract (D9).

Alternatives: (a) mutate `cell.underline` in the grid. Rejected: the next grid update overwrites it and the hover state leaks into selection text logic. (b) Draw a separate overlay canvas. Rejected: a second canvas costs memory per terminal for a one-pixel line.

### D2. OSC 8 run is the contiguous cells with the same URI on the row

`hyperlinkRun(cells, col)` walks left and right while `cells[i].hyperlink === uri`. A link that wraps keeps the hovered row only. The snapshot has no `id=`, so two links with the same URI that touch are one run. This is the common case for tools that emit one link per word.

Alternative: extend across wrapped rows. Rejected for OSC 8 to keep the first version small. Plain-URL detection already joins wrapped rows (D4), so the rule can be reused later.

### D3. Detected links need Ctrl; OSC 8 keeps the plain click

OSC 8 is an explicit author signal and has always opened on a plain click, so it stays. A detected URL is a guess over arbitrary output, and a plain click is how users select text and click TUIs. Ctrl+click matches the convention of VTE, kitty, iTerm2 and VS Code.

Click routing is one pure function, `clickRoute({ osc8Uri, ctrl, shift, candidate, altScreen })` with `candidate: { kind: "url" | "fileuri" | "path", cached: "hit" | "miss" | "unknown" } | null`, returning `{ route, consumed }` with `route` one of `open-osc8 | open-detected | defer-path | forward-to-app | none`. Precedence: OSC 8 first; then, only with Ctrl and without Shift, a detected candidate (`url`, `fileuri` or a `path` with `cached: "hit"` gives `open-detected`; a `path` with `cached: "unknown"` gives `defer-path`; a `path` with `cached: "miss"` is treated as no candidate); then forwarding to an alt-screen TUI. Shift is the bypass: Ctrl+Shift+click never opens a detected link and falls through to forwarding (`forward-to-app` in alt screen, else `none`). `cached` is read from the resolver cache at click time (`unknown` when absent or expired). A Ctrl+click on a URL, a file URI or a path already cached as a hit is consumed and never reaches the app. A Ctrl+click on a path candidate whose cache state is `unknown` is **deferred**: `clickRoute` returns `defer-path`, the click path resolves fresh, opens the file on a hit, and on a miss forwards the deferred press and release to an alternate-screen app with the original modifiers. The deferred forward is ordered: the click handler records a click token (`entry.clickSeq`, incremented by every `mousedown`); when the answer arrives it reads `entry.isAltScreen` **at that moment** (not at click time), and drops the forward when the entry is unregistered, is no longer in the alt screen, or a later `mousedown` has incremented the token. Press and release are sent back to back in the same tick. Path-shaped words (`and/or`, `@types/node`) and vim's Ctrl+click tag jump therefore keep working. The candidate is recomputed from the current grid at the clicked cell, and the click path calls the resolver fresh instead of trusting the hover cache; it opens when the file exists and does nothing otherwise.

Hover reacts to Ctrl press and release with the pointer at rest, because WebKitGTK fires no `mousemove` for a modifier change. A window `keydown`/`keyup` listener registered with `capture: true` checks `e.code` for `ControlLeft` or `ControlRight`. Capture is required: in leader raw mode the shortcut handler stops propagation of bare modifiers (`useKeyboardShortcuts.ts:81-84`), so a bubble listener would not see them. `e.ctrlKey` on the next `mousemove` also updates the state.

Alternative: plain click for detected links. Rejected: it breaks selection by click and drag-start on the first character of a path.

### D4. Detection runs on joined row text with a per-code-unit map

Rows are column-indexed after D5b, so `cells[i]` is screen column `i`. `chainText(grid, wrapped, row)` returns the logical line containing `row`, built from the chain of rows linked by `wrapped`, plus `map`, with **one entry per UTF-16 code unit** of the text: `map[k] = { row, col }`. A cell contributes its `ch` code units, all mapped to that cell's column. An empty continuation cell contributes no code units. A blank cell contributes one space. A surrogate pair such as the rocket emoji contributes two entries with the same column, so later columns stay aligned.

`detectLinks(text)` returns matches `{ start, end, kind: "url" | "path" | "fileuri", text }`:
- URL: `https?://` followed by characters other than whitespace, `<`, `>`, `"`, `'` and backtick. Trailing `.,;:!?` are trimmed, and so is an unbalanced closing `)`, `]` or `}`.
- File URI: `file://` with the same character class and trimming.
- Path: a run of the class `[A-Za-z0-9_./@+~%#()\[\]-]` (no spaces; balanced `[]` and `()` stay inside the run, so `app/[slug]/page.tsx:12` and `app/(g)/x.tsx` are whole) that starts with `/` or `./`, or contains a `/`, or is a bare name with an extension followed by a `:line` suffix (`main.rs:42`). An optional `:line` or `:line:col` suffix is split off only when digits. `~/` is not resolved, so it is not a candidate. Trailing `.,;:` and any unbalanced bracket, parenthesis or quote at either end of the run are trimmed before the suffix is read, so `src/foo.ts.`, `src/foo.ts,`, `(src/foo.ts)`, `'src/foo.ts'` and `Error in src/foo.ts: msg` all give `src/foo.ts`.
- Length: a run longer than 4096 characters is not a candidate. Overlap: URLs and file URIs are matched first. Any path candidate that starts inside a URL or file URI match is dropped, because every URL contains `/`.

Alternative: run detection in the backend. Rejected: the frontend holds the rows, the helper is easy to test, and a round trip per mouse move is wasteful.

The wrapped chain is limited to the rows the frontend holds. Programs that break lines with explicit newlines (Claude Code) leave `wrapped` false, so a long URL from them opens only the hovered row's fragment. This is documented in the spec and checked in the walk on a plain shell.

### D5. The backend flags wrapped rows

`GridSnapshot` gets `wrapped: Vec<bool>`, filled from `line.last_cell_was_wrapped()` in `grid_snapshot`. `GridRow` gets `wrapped: bool`, serialized as `wrapped` and skipped when false. The row hash includes the flag so a flag change re-sends the row. The frontend stores `entry.wrapped: boolean[]` next to `entry.grid`, updated in `applyUpdate`, and resized with the grid.

Alternatives: (a) a `wrapped` field on every `CellSnapshot`. Rejected: it multiplies payload and hashing by the column count. (b) Heuristic: row is wrapped when its last cell is non-blank. Rejected: a line that ends exactly at the last column is not wrapped.

### D5b. Rows are indexed by screen column (root cause fix)

`grid_snapshot` iterates `line.visible_cells()`, which skips the continuation cell after a double-width character (termwiz `vecstorage.rs` `skip_width`; the doc comment on `ImageRun` in `types.rs` says the same). So after a wide character the grid index drifts one behind the screen column. The mouse maps pixels to screen columns, so hover, click and detection would be shifted on every row with an emoji or CJK character before the link, and `paintRow`'s `x += 1` after a wide cell would skip a real cell.

The fix is in the snapshot: before pushing each cell, pad `row_cells` with empty continuation cells up to `cell.cell_index()`. The continuation cell has `ch = ""` and **copies the attributes of the wide cell that owns it** (colors, reverse, underline, `hyperlink`), so a link or a background does not break in the middle of an emoji. Hit-testing maps a continuation column to its owner through a pure `ownerCol(cells, col)` (the previous column), for both OSC 8 runs and detected links.

**Canvas span.** After this change `paintRow`, `paintCursor` and the glyph draw take a cell's width from the continuation, not from the emoji regex: a pure `cellSpan(cells, x)` returns 2 when `cells[x+1].ch === ""` and 1 otherwise. The sibling `terminal-text-attributes-cursor` has landed (72b838fb): `paintRow` builds `CellGeometry.span` from `isWideCell(cell.ch)` in three places (background loop, text loop, and the `x += 1` skips; `terminalService.ts:1757,1772`) and `paintCursor` calls `cursorPlan`. Each of them switches to `cellSpan(row, x)`. The glyph path needs its own change, because `FontAtlas.drawGlyph` (`fontAtlas.ts:125-127`) decides the span itself with `isWideCell`, allocates the atlas slot from it (`:156-172`) and keys the cache without it (`:129`, `${ch} ${fg} ${bold} ${italic}`). So: `drawGlyph(target, dx, dy, ch, fg, bold, italic, span)` takes the span from the caller and uses it for the copy width (`span * cellWidth`), for `rasterize` (slot allocation and the width the glyph is fitted into: `glyphFitScale(measured, span * cellWidth)`, centered, for a non-emoji `ch`; the emoji branch keeps its centered full square), and for the cache key (`... ${span}`), so one `ch` drawn with span 1 and span 2 never shares a slot. `isWideCell` stays only as the default when a caller passes no span. Pure exports `atlasKey(ch, fg, bold, italic, span)` and `slotWidthPx(span, cellWidth)` carry the unit tests. Without this CJK text would still rasterize in a one-cell slot scaled down, leave the next cell empty and paint a default-background band behind colored text. An empty `ch` (not a space) keeps copied text free of an extra blank after each wide character. Consumers that test `ch === " "` as a word boundary (`wordRangeAt`) must treat the empty continuation cell as part of the word; the plan lists that edit. A Red backend test asserts the target payload for `"✅ https://a.test"` (task 1.0).

Alternative: map columns in the frontend. Rejected: it leaves `paintRow` and the existing hit-test wrong and spreads the mapping over every consumer.

### D6. File paths resolve in the backend, only inside the session workspace

New async command `resolve_terminal_path(session_id, cwd_hint, token) -> Result<Option<ResolvedPath { path, rel, alias, line }>, String>` in `src-tauri/src/commands/terminal_links.rs`. `path` is the canonical absolute path, `rel` is that path relative to the canonical session base, and `alias` is the raw (non-canonical) session base joined with `rel`; the frontend uses all three to recognize an already open tab (D8). Flow:
1. Reject a token longer than 4096 characters up front. Take the database guard only to call `resolve_session_cwd`, then drop it. All file I/O runs after the guard is released, inside `spawn_blocking`. The command is `async fn resolve_terminal_path(...) -> Result<Option<ResolvedPath>, String>`, as Tauri 2 requires for an async command holding `State`. A missing file returns `Ok(None)`, which the frontend treats as a miss. `resolve_session_cwd` returns `Err(String)` for both "session not found" and database failures (`shared.rs:58-76`), and the command must not tell them apart by comparing messages: it calls `db.find_session(id)` itself under the guard (`Ok(None)` is an unknown session and becomes `Ok(None)`; `Err` is an internal failure and becomes `Err`), then `db.workspace_repo_path` when the session has no worktree (`None` is also a miss). Only a database failure returns `Err`. The frontend sends `entry.ownerSessionId`, never `entry.sessionId` (`sess::shell` makes `find_session` fail). This follows `openspec/specs/db-lock-discipline` and keeps hover I/O off the Tauri main thread.
2. Receive a plain path token. The frontend turned any `file://` URI into a path (D7).
3. Split an optional `:line[:col]` suffix from the right, only while the suffix is non-empty, all ASCII digits and parses as `u32`. A trailing `:` with nothing after it is not a suffix. A digit suffix that overflows `u32` (`foo.ts:99999999999`) is not a line and stays part of the name, so it resolves as a file with that exact name (normally a miss). Reject an empty name.
4. Reject any `..` component.
5. `cwd_hint` comes from the webview, which is not a trust boundary. Use it only when its canonical form starts with the canonical session base; otherwise ignore it. For a relative token try `cwd_hint` then the base, resolving each through `resolve_within_base(base, <hint>/<token>)`, so the result is always confined to the session base. An absolute token goes straight to `resolve_within_base`.
6. Return the canonical path, its `rel` and its `alias` only when `is_file()` is true.

Paths outside the workspace do not become links: the file tab calls `read_file_content`, which runs the same guard.

Alternatives: (a) allow outside paths through the OS handler. Rejected: untrusted output would reach an OS file handler. (b) An unconfined read command. Rejected: it widens the filesystem surface.

Frontend cache and in-flight map share the key `(sessionId, cwdHint, token)`:
- A hit lives 10 seconds. A miss lives 5 seconds. Both are re-checked after expiry.
- At 200 entries the oldest-inserted entry is evicted. There is no other eviction: a failed open is covered by the TTL and the fresh click check.
- An in-flight map dedupes: moving across cells of one token issues one `invoke`. The callback applies its answer only if the entry is still registered in `entries`, the pointer is still on that token and the grid text there still matches.
- The fresh answer from a click replaces the cached entry, so a miss there turns a stale hit into a miss. A failed read inside the editor does not notify the cache; the TTL and the fresh click check cover it.

### D7. One scheme allowlist, one opener

`parseAllowedUri(uri)` is pure. It parses with `new URL`, lowercases the scheme and applies the allowlist `http`, `https`, `mailto`, `file`. It returns the normalized `url.href` for web schemes, because the shell scope regex is case-sensitive and rejects `HTTP://`. For `file:` it accepts host `""` or `localhost`, runs `decodeURIComponent` inside a try, and treats a malformed escape as `blocked`. Everything else is `blocked`.

`openTerminalUri(uri, ctx, deps)` takes injected `deps` (`shellOpen`, `resolveFile`, `openFileTab`, `warn`) and `ctx.isFreeShell`; a `file` URI in a free shell calls `warn` and does nothing so it is unit-testable. `http`, `https` and `mailto` go to `deps.shellOpen`. `file` goes through the resolver and `deps.openFileTab`. Blocked URIs call `deps.warn("terminal link blocked: scheme <scheme>")`.

Alternative: widen the shell plugin scope instead. Rejected: it would allow the OS to open `file://` and `vscode://` from untrusted output.

### D8. Opening a file reuses the file tab and updates its line

A repeated Ctrl+click on the same file and the same line re-activates the tab but does not scroll again, because `gotoLine` did not change; this is documented, not fixed. **Tab identity.** A new helper `openFileTab({ resolved, sessionId, line })` (`resolved` is the `ResolvedPath`) first looks for an existing file tab with a pure `findFileTab(tabs, sessionId, resolved)`: a tab of type `file` whose `data.sessionId` equals the terminal's owner session and whose `data.path` equals `resolved.rel`, `resolved.path` or `resolved.alias`. A session maps to one base, so requiring the same `sessionId` keeps two worktrees with the same relative path apart. On a match the helper opens with that tab's own `id` and `data.path`, so the tab stays whatever spelling its opener used. With no match it builds the tab like the file browser does: id `file:<rel>`, `data.path = rel`, so a later open from the file browser matches by id. If a tab with that id already exists but did not match (it belongs to another session), the new tab gets the fallback id `file:<sessionId>:<rel>`, so the other session's tab is never re-activated or modified. **Unsaved edits across sessions.** Before any of this, `openFileTab` looks for a dirty `file` tab in every session's tab state whose `data.path` is `resolved.path` or `resolved.alias`, or `resolved.rel` when the tab's session resolves to the same base as the terminal's session (same `worktree_path`, or both without a worktree in one workspace; a relative path under another base is a different file). If it finds one it activates that tab, switching the active session to the tab's session when needed, and changes nothing else, so two editors never hold the same file. Non-dirty tabs of other sessions keep getting their own tab. `deepLinkRouter.handleOpenFile` keeps its own absolute-path id but also goes through the helper for the lookup. `openTabAction` changes in one place, for `file` tabs only: when a tab with the same id exists, the new `data.line` is a number and the tab is **not dirty**, it merges **only `line`** into the existing tab's `data`; `sessionId` and `path` are never touched. `CodeEditor` keys its unsaved-edit stash by `sessionId::filePath` (`CodeEditor.tsx:122`), so changing the tab's session would drop the edits. A dirty tab is only activated and keeps its line; the unsaved edits and the view stay as the user left them. `CodeEditor` already rebuilds when `gotoLine` changes (`src/components/editor/CodeEditor.tsx:201`). `deepLinkRouter.handleOpenFile` switches to the helper so there is one place.

The tab is stored under the active session (`openTabAction` reads `activeSessionIdAtom`). The tab's `data.sessionId` is the terminal's owner session, which is what `read_file_content` needs. When the terminal belongs to a session that is not the active one (split panes), the file still reads from the right base.

### D9. Repaint goes through the shared contract

The sibling change `terminal-text-attributes-cursor` has landed (72b838fb), so this change uses the real code. `src/components/terminal/repaintRows.ts` exports the pure `repaintRows(ys, rows, cursorY, painters)` (filters to range, `paintRow` per row, `paintOverlays(ys)` once, `paintCursor` only when the cursor row is among them). `terminalService.ts` wraps it as `repaintRows(entry, ys)` (`:1735`) next to `paintOverlays(entry, ys)` (`:1731`, today `paintSelectionRows`). A hover change calls `repaintRows(entry, spanRows(old ∪ new))`, so the selection and the cursor are redrawn and a link on the prompt row does not erase the caret. The hover underline goes through `cellPlan`: in `paintRow`'s text loop (`:1772-1782`), a cell inside a hover span with no underline of its own is planned as `{ ...cell, underline: true }`, so `underlinePlan("single", geometry)` draws it with the cell's `span` width and the glyph color. Every repaint path includes it because it lives in `paintRow`.

`applyUpdate` also refreshes the hover, never while `entry.isDragging`: when `scrollOffset` changes, or a touched row intersects the hover spans or their wrapped chain (a pure `hoverNeedsRefresh({ spans, chain, touchedRows, scrollChanged, isDragging })`, which returns false when `isDragging`), it recomputes the hover from `entry.lastPointer` (sync for OSC 8 and URLs, cache or async for paths) or clears it. Without this a streaming update or a wheel scroll leaves the underline on text that moved.

Hover is cleared when the pointer enters the container margin (`mouseToCell` returns null), on `mousedown`, when a drag starts, on `mouseleave` and on window `blur`. The margin, `mouseleave` and `blur` also clear `entry.lastPointer`, and `blur` forces its `ctrl` to false, so a lost Ctrl keyup cannot bring a hover back on the next update.

```mermaid
flowchart TD
  M[mousemove / Ctrl keydown-keyup] --> H{cell has OSC 8 URI?}
  H -- yes --> S1[span = contiguous same-URI run]
  H -- no --> C{Ctrl held?}
  C -- no --> X[clear hover]
  C -- yes --> D[rowSegments + detectLinks at cell]
  D -- URL --> S2[span from match offsets]
  D -- path candidate --> R{cache hit?}
  R -- no --> B[invoke resolve_terminal_path]
  B -- file in workspace --> S2
  B -- null --> X
  R -- yes, file --> S2
  S1 --> P[paint underline + pointer]
  S2 --> P
  K[click, no drag] --> O{OSC 8 or Ctrl+detected?}
  O --> A[parseAllowedUri]
  A -- http/https/mailto --> SH[shell.open]
  A -- file or path --> F[openFileTab at line]
  A -- other --> W[console.warn, no-op]
```

## Risks / Trade-offs

- [Ctrl+click on a detected link is swallowed in a mouse-reporting TUI] → Only a URL, a file URI or a cached path hit is consumed; an unresolved path candidate that misses is forwarded to the app, so vim's Ctrl+click tag jump works. Ctrl+Shift+click is the bypass: `clickRoute` takes `shift` and forwards the click.
- [Hover on a path calls the backend once per new token] → Cache plus in-flight dedupe per token, resolve only the token under the pointer, and run the command off the main thread without the database lock.
- [Snapshot change shifts every cell after a wide character] → Backend Red test pins the shape; `wordRangeAt`, `paintRow` and `rowText` are checked in the plan.
- [A cached hit goes stale when the file is deleted] → 10 second TTL and a fresh check on click.
- [A path candidate that looks like prose (`and/or`) triggers a backend lookup] → The lookup fails fast on a missing file and the miss is cached. No underline is drawn for a miss.
- [Detected link cut by the viewport edge] → Joined only within held rows; documented non-goal.
- [`wrapped` adds a field to every row payload] → Skipped when false, so most rows add no bytes.
- [Merging into an existing tab changes `openTabAction`] → Only `file` tabs, only `line`, and never a dirty tab. `findFileTab` matches the tab an opener created under any of its spellings (`rel`, canonical absolute, alias) within one session, so a file never gets two editors. Walk steps edit a file without saving (opened from the file browser and from a Ctrl+click) and check the edits survive.
- [A non-canonical absolute path through a symlinked base] → The `alias` (raw base joined with `rel`) covers the common case; a tab opened under another symlink spelling would still open a second tab. Accepted as a rare residual.
- [Hidden contract change: `file://` OSC 8 links now open in the app, not the OS] → The OS path never worked (shell scope). The spec text is corrected.
- [`tel:` links stop opening] → Intentional: not in the allowlist.

## Open Questions

None blocking. Reversible defaults chosen: outside-workspace paths are not links, `file://` opens in the app, the miss cache lasts 5 seconds.

## Revision 1: file tabs report their unsaved edits (2026-12-21)

The close checks found a typed, unsaved edit in a file tab moved to the clicked line (task 8.11, was 7.11). D8 relies on the tab's `dirty` flag, but nothing set it for file tabs: `CodeEditor` (`src/components/editor/CodeEditor.tsx`) has no dirty output, and `RightPanel.tsx` wires `setDirtyAction` only for spec tabs (`SpecContentWrapper`). Every file tab stayed `dirty: false`, so `openFileTab` and `openTabAction` treated an edited tab as clean, merged the new `line`, and the `gotoLine` change rebuilt the editor at line 30 (the stash kept the text, so only the line was wrong). `tab.list` showed `dirty: false` for the same reason.

Decision: `CodeEditor` gains `onDirtyChange(dirty)`. It keeps the content last read from disk or last written as a baseline, as a CodeMirror `Text`, in a ref keyed by `sessionId::filePath` like the stash, so a rebuild for a theme swap or a `gotoLine` change keeps it. An update listener compares the document with the baseline (`Text.eq`) on every document change and reports only transitions. A save sets the baseline to the document it wrote once the write succeeds, then reports the comparison with the current document, so typing during the write stays dirty. `RightPanel` renders file tabs through a small wrapper that forwards the report to `setDirtyAction`, the same path spec tabs use. The fix is at the source of the flag: `openFileTab`, `openTabAction`, `tab.list` and the tab bar marker all read it already.

Alternatives: (a) have `openFileTab` ask the mounted editor whether it holds edits. Rejected: a second source of truth next to the store flag, and the tab bar, `tab.list` and the close confirmation would still be wrong. (b) Compare the whole document as a string on each keystroke. Rejected for `Text.eq`, which stops at the first differing chunk and avoids building a string per change. (c) Mark dirty on any change and clean only on save. Rejected: undoing back to the saved text would keep the tab dirty.

Risk: a file tab with unsaved edits now follows the existing dirty-tab rules of spec tabs: the tab bar shows the unsaved dot instead of the close button, and the close action (Ctrl+W, `tab.close` without `discard`) refuses it until the user saves or undoes the edit. Before, closing it dropped the edit without a word. Recorded for the walk.
