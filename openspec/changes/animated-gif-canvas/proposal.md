Linear: FRI-612

## Why

An animated GIF sent through iTerm2 OSC 1337 shows only its first frame on the canvas. FRI-611 and FRI-613 built the image pipeline, and this change makes GIFs move, as other terminals do. wezterm keeps a GIF as encoded bytes, so the animation must live in Nergal.

## What Changes

- The backend decodes a GIF with two or more frames into full-canvas RGBA frames plus per-frame delays. It serves them as a new payload kind 2 of `terminal_image`. A still GIF, and every other format, keeps today's payloads.
- The frontend image cache holds an animated image as one entry. Its size is width × height × 4 × frame count, so frames count toward the existing 256 MB budget and the 512 MB ceiling.
- The canvas plays the animation with the frame delays, in the main terminal and in quake shells. Each frame change repaints only the rows the image covers.
- The animation stops when the image leaves the viewport, when its terminal is hidden, and when the window is hidden. It resumes from the frame it stopped on.
- A GIF with more than 1000 frames, with decoded frames and delays above 100,000,000 bytes, or that the backend decoder rejects falls back to the first frame, as today.
- Each frame change repaints the selection tint and the cursor only on the rows that repaint.
- The cache gains a drop callback, and a Tauri window fallback covers a minimized window.
- No interim patch: there is no first-frame-only shortcut for the animation.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `terminal-wezterm`: the `terminal_image` payload gains kind 2 and the GIF narrowing rule; the canvas animates GIFs; the image cache counts animation frames.

## Impact

- Rust: `src-tauri/src/terminal/image_fetch.rs` (GIF frame decode, kind 2 pack). New tests in `src-tauri/src/terminal/image_fetch_tests.rs`.
- React: `src/components/terminal/imageCache.ts` (kind 2 header, frame-aware size), a new pure `gifClock.ts` for frame scheduling, `src/components/terminal/terminalService.ts` (frame timers, stop and resume), and small new seam modules for the player, the lifecycle, the row-scoped selection repaint and the window state.
- No new dependency. The `image` crate already in `Cargo.toml` decodes GIF frames. WebKitGTK 2.50.4 has no `ImageDecoder`, so a frontend decoder would need a new npm package.
- No schema change, no new Tauri command, no config.
