# Implementation Plan: terminal-links

> Grounded in the codebase of branch `mufdidev/fri-678-terminal-capabilities` at commit 5c302e31, symbols verified 2026-12-09. Line numbers drift as sibling changes land (`terminal-links` lands before `terminal-clipboard-search`); re-anchor by symbol name.

## Builder coordination

Shared files with `terminal-clipboard-search` and other changes of the FRI-678 batch. The builders run one after the other on one branch.

- `src/components/terminal/terminalService.ts`: this change edits `Entry`, `applyUpdate`, `paintRow`, `wordRangeAt`, the container `mousemove` handler, `finishSelectionDrag`. `terminal-text-attributes-cursor` (FRI-684) has landed (72b838fb) and its builder moved `terminalService.ts` by about 36 lines. Use its real code, not a contract: the pure `repaintRows(ys, rows, cursorY, painters)` in `src/components/terminal/repaintRows.ts`, the wrapper `repaintRows(entry, ys)` (`terminalService.ts:1735`), `paintOverlays(entry, ys)` (`:1731`), `paintRow` (`:1743`, `CellGeometry.span` built from `isWideCell` at `:1757` and `:1772`, `cellPlan` at `:1782`), `paintCursor` (`:1894`, `cursorPlan`). Hover changes call `repaintRows(entry, ys)`; never call `paintRow` plus `paintSelection` by hand. `terminal-clipboard-search` later adds `paintFindMatches` inside `paintOverlays`. `terminal-clipboard-search` edits the same `Entry`, `mousedown`, `dblclick`, `paintAll` and `applyUpdate`. Keep each edit local, add new logic in new modules, and re-read the file before editing.
- `src-tauri/src/terminal/types.rs` (`GridRow`, `GridSnapshot`) and `src-tauri/src/terminal/session.rs` (`grid_snapshot`): this change adds `wrapped`. `terminal-clipboard-search` adds `viewport_top` to `GridUpdate` and a `search` method on the session. Both change the struct literals in `differ.rs`, `differ_image_tests.rs` and `differ_mouse_tracking_tests.rs`. Whoever lands second rebases those literals.
- `src-tauri/src/terminal/differ.rs`: this change adds `wrapped` to `hash_row`; `terminal-clipboard-search` adds `viewport_top` to `GridUpdate`.
- `src/lib/types.ts` (`GridRow`, `GridUpdate`) and `src-tauri/src/lib.rs` (the `generate_handler!` list, which starts at line 518): both changes add entries.

## Verified codebase facts (do not re-assume)

