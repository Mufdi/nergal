Linear: FRI-646

## Why

`chafa` animates a GIF in place in kitty and sixel terminals, but not in Nergal. With `-f kitty` the ninth frame trips the kitty stack-depth cap, the "kitty images paused" notice appears, and the animation stops. With `-f sixel` the image climbs one row per frame. `-f iterm` already works (FRI-612).

## What Changes

- **Kitty, in-place replacement.** An `a=T` without an image id that lands exactly on the previous id-less image (same screen, same anchor cell, same columns × rows, every covered cell still holding that image) reuses that image's id. The emulator then replaces the image and its placement on its own path, so the stack stays at one image. The gate returns the replaced image's charge (bytes, cells, one transmission, one placement) to the lifetime totals. Every other action keeps the FRI-613 lifetime caps unchanged.
- **Gate-owned ids.** The gate gives every forwarded id-less transmission its own image id, counting down from the top of the u32 range, so Nergal knows which image sits at each anchor. Programs never see these ids: every forwarded action stays quiet.
- **Sixel, trailing graphics newline.** When a sixel image ends with a graphics newline (`-`) after its last band, Nergal moves the cursor down at most one row more, as xterm does. chafa 1.8 relies on that row to step back with `ESC [ n A`. Newer chafa sends no trailing `-` and is unaffected. Sixel display mode (`?80`) and sixel-scrolls-right (`?8452`) turn the extra row off.
- **yazi.** yazi previews only the first frame of a GIF in every terminal (its previewer decodes one frame; upstream issue sxyazi/yazi#1195). This is expected and needs no change; the design records it.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `terminal-wezterm`: requirement "Kitty memory stays under a lifetime cap per terminal" gains the in-place replacement refund (the totals no longer only grow). New requirement "A sixel image that ends with a graphics newline moves the cursor one row lower".

## Impact

- `src-tauri/src/terminal/kitty_gate.rs`: gate-owned ids for id-less transmissions, per-id charge records, refund on replacement.
- `src-tauri/src/terminal/session.rs`: anchor registry of gate-owned placements, intact-cell check and id reuse at apply time; sixel mode tracking and the extra line feed after a sixel action, on both the plain and the gated apply paths.
- New tests next to the existing kitty and sixel tests. No frontend, IPC, schema or dependency change.
