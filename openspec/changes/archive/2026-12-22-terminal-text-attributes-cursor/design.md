## Context

`CellSnapshot` carries `bold`, `italic`, `underline: bool`, `reverse` (`src-tauri/src/terminal/types.rs:7-17`). `CursorSnapshot` carries `x`, `y`, `visible` (`types.rs:33-38`). wezterm-term already parses SGR 2/8/9, `4:x`, 21, 58, 59 and DECSCUSR; `session.rs` throws the information away when it builds the snapshot (`session.rs:911-924`, `session.rs:981-985`). The canvas draws one straight underline in the foreground color and an always-solid steady block (`terminalService.ts:1682`, `:1819`). Only the snapshot, the differ hash and the canvas change. No parser work.

## Goals / Non-Goals

**Goals:**
- Draw dim, strikethrough, hidden, five underline styles, underline color, and the three cursor shapes with blink.
- Keep the IPC payload lean and the frontend tolerant of missing fields.
- Keep decoration math in pure helpers that vitest covers.

**Non-Goals:**
- Blink of text (SGR 5 and 6). It stays unsupported and `terminal-capabilities` lists it as such.
- A hollow cursor for unfocused panes, and a config key for the blink period.
- Changing how selection, hyperlinks or images paint.

## Decisions

### D1: New cell fields are skipped when default
`dim`, `strike`, `hidden` serialize only when true. `underline_style` is an `Option` of a small enum (`double|curly|dotted|dashed`) skipped when `None`; a single underline stays `underline: true` with no style, so the common case adds no bytes. `underline_color` is `Option<[u8;4]>` skipped when `None`. The TS types mark them optional, including the cursor `shape` and `blink`; a missing value reads as no attribute and a steady block. `UnderlineStyle` derives `Debug, Clone, Copy, PartialEq, Eq, Hash` so `CellSnapshot` keeps its `Eq` and the manual `Hash` impl in `differ.rs` can hash it.
- Alternative: one `attrs` bitflag byte. Smaller, but opaque in tests and in the JSON, and the underline style needs 3 bits plus the color anyway.
- Alternative: always serialize. Every cell of a 200x60 grid would add five keys per update; rejected for the payload cost.
- Existing `underline: bool` stays so older fixtures and the placeholder path keep working.

### D2: Placeholder cells carry no decorations
`session.rs` reads `attrs.underline_color()` for the placement id of a placeholder (`session.rs:903-910`, consumed at `kitty_placeholder.rs:388`), and the placeholder `fg` encodes the image id and still resolves as a drawable color (`session.rs:906`, `:918`). When `parse_cell` matched, the snapshot sets `underline_color`, `underline_style`, `strike`, `dim` and `hidden` to their defaults and `underline` to false, so nothing draws over the image tile.
- Alternative: pass the attributes through and let the canvas skip placeholders. The canvas cannot tell a placeholder from a blank cell, since the snapshot blanks `ch`; rejected.

### D3: The cursor maps wezterm's seven shapes to three styles plus a blink flag
`Default` and `SteadyBlock` map to steady block; `BlinkingBlock` to blinking block; and so on. `Default` means steady block because that is today's behavior and DECSCUSR 0 means "the terminal default". `CursorSnapshot` gains `shape` (a new enum named `CursorStyle`, serialized `block|underline|bar`, so it does not collide with `termwiz::surface::CursorShape` that `session.rs` maps from) and `blink` (bool). `CursorStyle` derives `Debug, Clone, Copy, PartialEq, Eq` and `CursorSnapshot` is built with explicit fields at its four sites (it has no `Default`). It stays `Copy + Eq`, so the differ's `!=` compare picks up shape and blink without a code change beyond the struct.
- Alternative: keep wezterm's seven-value enum on the wire. The frontend would then repeat the mapping; rejected.
- Alternative: make a blinking `Default`, as many terminals do. Changes behavior for every program that never sends DECSCUSR; rejected as a regression.

### D4: Blink runs in the frontend, driven by one restartable scheduler per entry
The backend never emits for a blink phase. One scheduler per entry owns the blink and is the only source of truth for the phase; there is no separate time-based phase function. Its clock is the interval itself: `setInterval(tick, BLINK_MS)` with `BLINK_MS = 530`, injected together with `clearInterval`, so a test uses fake timers and no `Date.now()` exists in the logic.

API (`src/components/terminal/cursorBlink.ts`):

