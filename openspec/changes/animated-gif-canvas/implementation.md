# Implementation Plan: animated-gif-canvas

> Grounded in the current codebase, symbols verified 2026-11-30. Behaviour (not just symbol existence) verified for the load-bearing claims below. Revised after plan review round 1.

## Verified codebase facts (do not re-assume)

- `payload_for` serves an `EncodedFile` as kind 1 when `is_allowed_encoding` matches PNG, JPEG or GIF magic: `src-tauri/src/terminal/image_fetch.rs:118`, `:190`. It calls `data.dimensions()` for the header size.
- `pack(kind, width, height, body)` writes the 9-byte header (kind u8, width u32 LE, height u32 LE): `src-tauri/src/terminal/image_fetch.rs:147`. Constants `KIND_RGBA` and `KIND_ENCODED` sit at `:8` and `:9`.
- `payload_for_bounded` takes one of `DECODE_PERMITS = 2` slots and runs `payload_for` in `spawn_blocking`: `src-tauri/src/terminal/image_fetch.rs:26`, `:16`. A GIF decode inside `payload_for` therefore holds a slot automatically.
- `MAX_DECODED_BYTES = 100_000_000` is wezterm's per-image cap: `src-tauri/src/terminal/image_fetch.rs:12`. `decode_with` already refuses width × height × 4 above it at `:173`.
- The `image` crate is `0.24.9` with default features (`image = "0.24"` at `src-tauri/Cargo.toml:15`), and `Cargo.lock` already holds the `gif` crate. No Cargo change is needed. The `gif` crate has a default 50 MB per-frame memory limit, so it can reject a frame wezterm accepted. The existing GIF fixture is `gif_64x48` at `src-tauri/src/terminal/image_fetch_tests.rs:123`, and the kind 1 GIF test is at `:211`.
- The frontend header parser is `parseImageHeader` (`src/components/terminal/imageCache.ts:39`). `kind` is typed `0 | 1` at `:10` and read as `getUint8(0) === 0 ? 0 : 1`, so kind 2 would read as 1 today.
- The header body starts at byte 9, so the frame count sits at an offset that is not 4-aligned, and so do the delays and frames. Read the count and the delays with `DataView` (`getUint32(offset, true)`), never with a `Uint32Array` view. The delays follow the frames, so their offset is also unaligned. A `Uint8ClampedArray` view of each frame needs no alignment.
- `CachedBitmap` is `{ width, height, close() }` (`imageCache.ts:17`). The cache is generic over it, so an `AnimatedBitmap` fits.
- The cache size is `header.width * header.height * 4` at `imageCache.ts:220`, in `onFetched` (`:204`). It is reserved before the decode starts, and `evictFor` (`:97`) and `overCeiling` (`:114`) use it.
- `evictFor` (`imageCache.ts:97`), `releaseAll` (`:280`) and `dispose` (`:292`) close ready bitmaps and drop entries, and nothing tells the caller which hash was dropped. The decode-failure path `fail` is inside `onFetched`.
- The decode callback picks `createImageBitmap(new ImageData(...))` for kind 0 and `createImageBitmap(headerBlob(header), ...)` otherwise: `src/components/terminal/terminalService.ts:452`. `onReady` calls `repaintImageRows` at `:459`.
- `repaintImageRows(entry, hash)` repaints only `entry.rowsByHash.get(hash)` rows, then calls `paintSelection(entry)` and `paintCursor(entry)`: `terminalService.ts:1524`. `paintSelection` loops over the whole selection and fills with the translucent `selectionBackground` (`src/components/terminal/theme.ts:12`), so calling it per frame tints selected rows outside the image again on every tick.
- `paintRow` clears the row background first (`terminalService.ts:1436`), so a repainted row needs its own selection tint re-applied, and an unrepainted row must not get it.
- `paintRow`, `repaintImageRows`, `hideEntry`, `destroy` and `dropShellEntry` are module-private or tied to the full `Entry` with a canvas (`terminalService.ts:1436`, `:1524`, `:278`, `:556`, `:572`). They have no test seam today.
- `drawImageRuns` returns early when the container is `display: none`, the region is hidden, or the entry is not the active one for its region: `terminalService.ts:1506`. It calls `images.get(hash)` and `images.touch(hash)` per run.
- `rowsByHash` is rebuilt from `rowImages` on each grid update with images and passed to `images.setVisible`: `terminalService.ts:1382`. A hash missing from `rowsByHash` means no painted row references it.
- Hide paths: `hideEntry` (`terminalService.ts:278`) and `setRegionVisible` (`:263`) call `images.releaseAll()`. `destroy` (`:556`) and `dropShellEntry` (`:572`) call `images.dispose()`. `setRegionVisible(visible)` calls `paintAll` (`:1428`) on show.
- The quake region uses `Region = "quake"` and the same `Entry` and cache as the main terminal (`terminalService.ts:56`, `:145`), so one frontend mechanism covers both.
- No `visibilitychange` or `document.hidden` handler exists in `src`. `getCurrentWindow` from `@tauri-apps/api/window` is already imported in `src/lib/notifications.ts:1` and `src/stores/shortcuts.ts:36`.
- Frontend tests run with `vitest run` through `pnpm test` (`package.json:17`). Pure modules sit beside tests, for example `imagePlacement.ts` and `imagePlacement.test.ts`.
- WebKitGTK 2.50.4 spike: `typeof ImageDecoder` is `"undefined"`, and `createImageBitmap` on a GIF Blob returns one static bitmap. In a `Gtk.Window` on X11, iconify set `document.hidden` to `true` and fired `visibilitychange`, but a deiconify left `document.hidden` `true` for 3 s with no `visible` event. The document signal alone cannot restart the animation (see design.md).

