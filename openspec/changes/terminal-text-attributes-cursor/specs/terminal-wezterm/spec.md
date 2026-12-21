## ADDED Requirements

### Requirement: The cell snapshot carries text attributes
Each cell in a grid snapshot SHALL carry, besides the existing fields, the attributes `dim`, `strike` and `hidden`, an `underline_style`, and an `underline_color`. The IPC payload SHALL omit each of them while it has its default value: `dim`, `strike` and `hidden` false, `underline_style` absent for no underline and for a single underline, `underline_color` absent for the default color. The existing boolean `underline` SHALL stay true for every underline style. `underline_style` SHALL be one of `double`, `curly`, `dotted` or `dashed`. SGR 2 SHALL set `dim`, SGR 9 SHALL set `strike`, SGR 8 SHALL set `hidden`, and `SGR 4:2`, `SGR 21`, `SGR 4:3`, `SGR 4:4`, `SGR 4:5` SHALL set the matching style. SGR 58 SHALL set `underline_color` as an RGBA value, and SGR 59 SHALL clear it. A palette-indexed underline color SHALL resolve through the active palette, like `fg` and `bg`. Bold and dim SHALL be mutually exclusive, because the emulator stores one intensity: `SGR 1` then `SGR 2` leaves dim only, and `SGR 2` then `SGR 1` leaves bold only. A kitty unicode placeholder cell SHALL carry no `dim`, `strike`, `hidden`, `underline_style` or `underline_color`. A frontend that receives a cell without these fields SHALL treat each as its default.

#### Scenario: Default cell stays lean
- **GIVEN** a session that received `hello`
- **WHEN** the snapshot is serialized to JSON
- **THEN** the first cell holds `ch`, `fg`, `bg`, `bold`, `italic`, `underline`, `reverse` and `hyperlink` and no `dim`, `strike`, `hidden`, `underline_style` or `underline_color` key

#### Scenario: Dim, strikethrough and hidden
- **GIVEN** a session that received `ESC[2mA ESC[0m ESC[9mB ESC[0m ESC[8mC ESC[0m`
- **WHEN** the snapshot is built
- **THEN** the cell `A` has `dim` true, the cell `B` has `strike` true, and the cell `C` has `hidden` true
- **AND** the cell after `ESC[0m` has all three false

#### Scenario: Underline styles
- **GIVEN** a session that received `ESC[4mA`, `ESC[4:2mB`, `ESC[4:3mC`, `ESC[4:4mD`, `ESC[4:5mE` and `ESC[21mF`, each followed by `ESC[0m`
- **WHEN** the snapshot is built
- **THEN** `A` has `underline` true and no `underline_style`
- **AND** `B` and `F` have `underline_style` `double`, `C` has `curly`, `D` has `dotted`, `E` has `dashed`, and all six have `underline` true

#### Scenario: Underline color
- **GIVEN** a session that received `ESC[4;58;2;255;0;0mA ESC[59mB`
- **WHEN** the snapshot is built
- **THEN** `A` has `underline_color` `[255, 0, 0, 255]`
- **AND** `B` has no `underline_color`

#### Scenario: Palette-indexed underline color
- **GIVEN** a session whose palette index 1 is `[204, 85, 85, 255]` and that received `ESC[4;58;5;1mA`
- **WHEN** the snapshot is built
- **THEN** `A` has `underline_color` `[204, 85, 85, 255]`

#### Scenario: Bold and dim exclude each other
- **GIVEN** a session that received `ESC[1;2mA` and `ESC[2;1mB`
- **WHEN** the snapshot is built
- **THEN** `A` has `dim` true and `bold` false, and `B` has `bold` true and `dim` false

#### Scenario: Placeholder cells carry no decorations
- **GIVEN** a kitty unicode placeholder cell whose underline color encodes the placement id and that also has `SGR 9` and `SGR 4:3` set
- **WHEN** the snapshot is built
- **THEN** the cell has no `underline_color`, no `strike`, no `underline_style`, and `underline` false
- **AND** the placeholder still resolves to its image tile

#### Scenario: Missing fields read as defaults
- **GIVEN** a cell object without `dim`, `strike`, `hidden`, `underline_style` and `underline_color`
- **WHEN** the frontend resolves its decorations
- **THEN** it draws no dimming, no strikethrough, no hiding, and a single line only when `underline` is true

