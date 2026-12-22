Linear: FRI-684

## Why

The canvas renderer draws only bold, italic, reverse and one straight underline. Programs that send dim (SGR 2), strikethrough (SGR 9), hidden (SGR 8), underline styles and colors (SGR 4:x, 21, 58, 59), or a cursor shape (DECSCUSR) see them ignored. Claude Code and modern TUIs rely on dim text and curly underlines, so output looks flatter than in other terminals.

## What Changes

- The cell snapshot carries `dim`, `strike`, `hidden`, an underline style, and an underline color. Each field is omitted from the IPC payload when it has its default value.
- The canvas draws dim as a 0.5 global alpha around the glyph and its decorations, strikethrough as a line through the glyph middle, hidden as no glyph, and the five underline styles (single, double, curly, dotted, dashed) in the underline color when set.
- The cursor snapshot carries the DECSCUSR shape (block, underline, bar) and a blink flag. The canvas draws all three shapes.
- A blinking cursor toggles every 530 ms while the pane has input focus. It stays steady in an unfocused pane and when `prefers-reduced-motion: reduce` is on.
- A program that never sends DECSCUSR keeps today's steady solid block.
- Blink of text (SGR 5 and 6) stays unsupported. The `terminal-capabilities` spec of FRI-680 records it.
- One repaint contract (`repaintRows`, `paintOverlays`) lets the blink tick, link hover and search highlights share every repaint path.
- The differ hashes the new fields, so a row re-emits when only an attribute changes.
- Kitty unicode placeholder cells keep reading `underline_color` for the placement id, and never send it as a drawn color.

## Capabilities

### New Capabilities
<!-- none -->

### Modified Capabilities
- `terminal-wezterm`: ADDED requirements for the cell attribute snapshot, the canvas text decorations, the cursor shape and blink, and the grid re-emit on attribute-only changes.

## Impact

- Rust: `src-tauri/src/terminal/types.rs`, `session.rs` (snapshot build), `differ.rs` (hash, cursor compare).
- TS: `src/lib/types.ts`, `src/components/terminal/terminalService.ts` (paintRow, paintCursor, blink timer), one new pure helper module with vitest tests.
- Shared with the other terminal changes of the batch: `session.rs`, `types.rs`, `terminalService.ts` (see Builder coordination in `implementation.md`).
- No new dependency, no migration, no config key.
