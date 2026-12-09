# Implementation Plan: terminal-text-attributes-cursor

> Grounded in the worktree at commit 5c302e31, symbols verified 2026-12-09. Behaviour of the snapshot build, the differ and the cursor paint verified by reading the code.

## Verified codebase facts (do not re-assume)

- `CellSnapshot` is `{ch, fg, bg, bold, italic, underline: bool, reverse, hyperlink}` with `Default` and no `rename_all` (snake_case on the wire): `src-tauri/src/terminal/types.rs:7-30`. It derives `Eq`, so new fields must be `Eq` (no floats).
- `CursorSnapshot` is `Copy + Eq` with NO `Default`, `{x, y, visible}`: `types.rs:33-38`. The new `CursorStyle` enum must not be named `CursorShape`: `termwiz::surface::CursorShape` is the type `session.rs` maps from. It is built in one production site, `session.rs:981-985`, and in three test sites: `differ.rs:148`, `differ_image_tests.rs:25`, `differ_mouse_tracking_tests.rs:7`.
- The cell snapshot is built at `session.rs:911-924` from `attrs = cell.attrs()`. `bold` is `attrs.intensity() == Bold` (`:919`), so Half intensity (dim) is lost. `underline` is `attrs.underline() != Underline::None` (`:921`). `attrs.underline_color()` is already read for placeholders at `:908`.
- termwiz `Underline` has `None, Single, Double, Curly, Dotted, Dashed`: `termwiz/src/cell.rs:203-216` in the wezterm checkout. `CellAttributes` exposes `strikethrough()`, `invisible()`, `intensity()` (`Half` = dim), `underline_color()`, `blink()`; verify the exact accessor names with `rust-analyzer` before use.
- `color_to_rgba(color, &palette)` resolves `ColorAttribute` to RGBA: `session.rs:1123-1134`. Reuse it for `underline_color`; `Default` gives `None`.
- `TerminalSession.palette` is a snapshot taken at construction: `session.rs:144-148`, set at `:228`. This change does not touch it (FRI-680 does).
- `cursor_pos()` returns `shape: CursorShape` (`Default, BlinkingBlock, SteadyBlock, BlinkingUnderline, SteadyUnderline, BlinkingBar, SteadyBar`): wezterm `term/src/terminalstate/mod.rs:940-952`, enum at `termwiz/src/surface/mod.rs:50-58`. `session.rs:981` currently reads only x, y, visibility.
- The differ hashes a row with `CellSnapshot::hash` (`differ.rs:127-137`, a manual impl listing fields) via `hash_row` (`:103`). A new field left out of that impl never re-emits. The cursor compare is `last_cursor != Some(&snapshot.cursor)` (`:66`), which covers new `CursorSnapshot` fields automatically.
- `GridRow.cells` serializes `CellSnapshot` directly (`types.rs:84-90`); `GridUpdate` is `camelCase` but cells are not.
- Placeholder cells: `session.rs:900-910` pushes a `PlaceholderCell` with `underline: attrs.underline_color()`; `kitty_placeholder.rs:388` merges runs on equal `underline`. Do not change `kitty_placeholder.rs`.
- TS `CellSnapshot` is at `src/lib/types.ts:123-133` and `CursorSnapshot` at `:135-139`. `emptyCell()` is at `terminalService.ts:1565`. `Entry.cursor` is typed inline as `{ x; y; visible }` at `terminalService.ts:106`, not as `CursorSnapshot`; it must change to `CursorSnapshot` to read `shape` and `blink`. Test fixtures that build cursor literals sit near `src/components/terminal/gatedSpawn.test.ts:47` and `gatedSpawnReview.test.ts:46`; they keep compiling because `shape` and `blink` are optional in TS.
- Intensity is one 2-bit field in termwiz (`termwiz/src/cell.rs:268`), so bold and dim exclude each other: `ESC[1;2m` leaves dim only.
- `sendFocus` (`terminalService.ts:932`) is the single focus seam: `reportUnfocused` reaches it from `:306`, `:347`, `:387`, `:862`, `:949`, and the textarea listeners from `:1052-1060`. The code says textarea `blur` is not reliable under WebKitGTK (`:944-945`).
- `dropShellEntry` (`terminalService.ts:831-840`) and `destroy` (`:813`) both call `disposeResources` (`src/components/terminal/entryLifecycle.ts`, whose `DisposeTarget` has `images` and `animations`).
- The atlas keys glyphs by color and empties whole when full: `fontAtlas.ts:129`, `:164`, `:179`. `rgbaToCss` prints alpha 128 as `0.502` (`theme.ts`, last function). The default foreground is the mutable string `TERM_THEME.foreground`.
- Underline baseline is `round(0.78 * cellHeight)` (`fontAtlas.ts:67`), so a 17 px cell leaves about 3 px under the baseline.
- `applyUpdate` repaints rows, then `paintSelection`, then `paintCursor`; `repaintImageRows` repeats it (`terminalService.ts:1786-1802`).
- `paintRow` is `terminalService.ts:1682`: it clears the row, paints backgrounds, then glyphs via `atlas.drawGlyph(ctx, dx, dy, ch, fg, bold, italic)` and one underline `fillRect` at `baseline + 1` with thickness `max(1, floor(cellHeight/16))` in the foreground color. A wide cell skips the next column (`span === 2`).
- `paintCursor` is `terminalService.ts:1819-1845`: always a solid block in `TERM_THEME.cursor` plus the glyph in `cursorAccent`; no shape, no blink, no focus check. It is called from `applyUpdate` (`:1797` region), `paintAll` and `repaintImageRows` (`:1786-1802`).
- `applyUpdate` repaints the previous and new cursor rows when x, y or visible change: `terminalService.ts:1646-1652`. It must also do so when shape or blink change.
- Input focus: `hasInputFocus(entry)` at `terminalService.ts:926`; textarea `focus` and `blur` listeners at `:1052-1060`. The entry is torn down in `destroy` (`:813`).
- `rgbaToCss` (`src/components/terminal/theme.ts`, bottom) builds `rgba()` strings with alpha; the atlas keys glyphs by color string.
- Test seams: Rust tests use `session(cols, rows)` and `advance_bytes` (`session.rs:1192`, `:1223`); the differ has tests at `differ.rs:~160` and `differ_image_tests.rs`. Vitest runs in node, so test pure modules only (pattern: `src/components/terminal/imageLayers.test.ts`).
- No `matchMedia` use exists in `src` yet; read `prefers-reduced-motion` through a small function injected into the pure helper.

