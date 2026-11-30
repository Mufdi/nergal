# Implementation Plan: animated-gif-canvas

> Grounded in the current codebase, symbols verified 2026-11-30. Behaviour (not just symbol existence) verified for the load-bearing claims below.

## Verified codebase facts (do not re-assume)

- `payload_for` serves an `EncodedFile` as kind 1 when `is_allowed_encoding` matches PNG, JPEG or GIF magic: `src-tauri/src/terminal/image_fetch.rs:118`, `:190`. It calls `data.dimensions()` for the header size.
- `pack(kind, width, height, body)` writes the 9-byte header (kind u8, width u32 LE, height u32 LE): `src-tauri/src/terminal/image_fetch.rs:147`. Constants `KIND_RGBA` and `KIND_ENCODED` sit at `:8` and `:9`.
- `payload_for_bounded` takes one of `DECODE_PERMITS = 2` slots and runs `payload_for` in `spawn_blocking`: `src-tauri/src/terminal/image_fetch.rs:26`, `:16`. A GIF decode inside `payload_for` therefore holds a slot automatically.
- `MAX_DECODED_BYTES = 100_000_000` is wezterm's per-image cap: `src-tauri/src/terminal/image_fetch.rs:12`. `decode_with` already refuses width × height × 4 above it at `:173`.
- The `image` crate is `0.24.9` with default features (`image = "0.24"` at `src-tauri/Cargo.toml:15`), and `Cargo.lock` already holds the `gif` crate. No Cargo change is needed. The existing GIF test fixture is `gif_64x48` at `src-tauri/src/terminal/image_fetch_tests.rs:123`, and the kind 1 GIF test is at `:211`.
- The frontend header parser is `parseImageHeader` (`src/components/terminal/imageCache.ts:39`). `kind` is typed `0 | 1` at `:10` and read as `getUint8(0) === 0 ? 0 : 1`, so kind 2 would read as 1 today.
- `CachedBitmap` is `{ width, height, close() }` (`imageCache.ts:17`). The cache is generic over it, so an `AnimatedBitmap` fits without cache changes beyond the size.
- The cache size is `header.width * header.height * 4` at `imageCache.ts:220`, in `onFetched` (`:204`). It is reserved before the decode starts, and `evictFor` (`:97`) and `overCeiling` (`:114`) use it.
- `releaseAll` (`imageCache.ts:280`) and `dispose` (`:292`) close every ready bitmap. Both call `bitmap.close()`, so an animated bitmap's `close()` releases all frames.
- The decode callback picks `createImageBitmap(new ImageData(...))` for kind 0 and `createImageBitmap(headerBlob(header), ...)` otherwise: `src/components/terminal/terminalService.ts:452`. `onReady` calls `repaintImageRows` at `:459`.
- `repaintImageRows(entry, hash)` repaints only `entry.rowsByHash.get(hash)` rows, then repaints the selection and the cursor: `terminalService.ts:1524`.
- `drawImageRuns` returns early when the container is `display: none`, the region is hidden, or the entry is not the active one for its region: `terminalService.ts:1506`. It calls `images.get(hash)` and `images.touch(hash)` per run.
- `rowsByHash` is rebuilt from `rowImages` on each grid update with images and passed to `images.setVisible`: `terminalService.ts:1382`. A hash missing from `rowsByHash` means no painted row references it.
- Hide paths: `hideEntry` (`terminalService.ts:278`) and `setRegionVisible` (`:263`) call `images.releaseAll()`. `destroy` (`:556`) and `dropShellEntry` (`:572`) call `images.dispose()`. `setRegionVisible(visible)` calls `paintAll` (`:1428`) on show.
- The quake region uses `Region = "quake"` and the same `Entry` and cache as the main terminal (`terminalService.ts:56`, `:145`), so one frontend mechanism covers both.
- No `visibilitychange` or `document.hidden` handler exists in `terminalService.ts`.
- Frontend tests run with `vitest run` through `pnpm test` (`package.json:17`). Pure modules sit beside tests, for example `imagePlacement.ts` and `imagePlacement.test.ts`.
- WebKitGTK 2.50.4: `typeof ImageDecoder` is `"undefined"`, and `createImageBitmap` on a GIF Blob returns one static bitmap (see design.md, spike evidence).

## Execution order

1. Backend Red tests in `image_fetch_tests.rs`: kind 2 layout, delays, still GIF stays kind 1, oversize falls back to kind 1, disposal and partial-frame GIF, undecodable GIF errors.
2. Backend Green in `image_fetch.rs`: `KIND_ANIMATED = 2`, a `decode_gif_frames` function, the branch in `payload_for`.
3. Frontend Red tests: `gifClock.test.ts`, kind 2 header parse and frame-aware size in `imageCache.test.ts`.
4. Frontend Green: `gifClock.ts`, `imageCache.ts` header and size.
5. Service Red tests for timer lifecycle (logic extracted to a testable `gifPlayer.ts` that takes injected clock and callbacks).
6. Service Green: `AnimatedBitmap` decode in the `decode` callback, player wiring in `terminalService.ts`, stop and resume hooks.
7. Verification and the manual walk.