```
interface CursorBlinkDeps {
  shouldRun(): boolean;
  repaint(): void;
  setInterval(fn: () => void, ms: number): number;
  clearInterval(id: number): void;
}
interface CursorBlink {
  reconcile(wantsBlink: boolean): void;
  activity(): void;
  stop(): void;
  dispose(): void;
  visible(): boolean;
}
function createCursorBlink(deps: CursorBlinkDeps): CursorBlink;
const BLINK_MS = 530;
```

- `reconcile(wants)`: when `wants && shouldRun()` and not running, set the phase visible and start the interval; when running and `!(wants && shouldRun())`, call `stop()`; otherwise nothing.
- Tick: when `shouldRun()` is false, call `stop()`; else flip the phase and call `repaint()`.
- `activity()`: no-op while stopped. In `applyUpdate` it runs BEFORE `repaintRows(entry, touchedRows)`, so the repaint draws the cursor in the visible phase; `reconcileBlink(entry)` runs AFTER the repaint. The reverse order would leave the cursor undrawn until the next tick. While running it sets the phase visible, restarts the interval (clear then set), and does not repaint; the caller already repaints the cursor rows.
- `stop()`: clears the interval if running. When the phase was hidden it sets visible and calls `repaint()` once. When the phase was already visible it does not repaint.
- `dispose()`: clears the interval with no repaint.

`shouldRun` in the entry is `hasInputFocus(entry) && entryOnScreen(entry) && entry.cursor.visible && !reducedMotion?.matches` (the `MediaQueryList` is undefined outside `window`). A cursor that DECTCEM or scrollback hides (`session.rs:976`) runs no timer.

- **Reconcile seam.** A function `reconcileBlink(entry)` calls `entry.cursorBlink.reconcile(entry.cursor.blink === true)`. It is called from: `sendFocus` (`terminalService.ts:932`); `focusCanvas` (`:1484`); the tail of every function that shows or hides an entry after its `display` change, namely `showTerminal` (`:559`, `:569`), `showInPane` (`:413`), `showShellInPane` (`:447`), `showShell` (`:503`), the spawn path (`:773-786`), `hideEntry` (`:345-349`, after `display = "none"`), `setRegionVisible` (`:333`, both values) and `hideAll`; the end of `applyUpdate` (after the repaint); and the window `focus` and `blur` listeners (`:203-215`). `reportUnfocused` runs before `display = "none"`, when `shouldRun` is still true, so the hide paths must reconcile after the hide, and the window `blur` listener must reconcile too, or a hidden-phase cursor stays undrawn until the next tick. Focus arrives by several routes that skip the textarea `focus` event: the code says `blur` alone is unreliable (`:944-945`), a re-shown pane keeps DOM focus so `textarea.focus()` fires nothing, and alt-tab back fires no textarea event. Every route ends in `reconcileBlink`, so none depends on one event.
- **Reduced motion.** One module-level `MediaQueryList` for `(prefers-reduced-motion: reduce)` with one `change` listener, registered at module load behind the `typeof window` guard (`:203-215`). The listener calls `reconcileBlink` on every entry. No per-entry listener exists.
- **Teardown.** `DisposeTarget` in `entryLifecycle.ts` gains `cursorBlink: { dispose(): void }`; `disposeResources` calls it. `destroy` (`:813`) and `dropShellEntry` (`:831-840`) already call `disposeResources`. The fixture in `entryLifecycle.test.ts` gets a `cursorBlink` and a case proving `dispose` clears its timer without a repaint.
- Alternative: keep a pure `cursorPhaseVisible(msSinceActivity)` next to the scheduler. A tick one millisecond early would evaluate 529 ms and skip a toggle; if the scheduler ignored it, the function would be dead logic that only tests call. Rejected.
- Alternative: `requestAnimationFrame` loop. Wakes the renderer 60 times a second; rejected.
- Alternative: CSS animation on an overlay element. The cursor lives on the canvas and composes with the selection; rejected.
- Alternative: start and stop from textarea `focus` and `blur` only. Misses re-show, window refocus and five unfocus paths; rejected.

### D4b: Unfocused panes draw a steady solid cursor
Today `paintCursor` draws a solid block regardless of focus (`terminalService.ts:1819-1845`); there is no hollow variant to keep. This change keeps that and only stops the blink. A hollow outline for unfocused panes is a separate visual decision.