### Requirement: The canvas draws text decorations
The canvas SHALL draw a dim cell at alpha 0.5 by drawing its glyph, its strikethrough and its underline under a global alpha of 0.5, whatever the foreground color format. It SHALL draw `strike` as a line through the vertical middle of the glyph box, using the foreground color and the underline thickness. It SHALL draw no glyph and no decoration for a `hidden` cell, while its background still paints. It SHALL draw the underline in `underline_color` when present, otherwise in the foreground color. It SHALL draw `double` as two lines, `curly` as a wave, `dotted` as dots, and `dashed` as dashes, all inside the cell box and contiguous across neighboring cells with the same style. The underline plan SHALL keep every line inside the cell box: its block starts at `min(baseline + 1, cellHeight - blockHeight)`, a `double` underline keeps its two lines one thickness apart, and a `curly` wave uses amplitude 1 px in a cell under 24 px high and 2 px otherwise. A wide cell (two columns) SHALL draw one decoration across its full width, and a `curly` wave SHALL use one period per column. A reverse cell SHALL keep swapping foreground and background before any of these apply.

#### Scenario: Dim is an alpha, not a color
- **GIVEN** a cell with `fg` `[200, 100, 50, 255]`, `dim` true, and the theme colors `fg` `#ededef` and `bg` `#0a0a0b`
- **WHEN** the decoration helper plans the cell
- **THEN** it returns `drawGlyph` true, `glyphColor` `rgb(200, 100, 50)` and `alpha` `0.5`

#### Scenario: Dim on the default foreground
- **GIVEN** a dim cell with `fg` null and the theme foreground `#ededef`
- **WHEN** the decoration helper plans the cell
- **THEN** it returns `drawGlyph` true, `glyphColor` `#ededef` and `alpha` `0.5`

#### Scenario: Reverse with default colors
- **GIVEN** a reverse cell with `fg` null and `bg` null, theme foreground `#ededef` and theme background `#0a0a0b`
- **WHEN** the decoration helper plans the cell
- **THEN** `glyphColor` is `#0a0a0b`, so the text reads dark on the foreground-colored cell background

#### Scenario: Reverse with dim
- **GIVEN** a reverse and dim cell with `fg` `[200, 100, 50, 255]` and `bg` null
- **WHEN** the decoration helper plans the cell
- **THEN** `glyphColor` is the theme background, `alpha` is `0.5` and `drawGlyph` is true

#### Scenario: Dim also dims the decorations
- **GIVEN** a dim cell with `strike` true and `underline` true
- **WHEN** the decoration helper plans the cell
- **THEN** the plan has one `alpha` of `0.5` that applies to the glyph, the strike line and the underline

#### Scenario: Hidden cell plans nothing over its background
- **GIVEN** a cell with `ch` `X`, `bg` `[0, 0, 255, 255]`, `underline` true, `strike` true and `hidden` true
- **WHEN** the decoration helper plans the cell
- **THEN** `drawGlyph` is false and the underline plan and the strike plan are null

#### Scenario: Underline geometry per style
- **GIVEN** a synthetic cell of 8 x 20 px at x 0, baseline 15 (the real baseline would be 16; the input is synthetic), underline thickness 1, free height defined as `cellHeight - (baseline + 1)`
- **WHEN** the decoration helper plans each style
- **THEN** `single` returns one segment `{x: 0, y: 16, w: 8, h: 1}`
- **AND** `double` returns two segments `{x: 0, y: 16, w: 8, h: 1}` and `{x: 0, y: 18, w: 8, h: 1}`
- **AND** `dotted` returns segments of width 1 at x 0, 2, 4 and 6 on row 16
- **AND** `dashed` returns segments of width 3 at x 0 and 4 on row 16, because dot and dash phase come from the absolute x (`origin + local x`) and the period divides 8
- **AND** `curly` returns the five points `(0,17) (2,16) (4,17) (6,18) (8,17)`, where the first and last point share the same y so neighbors connect

#### Scenario: Dotted and dashed stay even across neighboring cells
- **GIVEN** two neighboring cells of 9 x 20 px at origins x 0 and x 9, thickness 1
- **WHEN** the decoration helper plans `dotted` and `dashed` for each
- **THEN** `dotted` returns dots at local x 0, 2, 4, 6, 8 for the first cell and 1, 3, 5, 7 for the second, so no two dots touch at the border
- **AND** `dashed` returns `{x: 0, w: 3}`, `{x: 4, w: 3}`, `{x: 8, w: 1}` for the first cell and `{x: 0, w: 2}`, `{x: 3, w: 3}`, `{x: 7, w: 2}` for the second