- `CellSnapshot { ch, fg, bg, bold, italic, underline: bool, reverse, hyperlink: Option<String> }` is at `src-tauri/src/terminal/types.rs:7-17`, built from `attrs.hyperlink().map(|h| h.uri().to_owned())` at `src-tauri/src/terminal/session.rs:923`. The snapshot carries the URI only, no `id=`.
- `GridSnapshot` is `types.rs:46-55`; `GridUpdate` is `types.rs:63-74`; `GridRow { index, cells, images }` is `types.rs:79-85`. `GridDiffer::compute_update` builds `GridRow` at `src-tauri/src/terminal/differ.rs:58` and hashes rows with `hash_row` at `differ.rs:108`.
- `GridSnapshot`/`GridRow` struct literals exist in `differ.rs:145`, `differ_image_tests.rs:22,77,88`, `differ_mouse_tracking_tests.rs:4`, and `session.rs:996`. All need the new field.
- `grid_snapshot` iterates `visible` lines (`session.rs:869-875`, loop at `:880`). Each `line` is a `termwiz` `Line`; `Line::last_cell_was_wrapped()` exists at `termwiz/src/surface/line/line.rs:1064` in the wezterm checkout (tag 20240203-110809-5046fc22).
- Anchors below that cite `terminalService.ts` lines predate 72b838fb (FRI-684) and are about 36 lines low; re-anchor by symbol. Current: `finishSelectionDrag` `:1161`, `mouseToCell` `:1390`, `paintOverlays` `:1731`, `repaintRows` `:1735`, `paintRow` `:1743`, `paintCursor` `:1894`.
- `FontAtlas.drawGlyph` computes `span = isWideCell(ch) ? 2 : 1` itself (`fontAtlas.ts:125-127`), allocates the slot from it in `rasterize` (`:156-172`), and keys the cache `${ch} ${fg} ${bold} ${italic}` without the span (`:129`). `paintRow` calls it at `terminalService.ts:1786` and `paintCursor` at `:1906`.
- File tab identity differs per opener: `FileBrowser.tsx:143` uses the relative `filePath` from `list_directory` (`files.rs:277-285`, `rel_path`), `ActivityDrawer.tsx:250,316` uses the action path as given, `deepLinkRouter.ts:435` uses the URL path. `Tab.data.sessionId` is the owner session; tabs are stored per active session (`rightPanel.ts:145`).
- `resolve_session_cwd` (`shared.rs:58-76`) returns `Err(String)` for "session not found" and "workspace not found" as well as DB failures; `Database::find_session` (`db/sessions.rs:47`) returns `Result<Option<Session>>` and `workspace_repo_path` returns `Result<Option<PathBuf>>`.
- `finishSelectionDrag` forwards a plain click only when `entry.isAltScreen` is true and never reads `shiftKey` for the left button; `reportsMouse(…, e.shiftKey)` applies only to the aux buttons in `mousedown`.
- `entry.grid` is the viewport only (`terminalService.ts:111` field `grid`; `reshapeGrid` in `applyUpdate`, `terminalService.ts:1602-1608`). Rows are padded to `entry.cols` cells (`normalizeRow`, `:1664`).
- **Wide characters: the snapshot does NOT emit a continuation cell.** `grid_snapshot` iterates `line.visible_cells()` (`session.rs:884`), which skips the cell after a double-width character (`termwiz/src/surface/line/vecstorage.rs:88-101`, `skip_width`); padding is added only at the end of the row (`session.rs:967`). The `ImageRun` doc comment says the same (`types.rs:86-87`). So the grid index drifts one behind the screen column after each wide character, while `mouseToCell` returns the screen column. The comment at `terminalService.ts:1724-1726` ("wezterm emits a blank placeholder") is wrong for this payload. The plan fixes it in the snapshot (D5b).
- A cell's `ch` can hold several UTF-16 code units (emoji surrogate pairs, combining clusters).
- Hover: container `mousemove` handler at `terminalService.ts:1097-1120`; hyperlink hover sets `entry.hoveredHyperlink` and `canvas.style.cursor` at `:1114-1119`. `hoveredHyperlink` field at `:125`, initial `null` at `:723`.
- Click: `finishSelectionDrag` at `terminalService.ts:1125-1167`; the plain-click branch (`isClick`, `:1128-1145`) opens `entry.grid[row][col].hyperlink` with `openShell` (imported at `:17`) and otherwise forwards a press+release to an alt-screen TUI.
- `mousedown` starts selection bookkeeping on every left press, including `e.ctrlKey` presses (`terminalService.ts:1066-1095`). `mouseToCell` returns `null` outside the canvas (`:1354-1362`).
- `paintRow` underlines only when `cell.underline` is set (`terminalService.ts:1714-1722`). `paintAll` calls `paintRow` per row, then `paintSelection`, then `paintCursor` (`:1674-1680`).
- Entries: `Entry.sessionId` is the terminal key (`sess` or `sess::shell`), `ownerSessionId` is the owning session, or `"free"` (`FREE_SHELL_OWNER`) for free shell panes (`terminalService.ts:79-86`, `:458`; `src/lib/shellPane.ts:11`).
- The session working directory the agent last reported is `cwdMapAtom` in `src/stores/workspace.ts:181`, set by the `cwd:changed` listener at `src/stores/hooks.ts:404-409`.
- The shell plugin `open` scope default is `^((mailto:\w+)|(tel:\w+)|(https?://\w+)).+` (`tauri-plugin-shell-2.3.5/src/lib.rs:152`). `src-tauri/capabilities/default.json` grants `shell:allow-open` with no scope override, and `tauri.conf.json` has no `plugins.shell` entry.
- File tab shape: `{ id: "file:<path>", type: "file", label, data: { path, sessionId, line } }` (`<path>` is relative for the file browser, as given for the activity drawer and the deep link: `src/lib/deepLinkRouter.ts:434-436`). `RightPanel.tsx:476-481` reads `data.path`, `data.sessionId`, `data.line` and renders `CodeEditor` with `gotoLine`. `CodeEditor` rebuilds its view when `gotoLine` changes (`src/components/editor/CodeEditor.tsx:201`) and only scrolls to a line inside the document (`:163`).
- `openTabAction` (`src/stores/rightPanel.ts:142-170`): for an existing tab id it only re-activates it (`:166-169`); it stores tabs under `activeSessionIdAtom`.
- `fs_guard::resolve_within_base(base, rel)` rejects `..`, accepts absolute paths only inside the canonical base, and walks to the nearest existing ancestor (`src-tauri/src/fs_guard.rs:34-52`). `read_file_content` uses it (`src-tauri/src/commands/files.rs:371-379`), so an outside path cannot open in the editor.
- `resolve_session_cwd(db, session_id)` returns the worktree path or the workspace repo path (`src-tauri/src/commands/shared.rs:58-76`). `commands/mod.rs` declares one module per file and `pub use`s it. Commands are registered in `src-tauri/src/lib.rs` (see `commands::list_directory` at `:677`).
- `db-lock-discipline` (`openspec/specs/db-lock-discipline/spec.md`) forbids holding the `Mutex<Database>` guard across filesystem I/O. A sync `#[tauri::command]` runs on the main thread in Tauri 2.
- `useKeyboardShortcuts.ts:81-84`: in leader raw mode a capture-phase handler stops propagation of bare modifier keys (`BARE_MODIFIER_CODES`), so a bubble-phase window listener does not see them.
- `mouseToCell` returns `null` over the container margin (`terminalService.ts:1354-1362`), and the container `mousemove` handler returns early on null and while `isDragging` (`:1097-1112`).
- The shell scope regex is case-sensitive (`tauri-plugin-shell-2.3.5/src/lib.rs:152`), so `HTTP://x` fails `shell.open` unless normalized.
- `url = "2"` is a direct dependency (`src-tauri/Cargo.toml:48`); `tempfile = "3"` is available for tests (`Cargo.toml:164`).
- `pnpm test` runs `vitest run` in a node environment (`package.json:17`). Pure terminal helpers sit next to a `*.test.ts` file (for example `mouseButtons.ts` and `mouseButtons.test.ts`).