## Per-section plan

### Backend (`src-tauri/src/terminal/image_fetch.rs`)

- Add `KIND_ANIMATED: u8 = 2`.
- In the `EncodedFile` arm, when the bytes start with a GIF magic, call `decode_gif_frames`. It returns `Some((w, h, delays, frames))` for two or more frames, and `None` for one frame or for a total above `MAX_DECODED_BYTES`.
- `decode_gif_frames` reads the logical screen size first, and refuses before decoding when width × height × 4 × frame count could exceed the cap. Count frames with a cheap pass, or stop decoding once the running byte total passes the cap.
- Pack kind 2 as: frame count u32 LE, N delays u32 LE in milliseconds, N frames of w × h × 4 RGBA bytes. Convert each `image::Delay` with `numer_denom_ms` and round up.
- A decode error on a GIF that passed the magic check returns `UnsupportedFormat`.
- Reuse `pack`, extending it or adding `pack_animated`. Do not hold the PTY maps while decoding: `payload_for_bounded` already guarantees this.

### Frontend cache (`src/components/terminal/imageCache.ts`)

- Widen `ImageHeader.kind` to `0 | 1 | 2` and parse it explicitly.
- Add `headerFrameCount(header)` that reads the u32 at body offset 0, and `headerSize(header)` that returns width × height × 4 × N for kind 2 and width × height × 4 otherwise. Use it at line 220.
- Guard against a header whose frame count does not match the body length: treat it as a decode failure (`dead`).

### Scheduler (`src/components/terminal/gifClock.ts`, new, pure)

- `normalizeDelay(ms)`: 10 ms or less returns 100.
- `frameAt(delays, elapsedMs)`: the frame index inside the loop.
- `nextDeadline(delays, frame, now)`: absolute time of the next frame change.

### Player (`src/components/terminal/gifPlayer.ts`, new)

- Holds per-hash state `{ frame, due, timer }`. Takes injected `now`, `setTimeout`, `clearTimeout`, `shouldRun(hash)` and `onFrame(hash)`.
- `start(hash, delays)`, `stop(hash)`, `stopAll()`, `frameOf(hash)`. A tick calls `shouldRun`; when it is false the player clears the timer and keeps the frame index.

### Service (`src/components/terminal/terminalService.ts`)

- The `decode` callback builds an `AnimatedBitmap` for kind 2: `Promise.all` of `createImageBitmap(new ImageData(frame, w, h))`. If any frame fails, close the others and reject.
- `drawImageRuns` draws `bitmap.frames[player.frameOf(hash)]` for an `AnimatedBitmap`, and starts the player for the hash on the first draw.
- `shouldRun(hash)` checks: `entry.rowsByHash.has(hash)`, container shown, region not hidden, active id matches, `!document.hidden`.
- `onFrame(hash)` calls `repaintImageRows(entry, hash)`.
- Clear timers in `hideEntry`, `setRegionVisible(false)`, `destroy` and `dropShellEntry`. Stop a hash when `applyUpdate` removes it from `rowsByHash`.
- Add one `visibilitychange` listener that repaints animated hashes of shown entries when the document becomes visible.
- `AnimatedBitmap.close()` closes all frames, so the cache's existing `releaseAll` and eviction work as is. The player's `stop(hash)` runs when the cache drops the hash.

## Per-phase risk

- Backend decode: disposal methods and partial frames. Mitigation: a Red test with a hand-built GIF (frame 2 smaller than the canvas, disposal "restore to background") compared with the expected composited pixels. If `image` 0.24 composes wrongly, composite in `decode_gif_frames` from the raw `gif` crate frames, which `image` already depends on.
- Backend memory: N frames plus the packed copy peak above the final size. Mitigation: pack frames straight into one pre-sized buffer and abort once the running total passes the cap.
- Cache size mismatch: the size reserved at fetch must equal what `close` releases. Mitigation: a test that fills the cache with animations and checks `bytes()` returns to 0 after `releaseAll`.
- Timer leaks: a hash left running after its terminal closes. Mitigation: player tests assert zero pending timers after `stopAll`, and `destroy` and `dropShellEntry` call it.
- Hidden window: `visibilitychange` may not fire inside WebKitGTK when the window is minimized. Mitigation: the tick also checks `document.hidden`, so a stale timer stops itself at the next tick. Verify in the manual walk.
- Cursor and selection flicker on repaint: reuse `repaintImageRows`, which repaints both after the rows.