#### Scenario: Underline clamps in a small cell
- **GIVEN** a cell of 8 x 15 px, baseline 12 (free height 2), thickness 1
- **WHEN** the decoration helper plans `double` and `curly`
- **THEN** `double` returns segments at y 12 and y 14, both inside the 15 px box
- **AND** `curly` uses amplitude 1 and every point has y between 12 and 14
- **AND** the block start is `min(baseline + 1, cellHeight - blockHeight)`, where `blockHeight` is `3 * thickness` for `double` and `2 * amplitude + thickness` for `curly`; amplitude is 1 for a cell under 24 px high and 2 otherwise

#### Scenario: Wide cell decorations
- **GIVEN** a wide cell (span 2) of 16 x 20 px total width, baseline 15, thickness 1
- **WHEN** the decoration helper plans `single` and `curly`
- **THEN** `single` returns one segment of width 16 and `curly` returns the nine points `(0,17) (2,16) (4,17) (6,18) (8,17) (10,16) (12,17) (14,18) (16,17)`

#### Scenario: Strikethrough geometry
- **GIVEN** a cell of 8 x 20 px and thickness 1
- **WHEN** the decoration helper plans `strike`
- **THEN** it returns one segment `{x: 0, y: 10, w: 8, h: 1}`, with `y = floor(cellHeight / 2)`

#### Scenario: Underline color wins over the foreground
- **GIVEN** a cell with `fg` red, `underline` true and `underline_color` green
- **WHEN** the decoration helper resolves colors
- **THEN** the glyph is red and the underline is green

### Requirement: The cursor honors DECSCUSR shape and blink
The cursor snapshot SHALL carry `shape` (`block`, `underline` or `bar`) and `blink` (boolean), taken from the last DECSCUSR the program sent. `DECSCUSR 0` and a program that never sent one SHALL give a steady block, as before. `DECSCUSR 1` and `2` SHALL give a blinking and a steady block, `3` and `4` an underline, `5` and `6` a bar. The canvas SHALL draw a block over the whole cell with the glyph inverted, except that a `hidden` cell keeps no glyph under the block, an underline as a bar at the cell bottom, and a bar as a vertical line at the cell left edge. The bar and underline thickness SHALL be `max(1, floor(cellHeight / 8))` px for the underline and `max(1, floor(cellWidth / 6))` px for the bar. A blinking cursor SHALL toggle visible and hidden every 530 ms while its pane has input focus, is on screen, and the cursor is visible. A pane without input focus, a pane off screen, and a cursor hidden by DECTCEM or by scrollback SHALL draw the cursor steady and visible without any timer running. The blink SHALL resume when a pane is shown again or the window regains focus, even when no `focus` event fires on the input surface. When `prefers-reduced-motion: reduce` matches, the cursor SHALL NOT blink. Any cursor movement, shape change or visibility change SHALL restart the blink in the visible phase, with a fresh 530 ms interval. When a blinking cursor stops blinking (blur, shape change to steady, reduced motion on, pane hidden), the canvas SHALL draw it in the visible phase at once. A snapshot without `shape` or `blink` SHALL read as a steady block.

#### Scenario: Shape mapping
- **WHEN** the session receives `CSI 0 SP q`, `CSI 1 SP q`, `CSI 2 SP q`, `CSI 3 SP q`, `CSI 4 SP q`, `CSI 5 SP q` and `CSI 6 SP q` in turn
- **THEN** the cursor snapshot after each is `block/steady`, `block/blink`, `block/steady`, `underline/blink`, `underline/steady`, `bar/blink`, `bar/steady`

#### Scenario: No DECSCUSR keeps the steady block
- **GIVEN** a fresh session that sent no DECSCUSR
- **WHEN** the snapshot is built
- **THEN** the cursor has shape `block` and blink false

#### Scenario: Shape change alone re-emits
- **GIVEN** a differ that emitted a snapshot with a `block` cursor
- **WHEN** the next snapshot differs only in cursor shape `bar`
- **THEN** the differ returns an update whose cursor shape is `bar`

#### Scenario: Blink phases
- **GIVEN** a blink scheduler with `shouldRun` true, a fake interval timer, and `reconcile(true)` called at 0 ms
- **WHEN** the timer advances to 529 ms, 530 ms, 1059 ms and 1060 ms
- **THEN** the phase reads visible, hidden, hidden, visible

#### Scenario: Unfocused pane does not blink
- **GIVEN** a blink scheduler whose `shouldRun` returns false because the pane has no input focus
- **WHEN** `reconcile(true)` is called and the timer advances 530 ms
- **THEN** no interval was created and the phase is visible