## Execution order

1. Rust types and snapshot (`types.rs`, `session.rs`).
2. Differ hash and cursor tests (`differ.rs`).
3. TS types and `emptyCell` (`src/lib/types.ts`, `terminalService.ts`).
4. Pure helper `src/components/terminal/textDecorations.ts` (+ test) and `cursorBlink.ts` (+ test).
5. `repaintRows` and `paintOverlays` contract, then `paintRow` and `paintCursor` wiring, blink scheduler, `applyUpdate` repaint condition.
6. Manual walk.

## Per-section plan

### 1. Snapshot (Rust)
- `types.rs`: add `UnderlineStyle` enum (`Double, Curly, Dotted, Dashed`, `#[serde(rename_all = "lowercase")]`, derives `Debug, Clone, Copy, PartialEq, Eq, Hash`) and `CursorStyle` enum (`Block, Underline, Bar`, lowercase, derives `Debug, Clone, Copy, PartialEq, Eq`). Add to `CellSnapshot`: `dim`, `strike`, `hidden` with `#[serde(skip_serializing_if = "is_false")]` (one shared helper `fn is_false(b: &bool) -> bool`), `underline_style: Option<UnderlineStyle>` and `underline_color: Option<[u8; 4]>` with `skip_serializing_if = "Option::is_none"`. Update `Default`. Add `shape: CursorStyle` and `blink` to `CursorSnapshot`; both serialize always (one cursor per update).
- `session.rs:911`: fill the new fields from `attrs`. `dim` = `intensity() == Half`. When `parsed.is_some()` (placeholder) set `underline_color`, `underline_style`, `strike`, `dim`, `hidden` to defaults and `underline` to false. Otherwise `underline_color` = `color_to_rgba(attrs.underline_color(), palette)`. Dim is `intensity() == Half`, bold stays `== Bold`. Map `Underline::Single` to no style, others to the enum. Map `termwiz::surface::CursorShape` (qualified path) at `:981` to `CursorStyle` plus blink (`Default` and `Steady*` to steady).
- Reuse `color_to_rgba`; do not add a second palette path.
- Risk: struct literals in tests. `CellSnapshot` literals use `..Default::default()`; the four `CursorSnapshot` literals (`session.rs:981`, `differ.rs:148`, `differ_image_tests.rs:25`, `differ_mouse_tracking_tests.rs:7`) are edited by hand because it has no `Default`.