### D5: Dim is a global alpha of 0.5 around the cell's foreground drawing
`paintRow` sets `ctx.globalAlpha = 0.5` around the glyph, the strike line and the underline of a dim cell, then restores it. The atlas keys glyphs by `(ch, fg, bold, italic)` (`fontAtlas.ts:129`) and empties itself whole when full (`:164`, `:179`), so a dim color variant would double the slots for the heavy dim use of Claude Code. A global alpha adds no atlas entry and works for the default foreground, which is a mutable CSS string (`TERM_THEME.foreground`) and not an RGBA tuple. It also avoids `rgbaToCss` printing alpha 128 as `0.502`.
- Alternative: dim color through `rgbaToCss`. Grows the atlas, gives `0.502`, and needs a CSS-string parser for the default foreground; rejected.
- Alternative: multiply the RGB by 0.5. Turns light text gray on light themes; rejected.
- Dim also dims the underline and the strikethrough; xterm does the same because they use the foreground.

### D6: Decorations are planned by a pure helper
A new module `textDecorations.ts` returns drawing plans with explicit fallbacks, so no null has two meanings. Signature: `cellPlan(cell: CellSnapshot, geometry: CellGeometry, theme: { fg: string; bg: string }): CellPlan` where `CellPlan = { drawGlyph: boolean; glyphColor: string; alpha: 1 | 0.5; underline: UnderlinePlan | null; underlineColor: string; strike: Segment | null }`. The helper resolves reverse itself with the same fallback `paintRow` uses today (`terminalService.ts:1705`): for a reverse cell the glyph color is `rgbaToCss(cell.bg, theme.bg)`, otherwise `rgbaToCss(cell.fg, theme.fg)`. `drawGlyph` is false only for a hidden cell. `underlineColor` is `underline_color` when present, else the glyph color. `paintRow` still paints the background itself from the original cell, unchanged. `CellGeometry = { origin: number; cellWidth; cellHeight; baseline; thickness; span: 1 | 2 }`. `paintRow` and `paintCursor` execute the plan with `fillRect` and a path. Curly uses one sine period per column inside the cell so neighbors connect; dotted and dashed restart per cell with a pattern that repeats at cell boundaries. Free height is `cellHeight - (baseline + 1)`, the underline already sits at `baseline + 1`; the baseline is `round(0.78 * cellHeight)` (`fontAtlas.ts:67`). The block start is `min(baseline + 1, cellHeight - blockHeight)`, with `blockHeight` `3 * thickness` for double and `2 * amplitude + thickness` for curly, and amplitude 1 under 24 px of cell height, else 2. Dotted uses dots of one thickness at a period of two thicknesses; dashed uses dashes of three thicknesses at a period of four. Their phase comes from the absolute x (`origin + local x`, with `origin` in `CellGeometry`) and the segments are clipped to the cell, so the pattern stays even across neighbors at real device-pixel cell widths such as 9 px (`cellWidth = round(measureText("M").width)`, `fontAtlas.ts:63-64`). Curly uses one period per column, so it connects by construction. The canvas draws the curly polyline with a +0.5 y offset when the thickness is odd, so a 1 px stroke lands on a pixel row instead of straddling two. Strike sits at `floor(cellHeight / 2)`. The pure plans are tested for every style, the 15 px clamp, the wide cell and strike. The helper also decides the cursor glyph: a `hidden` cell under a block cursor gets none, because SGR 8 text such as a password echo must not appear under the cursor.
- Alternative: inline math in `paintRow`. Not testable; rejected.

### D7: One repaint contract for every overlay
Today `applyUpdate` does `paintRow` per touched row, then `paintSelection(entry)` over the whole selection, then `paintCursor` (`terminalService.ts:1656-1662`), and `repaintImageRows` repeats the pattern with `paintSelectionRows` (`:1786-1802`). `terminal-links` adds a hover underline inside `paintRow` (a per-cell predicate that survives any row repaint) and `terminal-clipboard-search` paints match highlights. A blink tick that repaints the cursor row by hand would erase those, and a translucent overlay painted over a row that was not repainted darkens it again (`imageSelection.ts:37`).

The contract lives in a pure helper `repaintRows.ts` so it is testable in node:

```
interface RepaintPainters {
  paintRow(y: number): void;
  paintOverlays(ys: number[]): void;
  paintCursor(): void;
}
function repaintRows(ys: Iterable<number>, rows: number, cursorY: number, p: RepaintPainters): void;
```

`repaintRows` drops rows outside `0 <= y < rows`, deduplicates and sorts them, calls `paintRow` per row, then `paintOverlays(ys)` once with the filtered list, then `paintCursor()` only when the filtered list includes `cursorY`. An empty filtered list calls nothing. The bounds guard matters because the blink tick passes `entry.cursor.y`, which a local `fit()` can leave out of range before the next backend update. In `terminalService.ts`, `repaintRows(entry, ys)` is a thin wrapper that supplies the real painters. `applyUpdate`, `repaintImageRows` and the blink tick call it. `paintAll` keeps its full loop and calls `paintOverlays` for all rows and `paintCursor`.