## Execution order

1. Backend column-indexed rows (D5b) and `wrapped` flag: `types.rs`, `session.rs`, `differ.rs`, test literals. Red tests first.
2. Backend `resolve_terminal_path` command in a new file, with Rust unit tests.
3. Frontend pure helpers: `linkUri.ts`, `linkDetect.ts`, `linkHover.ts`, `linkClick.ts` (`clickRoute`, `openTerminalUri`), `linkResolveCache.ts`. Red tests first.
4. `openTabAction` merge of `data.line` and `openFileTab` helper; switch the deep link to it.
5. `terminalService.ts` wiring: `wrapped` storage, hover state and refresh, Ctrl re-evaluation, click routing, `wordRangeAt`, repaint through the shared contract.
6. Spec text and manual walk.

## Plan

### Backend: column-indexed rows and wrapped flag
- `session.rs` `grid_snapshot`: before pushing each cell, while `row_cells.len() < cell.cell_index()` push a continuation cell that is a clone of the owner cell's snapshot with `ch = String::new()` (colors, reverse, underline, `hyperlink` copied). Correct the `ImageRun` doc comment in `types.rs` (lines 86-87), which says the row's cells skip continuation cells. The existing end-of-row padding stays. Add a pinned test for the real payload of `"✅ https://a.test"` before changing it.
- `types.rs`: add `wrapped: Vec<bool>` to `GridSnapshot` and `wrapped: bool` to `GridRow` with `#[serde(skip_serializing_if = "std::ops::Not::not")]`. TS side reads `wrapped?: boolean`.
- `session.rs` `grid_snapshot`: push `line.last_cell_was_wrapped()` per visible line into a `wrapped` vec, assign it in the returned `GridSnapshot`.
- `differ.rs`: `compute_update` passes `snapshot.wrapped.get(index)` into `hash_row` and the `GridRow`. `hash_row` hashes the flag.
- Fix every literal listed in the verified facts.

