Linear: FRI-624

## Why

Claude Code 2.1.332 draws images only in terminals that answer the kitty graphics query, and it draws them with kitty Unicode placeholders. Nergal does not answer the query and does not know placeholders, so Claude Code logs `kittyGraphics=no` and a mod `Image` never shows. FRI-613 made kitty graphics safe on the canvas; this change adds the placeholder path and turns the query answer on.

## What Changes

- Nergal reads the kitty keys that the emulator's parser ignores (`U` and, for queries, `q`). A second parser from the same wezterm revision collects each kitty APC, and Nergal pairs it with the matching parsed kitty action. A pair that does not match is handled as an ordinary kitty action.
- A transmission with a virtual placement (`a=T,U=1`) and a virtual placement of a held image (`a=p,U=1`) never reach the emulator and never draw at the cursor. Nergal keeps the image itself, by image id, with the placement's columns and rows.
- The grid snapshot turns placeholder cells (`U+10EEEE` with kitty row, column and image-id diacritics, image id in the foreground color) into image runs. The canvas draws them with the existing image pipeline. A placeholder cell never shows its glyph; a cell with an unknown image or a malformed placeholder shows blank.
- A kitty delete of all images or of one image by id (`d=a`, `d=A`, `d=i`, `d=I`) also removes the images Nergal keeps.
- Nergal answers a kitty query (`a=q`) with `ESC _ G i=<id> ; OK ESC \` when the query is a direct-medium transmission the gate would accept. File, temp-file and shared-memory queries stay unanswered. The answer goes through the per-PTY write queue, ahead of wezterm's answers to later sequences in the same read, so Claude Code sees the answer before its DA1 answer. Only a query whose keys Nergal read reliably is answered. `NERGAL_KITTY_QUERY=0` turns the answer off and keeps kitty drawing.
- Virtual images may also be PNG (`f=100`). Nergal does not decode them: it checks the PNG signature and the `IHDR` size (each side 1..=4096) and serves the bytes like an iTerm2 PNG. Emulator placements still drop PNG.
- The FRI-613 lifetime caps, the paused-images notice and the stack depth cap stay in force for images bound for the emulator. Images Nergal keeps follow a live budget instead (256 MiB and 1024 images): deletes and replacements refund them, and an image over the budget is dropped without pausing the terminal.
- New dependency: `vtparse` (git, same wezterm tag as `termwiz` and `wezterm-term`). No fork or patch of wezterm.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `terminal-wezterm`: adds virtual placements (RGB, RGBA and undecoded PNG), placeholder resolution, the kitty query answer, the kitty key reader and the live budget for virtual images; modifies the kitty gate requirement (queries are answered by Nergal, `q` is allowed on continuation chunks, `U=1` placements bypass the emulator, PNG only for virtual images), the lifetime cap requirement (it covers only emulator-bound actions, and deletes count only once the emulator holds kitty images), the image-run requirement (runs also come from placeholder cells) and the image-fetch requirement (the registry also serves images Nergal keeps).

## Impact

- Rust: new `src-tauri/src/terminal/kitty_apc.rs` (key reader), `kitty_virtual.rs` (images Nergal keeps), `kitty_placeholder.rs` (placeholder parsing, diacritic table, tile math); `kitty_gate.rs` (keyed admission, virtual ops, query answer); `session.rs` (`advance_bytes`, `perform_capping_stacks`, `grid_snapshot`); `src-tauri/Cargo.toml` (`vtparse`).
- Frontend: no change. Placeholder tiles reuse `ImageRun`, `terminal_image` and the three-layer painter.
- Docs: `docs/architecture.md` terminal paragraph.
- No schema change, no new Tauri event or command.
- Programs that probe kitty support see it now: Claude Code draws images, and yazi switches to kitty placeholders. chafa (`-f kitty`) keeps the FRI-613 direct-placement path.
- Accepted regression: a program that picks kitty from the answer and then sends something the gate drops (direct PNG, compression, file media, a direct placement without `c`/`r`, animation frames) draws nothing where it used to fall back to sixel or iTerm2. `NERGAL_KITTY_QUERY=0` turns off only the answer, without a release; `NERGAL_DISABLE_KITTY=1` still turns kitty off entirely.