Every overlay inside `paintOverlays` receives the row list and paints only those rows: `paintSelectionRows(entry, ys)` for the selection, and `paintFindMatches(entry, ys)` for search. `applyUpdate` also adds to `touchedRows` the rows of the old and the new selection extent whenever `scrollOffset` changes or `syncSelectionToContent` moves the selection (`terminalService.ts:1295-1319`), using the same delta math as `paintSelectionRows` (`imageSelection.ts:44`). The differ does not force a full re-emit on a scroll-offset change (`differ.rs:51-62`), so rows whose content is identical before and after a scroll (blank lines, box borders) would otherwise keep a stale tint or miss a new one. A pure helper `selectionRowExtent(selection, delta, rows)` in `repaintRows.ts` returns that extent. This is a declared behavior change: `applyUpdate` now tints the selection only on repainted rows, where it called `paintSelection(entry)` over the whole selection before, which darkened untouched rows on every update. The walk checks that a selected row does not darken across updates.

```mermaid
stateDiagram-v2
    [*] --> Steady: shape steady, no focus, or reduced motion
    [*] --> Visible: blinking, focused
    Visible --> Hidden: 530 ms
    Hidden --> Visible: 530 ms
    Visible --> Visible: cursor activity (restart)
    Hidden --> Visible: cursor activity
    Visible --> Steady: blur or reduced motion on
    Hidden --> Steady: blur or reduced motion on
    Steady --> Visible: focus and blinking and motion allowed
```

## Risks / Trade-offs

- [Per-cell dotted and dashed patterns look uneven at cell joins] -> choose periods that divide the cell width evenly and verify in the manual walk.
- [Hash changes force a first full re-emit] -> none; the hash is in-memory per differ.
- [Blink timer leaks or keeps running in a pane that lost focus without `blur`] -> start and stop from `sendFocus`, per-tick guard on `hasInputFocus` and `entryOnScreen`, teardown in `disposeResources` (covers `destroy` and `dropShellEntry`); vitest covers start, stop, restart, guard and dispose.
- [Blink repaint erases link hover or search highlights, or re-tints untouched rows] -> the shared `repaintRows` contract (D7): every overlay paints only the rows it is given.
- [Blink never resumes after a re-show or window refocus] -> `reconcileBlink` from every focus and show path (D4).
- [Intensity is one field] -> `ESC[1;2m` leaves dim only; the spec says so, so the walk does not report it as a bug.
- [`CellSnapshot` struct literals in Rust tests break when fields are added] -> test builders use `..Default::default()`; the compiler lists every site.
- [Alpha text over images] -> acceptable, dim already blends with whatever is below.

## Migration Plan

No data migration. The frontend tolerates missing fields, including cursor `shape` and `blink`, so an older backend payload still renders. Rollback is a revert of the change.

## Open Questions

None blocking. Reversible defaults chosen: 530 ms blink period, no blink when unfocused, no blink under reduced motion, dim alpha 0.5.

## Revision 1: A cached glyph is clipped to its slot (FRI-710, walk 2026-12-21)

**What changed.** In the walk of 2026-12-21 the user saw a small dot or hook under some letters in the terminal (`ẹ`, `ṇ`, `ṛ`), only on some instances of a letter, and ruled it a regression of this batch. The cause is in the glyph cache: a normal-width glyph drawn at its natural size is filled without a clip, so ink a font places outside the 8 x 16 px cell at DPR 1 (the accent of `É Á Ñ`, the strokes of `│ ⎿`, the block elements `▐ ▛ █`) lands in the slot above or below in the cache. Every later copy of the glyph cached there carries the mark. The unclipped draw predates the batch; the batch changes which variants enter the cache and in which order (theme ANSI palette, dim as a separate foreground, the span in the key), which is why the marks now land on common letters.

**Decision.** Every rasterization runs inside one save, rect, clip and restore around the slot box (cell width times span, by cell height), for the normal, scaled and wide paths alike. The copy to the screen already reads only the slot box, so the cut ink was never visible on its own glyph; the clip only stops it from reaching the neighbor.

**Alternatives considered.**
- Leave a one-cell gutter between slots: doubles the cache size and still fails for glyphs whose ink exceeds a full cell.
- Clear the neighbor after each draw: erases pixels of glyphs already cached there.
- Draw the overflow onto the screen (some terminals let accents overlap the row above): out of scope; the copy is cell-sized and the row above would be painted over by its own update.