### 2. Differ
- `differ.rs:127`: hash the five new fields. No change to the cursor compare.

### 3. TS types
- `types.ts`: optional `dim?`, `strike?`, `hidden?`, `underline_style?`, `underline_color?`; `CursorSnapshot` adds optional `shape?: "block" | "underline" | "bar"` and `blink?: boolean` (undefined reads as steady block), so fixtures and older payloads compile and render. Change `Entry.cursor` (`terminalService.ts:106`) to `CursorSnapshot`. No literal at `:712` or in `emptyCell` needs an edit.

### 4. Pure helpers
- `textDecorations.ts`: `cellPlan(cell, geometry, theme)` with the exact signature in design D6 (`theme = { fg, bg }` strings, returns `drawGlyph`, `glyphColor`, `alpha`, `underline`, `underlineColor`, `strike`; resolves reverse itself with `rgbaToCss` and the theme fallbacks), `underlinePlan(style, geometry)` returning segments or a polyline, `strikePlan(geometry)`, `cursorPlan(shape, cell, col, row, metrics)` returning the rectangle and whether to draw the inverted glyph (false for a hidden cell). Free height, block start, amplitude and dot and dash periods are in design D6.
- `cursorBlink.ts`: `createCursorBlink(deps)` with the API in design D4 (`reconcile`, `activity`, `stop`, `dispose`, `visible`; `BLINK_MS = 530`; no `Date.now()`, the interval is the clock).
- `repaintRows.ts`: the pure `repaintRows(ys, rows, cursorY, painters)` and `selectionRowExtent(selection, delta, rows)` of design D7, with their vitest.

### 5. Canvas wiring
- `repaintRows(entry, ys)` in `terminalService.ts` wraps the pure helper with the real painters (`paintRow`, `paintOverlays`, `paintCursor`). Replace the inline sequences in `applyUpdate` and `repaintImageRows` with it. `paintAll` keeps its full loop and calls `paintOverlays` for all rows and `paintCursor`. `paintOverlays(entry, ys)` calls `paintSelectionRows(entry, ys)` today; every overlay takes `ys`. The blink tick (`repaint` dep) calls `repaintRows(entry, [entry.cursor.y])`.
- `paintRow`: take the plan from `cellPlan(cell, geometry, { fg: TERM_THEME.foreground, bg: TERM_THEME.background })`; set `ctx.globalAlpha` to `plan.alpha` around glyph, strike and underline, then restore it to 1; skip glyph when `!plan.drawGlyph`; draw the underline and strike from the plan. Background painting stays as is.
- `paintCursor`: draw by `cursorPlan`; skip drawing while `!entry.cursorBlink.visible()`; draw the inverted glyph only when the plan says so.
- `Entry.cursorBlink` is the scheduler (the name differs from the boolean `entry.cursor.blink`). `shouldRun` is `hasInputFocus(entry) && entryOnScreen(entry) && entry.cursor.visible && !reducedMotion?.matches`.
- `reconcileBlink(entry)` = `entry.cursorBlink.reconcile(entry.cursor.blink === true)`; call it from `sendFocus`, `focusCanvas` (`:1484`), the tails of `showTerminal`, `showInPane`, `showShellInPane`, `showShell` and the spawn path, `hideEntry` (after `display = "none"`), `setRegionVisible` (both values), `hideAll`, the end of `applyUpdate`, and the window `focus` and `blur` listeners (`:203-215`). Re-verify each function's line anchor at build time. `applyUpdate` calls `entry.cursorBlink.activity()` when x, y, visible, shape or blink changed, BEFORE `repaintRows(entry, touchedRows)`, then `reconcileBlink(entry)` AFTER it. When `scrollOffset` changes or `syncSelectionToContent` moves the selection, it adds `selectionRowExtent(old)` and `selectionRowExtent(new)` to `touchedRows` first (design D7).
- `disposeResources` (`entryLifecycle.ts`): `DisposeTarget` gains `cursorBlink: { dispose(): void }`; update the fixture and add a case in `entryLifecycle.test.ts` (around `:56-68`) proving `dispose` clears the blink timer with no repaint.
- Reduced motion: one module-level `window.matchMedia("(prefers-reduced-motion: reduce)")` created at module load behind the `typeof window` guard (`:203-215`), one `change` listener that calls `reconcileBlink` on every entry. No per-entry listener.
- `applyUpdate`: extend the cursor-changed repaint condition (`:1646-1652`) with shape and blink; its selection tint now goes through `paintOverlays` on the touched rows (declared behavior change, design D7).