### Backend: path resolver
- New `src-tauri/src/commands/terminal_links.rs`, declared and re-exported in `commands/mod.rs`, registered in the `generate_handler!` list in `lib.rs`.
- Pure `resolve_terminal_path_in(base: &Path, cwd_hint: Option<&Path>, token: &str) -> Option<ResolvedPath>`. Rejects a token over 4096 characters. Splits `:line[:col]` from the right only while the suffix is non-empty, all ASCII digits and fits `u32` (a trailing `:` is not a suffix; `foo.ts:99999999999` keeps the digits in the name), rejects empty names and `..` components. `cwd_hint` is used only when its canonical form starts with the canonical `base`; each attempt resolves `base`-confined through `resolve_within_base`; requires `is_file()`.
- `#[tauri::command] pub async fn resolve_terminal_path(session_id, cwd_hint, token, db) -> Result<Option<ResolvedPath>, String>`. Under the db guard it calls `db.find_session(&session_id)` directly (not `resolve_session_cwd`, which cannot tell an unknown session from a DB failure without matching message strings): `Ok(None)` is a miss, `Err` is an internal failure. For a session without a worktree it then calls `workspace_repo_path` (`None` is a miss). It drops the guard and runs the pure function in `tokio::task::spawn_blocking`. `ResolvedPath { path: String, rel: String, alias: String, line: Option<u32> }` derives `Serialize`; `rel` is relative to the canonical base, `alias` is the raw base joined with `rel`.
- Unit tests use `tempfile::tempdir()`; the symlink test is `#[cfg(unix)]`.

### Frontend: pure helpers (all in `src/components/terminal/`)
- `linkUri.ts`: `parseAllowedUri(uri) -> { kind: "web", uri: <normalized href> } | { kind: "file", path } | { kind: "blocked", scheme }`. Uses `new URL`; lowercases the scheme; for `file:` accepts host `""` or `localhost` and decodes the pathname inside a try (malformed `%` becomes `blocked`).
- `linkDetect.ts`: `rowChain(wrapped, row, rows)` returns the first and last row of the wrapped chain. `chainText(grid, first, last)` returns `{ text, map }` with one `map` entry per UTF-16 code unit (`{ row, col }`); empty continuation cells add none. `detectLinks(text)` returns `{ start, end, kind: "url" | "fileuri" | "path", text }[]`, URLs first, dropping path candidates that start inside a URL, with the char class and trimming from design D4. `linkAtCell(...)` returns the match covering a cell with its spans per row. `splitPathSuffix(token)` returns `{ name, line, col }`.
- `linkHover.ts`: `hyperlinkRun(cells, col)` returns `{ startCol, endCol }`. `cellInSpans(spans, row, col)` is the paint predicate. `spanRows(spans)` returns the rows to repaint when the hover changes.
- `linkClick.ts`: `clickRoute({ osc8Uri, ctrl, shift, candidate, altScreen }) -> { route, consumed }` with `candidate: { kind: "url" | "fileuri" | "path", cached: "hit" | "miss" | "unknown" } | null` and `route: "open-osc8" | "open-detected" | "defer-path" | "forward-to-app" | "none"` (rules in design D3), and `openTerminalUri(uri, ctx, deps)` with injected `shellOpen`, `resolveFile`, `openFileTab`, `warn`. `shouldForwardDeferred({ stillRegistered, isAltScreenNow, clickSeqAtClick, clickSeqNow })` is the pure guard for the deferred forward.
- `linkResolveCache.ts`: bounded cache with hit TTL 10 s, miss TTL 5 s, oldest-inserted eviction at 200, an in-flight map keyed the same, and an injectable clock.
- `cellSpan.ts`: `cellSpan(cells, x) -> 1 | 2` from the continuation cell, and `ownerCol(cells, col)`. In `terminalService.ts`, `paintRow` (background loop, text loop, both `x += 1` skips) and `paintCursor` use `cellSpan(row, x)` instead of `isWideCell(cell.ch)`, feeding `CellGeometry.span` and `cursorPlan`.
- `fontAtlas.ts`: `drawGlyph(target, dx, dy, ch, fg, bold, italic, span)` takes the span from the caller (default `isWideCell(ch) ? 2 : 1` only for callers that pass none), uses `slotWidthPx(span, cellWidth)` for the copy width, passes `span` into `rasterize` for slot allocation and for `glyphFitScale(measured, span * cellWidth)` (a non-emoji `ch` with span 2 is fitted and centered in two cells; the emoji branch is unchanged), and the cache key becomes `atlasKey(ch, fg, bold, italic, span)`. Both are exported pure functions. Both `drawGlyph` callers in `terminalService.ts` pass the span.
- `linkHover.ts` also exports `hoverAfter(event) -> { hover: "keep" | "clear", clearPointer: boolean, forceCtrlFalse: boolean }` so the exit paths (margin, `mousedown`, drag start, `mouseleave`, `blur`) are tested without a DOM, and `hoverNeedsRefresh({ spans, chain, touchedRows, scrollChanged, isDragging })` and `resolveHover({ cell, ctrl, osc8, detected, cacheState })` returning spans or none, so the Missing, Outside and Directory hover scenarios are testable with a fake resolver answer.
- Tests sit beside each file.