## Execution order

1. Backend Red tests in `image_fetch_tests.rs`: kind 2 layout, delays, still GIF stays kind 1, frame cap, byte cap, decoder failure falls back to kind 1, disposal and partial-frame GIF.
2. Backend Green in `image_fetch.rs`.
3. Frontend Red tests: `gifClock.test.ts`, kind 2 header, size and `onDrop` in `imageCache.test.ts`.
4. Frontend Green: `gifClock.ts`, `imageCache.ts`.
5. Seam Red tests: `gifPlayer.test.ts`, `entryLifecycle.test.ts`, `imageSelection.test.ts`, `windowShown.test.ts`, `animatedBitmap.test.ts`.
6. Seam Green: `gifPlayer.ts`, `entryLifecycle.ts`, `imageSelection.ts`, `windowShown.ts`, `animatedBitmap.ts`, then the `terminalService.ts` wiring.
7. Verification and the manual walk.

## Per-section plan

### Backend (`src-tauri/src/terminal/image_fetch.rs`)

- Add `KIND_ANIMATED: u8 = 2`, `MAX_ANIMATION_FRAMES: usize = 1000`.
- In the `EncodedFile` arm, when the bytes start with a GIF magic, call `decode_gif_frames`. It returns `Some(frames_and_delays)` for two or more frames. It returns `None` for one frame, for more than `MAX_ANIMATION_FRAMES` frames, for a running total of (w × h × 4 + 4) × frames above `MAX_DECODED_BYTES`, and for any decoder error. `None` falls through to today's kind 1 path.
- Before decoding, read the logical-screen size from `GifDecoder::dimensions()` (the constructor reads only the header). When 2 × (w × h × 4 + 4) exceeds `MAX_DECODED_BYTES`, return `None` with no frame decoded. Then call `set_limits` with `MAX_DECODER_WORK_BYTES` before `into_frames`, because `GifDecoder::new` uses `Limits::no_limits()` (`image-0.24.9/src/codecs/gif.rs:63`).
- Pull at most two frames to classify a still GIF. With one frame, return `None` and serve kind 1.
- Count on the running total only. Stop at the first frame that crosses a limit. Do not pre-count frames: the `gif` crate decodes LZW to skip a frame, so a count pass costs a full decode.
- Pack kind 2 as: frame count u32 LE, N frames of w × h × 4 RGBA bytes, then N delays u32 LE in milliseconds. Append frames to one `Vec` as they decode and write the count at the front at the end, so no frame is copied a second time and no pre-count pass is needed. The delays follow the frames, at offset 13 + N × w × h × 4 in the payload. Convert each `image::Delay` with `numer_denom_ms` and round up.
- Only a failure to read the dimensions returns `UnsupportedFormat`, as today.
- Do not hold the PTY maps while decoding: `payload_for_bounded` already guarantees this.

### Frontend cache (`src/components/terminal/imageCache.ts`)

- Widen `ImageHeader.kind` to `0 | 1 | 2` and parse it explicitly.
- Add `headerFrameCount(header)` and `headerSize(header)` using `DataView` for the count. `headerSize` returns (width × height × 4 + 4) × N for kind 2 and width × height × 4 otherwise. Use it at line 220.
- A frame count of 0 or above 1000, or a body whose length differs from 4 + 4N + N × w × h × 4, ends the entry as `dead`.
- Add the optional `onDrop(hash)` option. Call it from `evictFor`, `releaseAll`, `dispose` and the decode-failure path, once per dropped ready or reserved hash.

### Scheduler (`src/components/terminal/gifClock.ts`, new, pure)

- `normalizeDelay(ms)`: 10 ms or less returns 100.
- `advance(state, delays, now)`: returns `{ frame: (frame + 1) % N, due: max(state.due + delays[frame], now) }`. Note `due` moves by the delay of the frame just shown.
- `rebase(state, delays, now)`: returns `{ frame: state.frame, due: now + delays[state.frame] }`, used on resume.

### Player (`src/components/terminal/gifPlayer.ts`, new)