#### Scenario: Reduced motion does not blink
- **GIVEN** a blink scheduler whose `shouldRun` returns false because reduced motion matches
- **WHEN** `reconcile(true)` is called and the timer advances 530 ms
- **THEN** no interval was created and the phase is visible

#### Scenario: Hidden cursor does not run the timer
- **GIVEN** a blink scheduler whose `shouldRun` returns false because the cursor is not visible
- **WHEN** `reconcile(true)` is called
- **THEN** no interval was created

#### Scenario: Activity restarts the interval
- **GIVEN** a running scheduler with the timer at 500 ms
- **WHEN** `activity()` is called and the timer advances to 1029 ms and then 1030 ms
- **THEN** the phase reads visible at 1029 ms and hidden at 1030 ms

#### Scenario: Activity on a stopped scheduler does nothing
- **GIVEN** a stopped scheduler
- **WHEN** `activity()` is called
- **THEN** no interval is created and `repaint` is not called

#### Scenario: Stopping during the hidden phase shows the cursor
- **GIVEN** a running scheduler in the hidden phase
- **WHEN** `stop()` is called
- **THEN** the phase is visible and `repaint` ran once

#### Scenario: A pane that is no longer on screen stops the timer
- **GIVEN** a running scheduler in the hidden phase and a pane that loses input focus or is hidden without a `blur` event
- **WHEN** the next tick finds `shouldRun` false
- **THEN** the scheduler stops, the phase is visible, and `repaint` ran once

#### Scenario: Re-showing a pane resumes the blink without a focus event
- **GIVEN** a stopped scheduler whose pane was hidden while the input surface kept DOM focus
- **WHEN** the pane is shown again, `shouldRun` becomes true, and `reconcile(true)` is called, with no `focus` event
- **THEN** an interval starts and the phase toggles after 530 ms

#### Scenario: Disposing clears the timer without a repaint
- **GIVEN** a running scheduler
- **WHEN** `dispose()` is called
- **THEN** the interval is cleared and `repaint` is not called

#### Scenario: A hidden cell under a block cursor shows no glyph
- **GIVEN** a block cursor over a cell with `ch` `X` and `hidden` true
- **WHEN** the helper plans the cursor
- **THEN** the plan holds the block rectangle and no glyph

#### Scenario: Cursor rectangles per shape
- **GIVEN** a cell of 8 x 20 px at column 2, row 3
- **WHEN** the helper computes the cursor rectangle
- **THEN** `block` returns `{x: 16, y: 60, w: 8, h: 20}`, `underline` returns `{x: 16, y: 78, w: 8, h: 2}`, and `bar` returns `{x: 16, y: 60, w: 1, h: 20}`

### Requirement: A row re-emits when only a text attribute changes
The differ SHALL include `dim`, `strike`, `hidden`, `underline_style` and `underline_color` in the row hash, and the cursor shape and blink in the cursor comparison. A snapshot that differs from the last emission only in one of these fields SHALL produce an update.

#### Scenario: Attribute-only change re-emits the row
- **GIVEN** a differ that emitted a row of `A` with no attributes
- **WHEN** the next snapshot holds the same `A` with `dim` true
- **THEN** the update contains that row and no other row

#### Scenario: Underline color change re-emits the row
- **GIVEN** a differ that emitted a row of an underlined `A` with `underline_color` red
- **WHEN** the next snapshot holds the same cell with `underline_color` blue
- **THEN** the update contains that row

### Requirement: A cached glyph never marks another glyph
Every glyph the terminal caches SHALL paint only inside its own cell box in the glyph cache, whatever its width class (normal, scaled to fit, wide). Ink that a font draws outside the cell (an accent above a capital, a box-drawing stroke, a block element) SHALL be cut at the cell edge, so a glyph cached earlier next to it keeps its own pixels and the screen never shows a dot or hook under an unrelated letter.

#### Scenario: Normal glyph stays in its slot
- **GIVEN** a glyph cache of 8 x 16 px cells
- **WHEN** `É` is cached as a normal-width glyph at its natural size
- **THEN** its text is drawn only while the drawing area is limited to the 8 x 16 px box of its own slot

#### Scenario: Scaled and wide glyphs stay in their slots
- **GIVEN** a glyph cache of 8 x 16 px cells
- **WHEN** a Nerd Font symbol wider than the cell is cached scaled to fit, and an emoji is cached as a wide glyph
- **THEN** each is drawn only while the drawing area is limited to its own slot box, 8 x 16 px for the symbol and 16 x 16 px for the emoji