### Frontend: wiring in `terminalService.ts`
- `Entry` gets `wrapped: boolean[]`, `linkHover: LinkHover | null`, `lastPointer: { cell: CellCoord; ctrl: boolean } | null`. Initialize next to `hoveredHyperlink` (`:723`). Update `wrapped` in `applyUpdate` and resize it with the grid.
- `wordRangeAt`: treat an empty-`ch` continuation cell as part of the word (only a space or a missing cell ends it). Check `rowText` and `serializeSelection` give no extra blank (empty `ch` adds nothing).
- A function `updateLinkHover(entry, cell, ctrl)` replaces the hyperlink block in the `mousemove` handler. It computes an OSC 8 span first, then a detected span when Ctrl is held. For a path candidate it reads the resolver cache, and requests it asynchronously on a miss, then re-runs `updateLinkHover` for the current pointer when the answer returns and the pointer is still on that token. It sets `canvas.style.cursor` and repaints `spanRows` of the old and new hover.
- A module-level window `keydown`/`keyup` listener registered with `{ capture: true }`, next to the listeners at `:205-215`, calls `updateLinkHover` for the entry that holds `lastPointer` when `e.code` is `ControlLeft` or `ControlRight`. A window `blur`, container `mouseleave`, `mousedown`, drag start and `mouseToCell === null` clear the hover; the margin, `mouseleave` and `blur` also clear `lastPointer`, and `blur` sets its `ctrl` to false.
- `applyUpdate` (skipped while `entry.isDragging`): when `scrollOffset` changed or a touched row intersects the hover spans or their wrapped chain, recompute the hover from `lastPointer` or clear it.
- `paintRow` text loop: when `cellInSpans(entry.linkHover?.spans, y, x)` and the cell has no underline of its own, plan it as `cellPlan({ ...cell, underline: true }, geometry, theme)` so the hover underline uses the cell's `span` width. Hover changes repaint `spanRows` of the old and new spans through `repaintRows(entry, ys)` so selection and cursor are redrawn.
- `finishSelectionDrag` click branch: call `clickRoute` with `shift: e.shiftKey` and the candidate recomputed from the current grid at the clicked cell, with `cached` read from the resolver cache. `open-osc8` goes through `openTerminalUri`; `open-detected` for a URL or file URI goes through `openTerminalUri`, and for a cached path hit calls the resolver fresh (not the cache) and `openFileTab`, checking the entry is still in `entries` when it answers; a consumed click never reaches the alt-screen forwarding. `mousedown` increments `entry.clickSeq`; the `defer-path` answer calls `shouldForwardDeferred` with `entry.isAltScreen` read at answer time and forwards press and release only when it is true.
- `openTerminalUri(uri, entry)` implements D7: `parseAllowedUri`, `shell.open` for web, the resolver plus `openFileTab` for file, warn for blocked. Replace the direct `openShell(hyperlink)` call at `:1135`.
- Free shell panes (`ownerSessionId === FREE_SHELL_OWNER`) skip path detection and the resolver; `openTerminalUri` gets `isFreeShell` and warns without resolving for `file:` URIs. Resolver calls send `entry.ownerSessionId`, never `entry.sessionId`.
- Hit-testing, `hyperlinkRun` and `linkAtCell` map a continuation column to its owner with `ownerCol`.
- `clickRoute` returns `defer-path` for a path candidate whose cache state is `unknown`: the click path resolves fresh, opens on a hit, and on a miss calls `sendMouseButton` press and release at the clicked cell with the original modifiers when `shouldForwardDeferred` allows. URLs, file URIs and cached hits are consumed.