## Per-phase risk

| Phase | Risk | Mitigation |
|---|---|---|
| 1 | `attrs` accessor names differ from the assumed ones | Compile error lists them; check with rust-analyzer first |
| 1 | Placeholder cells leak the id | Rust test with a placeholder cell asserts no `underline_color` |
| 2 | A field missed in the manual hash impl | Differ tests per field |
| 5 | Blink timer leaks, repaints a pane that lost focus without `blur`, or never resumes after a re-show | `reconcileBlink` from every focus and show path; per-tick `shouldRun` guard (`hasInputFocus`, `entryOnScreen` at `terminalService.ts:1752`, `cursor.visible`); `dispose` in `disposeResources` |
| 5 | A blink tick erases link hover or search highlights | `repaintRows` contract below |
| 5 | Cursor left invisible after stop | `stop()` forces the visible phase and repaints; vitest covers it |
| 5 | Curly or dotted look wrong | Manual walk row; pure plan tests bound the geometry |

## Builder coordination

Files this change shares with other changes of the batch (FRI-681 links, FRI-682 notifications and progress, FRI-683 kitty keyboard, FRI-685 OSC 52, triple-click and search, FRI-680 capabilities, title and palette). Rebase on the merged previous change before starting; touch only the hunks listed.

| File | This change touches | Other changes likely touch |
|---|---|---|
| `src-tauri/src/terminal/session.rs` | cell snapshot build (`:911-924`), cursor build (`:981`), new tests | FRI-680 (palette source in `grid_snapshot`), FRI-681 (hyperlink fields), FRI-682 (alert handler, progress), FRI-683 (key input) |
| `src-tauri/src/terminal/types.rs` | `CellSnapshot`, `CursorSnapshot`, two enums | FRI-681 (cell link fields), FRI-682 (progress in `GridUpdate`) |
| `src-tauri/src/terminal/differ.rs` | `Hash for CellSnapshot` | FRI-681 |
| `src/components/terminal/terminalService.ts` | `repaintRows` and `paintOverlays` (shared repaint contract below), `paintRow`, `paintCursor`, `applyUpdate` cursor condition, `sendFocus` | FRI-681 (link underline in `paintRow`, click), FRI-683 (key handler), FRI-685 (mouse selection, search paint), FRI-680 (restyle, title) |
| `src/lib/types.ts` | `CellSnapshot`, `CursorSnapshot` | FRI-681, FRI-682 |
| `src/components/terminal/entryLifecycle.ts` and its test | `DisposeTarget` gains `cursorBlink` | FRI-685 (find controller teardown) |

### Shared repaint contract (for the FRI-681 and FRI-685 builders)

Names stay `repaintRows` and `paintOverlays`. This change defines them (design D7):
- `repaintRows(ys, rows, cursorY, painters)` (pure, `repaintRows.ts`) and its wrapper `repaintRows(entry, ys)`: filter `ys` to `0 <= y < rows`, `paintRow` per row, then `paintOverlays(ys)` once, then `paintCursor()` only when `cursorY` is among the rows. `applyUpdate`, `repaintImageRows` and the blink tick call it.
- `paintOverlays(entry, ys)`: every overlay inside it receives `ys` and paints only those rows. A translucent overlay painted on a row that was not repainted darkens it again on every call.

Rules for the other changes, whichever lands later:
- FRI-681 (`terminal-links`) keeps its hover underline inside `paintRow` as a per-cell predicate (`cell.underline || cellInSpans(...)` in its implementation.md), so every repaint path includes it. When the hover changes it repaints `spanRows(spans)` through `repaintRows`. The hover underline feeds `cellPlan` as an `underline` flag with style `single` in the glyph color.
- FRI-685 (`terminal-clipboard-search`) changes its planned `paintFindMatches(entry)` to `paintFindMatches(entry, ys)` and calls it from inside `paintOverlays`, before the selection, instead of the direct calls its implementation.md puts before `paintSelection` in `paintAll` and `applyUpdate`. It paints only the rows in `ys`. A search-state change repaints the affected rows through `repaintRows`.
- If this change lands first, it creates the contract. If a sibling lands first, rebase and move its direct overlay calls into `paintOverlays` as part of this change.