- Per-hash state `{ frame, due, timer }`. Takes injected `now`, `setTimeout`, `clearTimeout`, `shouldRun(hash)` and `onFrame(hash)`.
- `start(hash, delays)` is idempotent: while a timer is pending, or while the tick's own repaint calls it, it does nothing. It rebases `due` only when it creates or restarts a stopped timer.
- `stop(hash)` clears the timer and keeps the frame. `forget(hash)` clears the timer and deletes the state. `stopAll()` stops every hash. `frameOf(hash)` returns the frame, 0 when unknown.
- A tick calls `shouldRun`. When it is false the player stops the hash. Otherwise it advances, then calls `onFrame`, then schedules the next tick.

### Animated bitmap (`src/components/terminal/animatedBitmap.ts`, new)

- `decodeAnimated(header, createBitmap)` slices each frame as a `Uint8ClampedArray` view starting after the 4-byte count, reads the delays after the last frame with `DataView`, and decodes all frames with `Promise.allSettled`.
- When any frame is rejected, close every fulfilled bitmap, then reject. On success return `{ width, height, frames, delays, close() }`.

### Selection seam (`src/components/terminal/imageSelection.ts`, new)

- Move the row loop of `paintSelection` into `paintSelectionRows(entry, rows)`, which tints only the given display rows. `paintSelection(entry)` calls it with all rows, so other callers keep their behavior.
- `repaintImageRows` calls `paintSelectionRows(entry, repaintedRows)`, and calls `paintCursor` only when the cursor row is among them. `paintCursor` fills opaquely, so a skipped call is safe.

### Lifecycle seam (`src/components/terminal/entryLifecycle.ts`, new)

- `hideResources(entry)` stops all animations and calls `images.releaseAll()`. `disposeResources(entry)` stops all animations and calls `images.dispose()`. Each takes the narrow shape `{ images, animations }`, so a test needs no canvas.
- `hideEntry`, `setRegionVisible(false)`, `destroy` and `dropShellEntry` call these instead of calling the cache directly.

### Window seam (`src/components/terminal/windowShown.ts`, new)

- `createWindowShown(deps)` keeps one flag. `visibilitychange` to hidden sets it false, and to visible sets it true. A Tauri `onFocusChanged` or `onResized` event reads `isMinimized()`: not minimized sets it true even when `document.hidden` still reads true, minimized sets it false. It notifies listeners on a change to true. Dependencies are injected for tests.

### Service (`src/components/terminal/terminalService.ts`)

- Each `Entry` gets an `animations` player. `shouldRun(hash)` checks: `entry.rowsByHash.has(hash)`, container shown, region not hidden, active id matches, and the window flag is true. `onFrame(hash)` calls `repaintImageRows(entry, hash)`.
- The cache's `onDrop` calls `animations.forget(hash)`.
- The `decode` callback calls `decodeAnimated` for kind 2.
- `drawImageRuns` draws `bitmap.frames[animations.frameOf(hash)]` for an animated bitmap and calls `animations.start`. It stays correct when called from the tick's own repaint.
- `applyUpdate` stops a hash that left `rowsByHash`.
- On a window shown notification, repaint the animated hashes of shown entries.

## Per-phase risk

- Backend decode: disposal methods and partial frames. Mitigation: a Red test with a hand-built GIF (frame 2 smaller than the canvas, disposal "restore to background") compared with the expected composited pixels. If `image` 0.24 composes wrongly, composite from the raw `gif` crate frames, which `image` already depends on.
- Backend memory: the decoder holds the canvas, a frame and the output while the payload grows. Mitigation: the 2-frame pre-check keeps a one-image allocation under the cap, `set_limits` bounds the decoder, the payload is one growing `Vec` with no second copy, and decoding stops at the first limit crossed.
- Decoder strictness: the `gif` crate rejects some files WebKit shows. Mitigation: every decoder failure falls back to kind 1 (except a GIF that only lacks its trailer, which animates its complete frames), and a still-falling GIF is remembered by hash so it is decoded once, with tests for a truncated GIF and an oversized frame.
- Cache size mismatch: the size reserved at fetch must equal what a drop releases. Mitigation: a test that fills the cache with animations and checks `bytes()` returns to 0 after `releaseAll`.
- Player state growth and timer leaks. Mitigation: `onDrop` calls `forget`, and tests assert an empty state map and zero pending timers after drops, `stopAll`, `hideResources` and `disposeResources`.
- Hidden window: `document.hidden` stops the animation but may not restart it. Mitigation: the window flag also follows the Tauri focus and resize events, and every draw starts the player. Verify in the manual walk on X11 and, if available, Wayland.
- Frame leak on a partial decode failure. Mitigation: `allSettled` plus closing fulfilled bitmaps, with a test.
- Selection and cursor build-up. Mitigation: the row-scoped selection repaint and a pixel test.