### Frontend: opening a file
- New `src/lib/openFileTab.ts` exporting the pure `findFileTab(tabs, sessionId, resolved)` (a `file` tab whose `data.sessionId` equals `sessionId` and whose `data.path` is `resolved.rel`, `resolved.path` or `resolved.alias`) and `openFileTab({ resolved, sessionId, line })`. The helper reads the active session's tabs from `tabStateMapAtom`; with a match it sets `openTabAction` using that tab's own `id` and `data.path`; without one it builds `{ id: "file:<rel>", data: { path: rel, sessionId, line } }`, the file browser's identity. `deepLinkRouter.handleOpenFile` keeps its absolute-path id but uses `findFileTab` for the lookup (a deep link for a file already open under another spelling re-uses that tab).
- `openTabAction`: in the `existingById` branch, when `partial.type === "file"`, `typeof partial.data?.line === "number"` and the existing tab is not `dirty`, return the tab list with only `data.line` replaced. `sessionId` and `path` stay. A dirty tab is only activated.

### Spec and docs
- No doc file lists terminal link behavior. The delta spec carries it. No shortcut changes.

## Per-phase risk

- [Adding a struct field breaks many literals] → List above; `cargo test` compiles them all. Land the field with `#[derive(Default)]` helpers only if a literal count grows.
- [Ctrl keydown listener leaks across entries or is swallowed] → One module-level capture listener keyed on `e.code`, acts only on the entry whose `lastPointer` is set; clear `lastPointer` on `mouseleave`.
- [Async resolver answer arrives after the pointer moved] → Compare the token and cell stored with the request before applying.
- [Merging a line into a tab whose editor has unsaved edits] → Only `line`, never a dirty tab, never `sessionId`; Red test 5.1 and a walk step.
- [Two tabs and two editors over one file, because openers spell the path differently] → `findFileTab` matches `rel`, canonical absolute and alias within one session before opening; Red tests in `openFileTab.test.ts`.
- [CJK glyph still drawn narrow or a wrong cached glyph reused] → `drawGlyph` takes the span, the cache key carries it; pure `atlasKey` and `slotWidthPx` tests plus walk 7.10.
- [CJK or emoji drawn narrow or with background gaps] → `cellSpan` from the continuation cell is the width source; Red test and walk row with CJK.
- [A path answer arrives for a closed session] → Check `entries.get(key) === entry` before applying.
- [Ctrl+click while a selection exists] → `mousedown` already replaces the selection; the click branch clears `entry.selection` before opening.
- [`mailto:` through `shell.open` fails the scope regex for `mailto:` with no word character] → Treated as a failure: catch and `console.error`, as the current code does.

## Verification

- `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && rtk proxy cargo fmt --check`
- `npx tsc --noEmit`
- `pnpm test`
- Manual walk (build with `pnpm tauri build --bundles deb` or `pnpm tauri dev`): see the walk group in `tasks.md`.
