## 1. Backend GIF frames (kind 2)

- [x] 1.1 Test (Red): in `src-tauri/src/terminal/image_fetch_tests.rs`, cover "Fetch an animated GIF" (kind 2, width, height, frame count 3, 3 × 12288 frame bytes, then delays 100, 200, 300), "JPEG and GIF stay encoded", "An oversized animation falls back to kind 1", "Too many frames fall back to kind 1" (1001 frames, decoding stops after frame 1001), "A GIF the decoder rejects falls back to kind 1" (truncated file and a 3600x3600 frame, no error), "Animation decodes share the decode slots", a 2000x2000 still GIF served as kind 1 with no frame decoded, a 64x48 still GIF that decodes at most its first frame, and a partial-frame GIF with disposal "restore to background" matching the expected composited pixels
- [x] 1.2 Add `KIND_ANIMATED = 2`, `MAX_ANIMATION_FRAMES = 1000` and `decode_gif_frames` in `src-tauri/src/terminal/image_fetch.rs`: read the dimensions and return `None` when 2 × (w × h × 4 + 4) exceeds the cap, call `set_limits` with `MAX_DECODER_WORK_BYTES`, decode with `image::codecs::gif::GifDecoder`, pull at most two frames for a still GIF, stop at the first frame that crosses 1000 frames or 100,000,000 bytes of (w × h × 4 + 4) × frames, no pre-count pass, return `None` on any decoder error
- [x] 1.3 Branch `payload_for` for GIF magic: kind 2 for two or more frames, kind 1 for one frame, for `None`, and for a failed decode; only a dimension failure returns `UnsupportedFormat`
- [x] 1.4 Pack kind 2 as frame count u32 LE, N RGBA frames, then N delays u32 LE in ms, appending frames to one `Vec` as they decode

## 2. Frame clock

- [x] 2.1 Test (Red): `src/components/terminal/gifClock.test.ts` for delays of 100, 200, 300 ms: `advance` returns frames 1, 2, 0 with `due` moving by the delay of the frame shown; a late tick gives `due = now`, not a burst; `rebase` keeps the frame and sets `due = now + delay`; a delay of 10 ms or less normalizes to 100
- [x] 2.2 Create `src/components/terminal/gifClock.ts` with `normalizeDelay`, `advance` and `rebase`

## 3. Cache header, size and drop callback

- [x] 3.1 Test (Red): in `src/components/terminal/imageCache.test.ts`, a kind 2 header parses its frame count and its trailing delays with `DataView` (the delays sit at an unaligned offset); the reserved size is (width × height × 4 + 4) × N; "Animation frames count toward the budget"; "An evicted animation releases all its frames" with `bytes()` back to 0 after `releaseAll`; a count of 0 or 1001, or a body of the wrong length, ends `dead`; `onDrop` fires once per hash from `evictFor`, `releaseAll`, `dispose` and a failed decode
- [x] 3.2 Widen `ImageHeader.kind` to `0 | 1 | 2` and add `headerFrameCount` and `headerSize` in `src/components/terminal/imageCache.ts`
- [x] 3.3 Use `headerSize` for the reserved size in `onFetched`, and validate the count and body length
- [x] 3.4 Add the optional `onDrop(hash)` option and call it from `evictFor`, `releaseAll`, `dispose` and the decode-failure path

## 4. Animated bitmap

- [x] 4.1 Test (Red): `src/components/terminal/animatedBitmap.test.ts` with a fake `createBitmap`: all frames resolve and the result closes every frame; one frame rejects while the others resolve later, and every resolved bitmap is closed and the result rejects (no leak)
- [x] 4.2 Create `src/components/terminal/animatedBitmap.ts` with `decodeAnimated` using `Promise.allSettled`

## 5. Player

- [x] 5.1 Test (Red): `src/components/terminal/gifPlayer.test.ts` with an injected clock for "A GIF animates with its frame timings" (frames 1, 2, 3, 1 at 100, 300, 600 ms), "A pause does not burst frames", "The animation stops when the image leaves the viewport" (resume keeps the frame), `start` called twice and `start` called from inside `onFrame` leave exactly one timer, `forget` empties the state map, zero pending timers after `stopAll`
- [x] 5.2 Create `src/components/terminal/gifPlayer.ts`: per-hash `{ frame, due, timer }`, idempotent `start`, `stop`, `forget`, `stopAll`, `frameOf`, a `shouldRun` check on each tick

## 6. Row-scoped repaint and lifecycle seams

- [x] 6.1 Test (Red): `src/components/terminal/imageSelection.test.ts` with a recording 2D context for "Selection tint does not accumulate" (rows 2 to 10 selected, GIF on rows 4 to 7, 100 repaints, rows 2, 3 and 8 to 10 draw no selection fill after the first paint) and "A frame change repaints only the covered rows" (rows 4 to 7 of 24)
- [x] 6.2 Create `src/components/terminal/imageSelection.ts` with `paintSelectionRows(entry, rows)`, make `paintSelection` call it for all rows, and make `repaintImageRows` use it plus `paintCursor` only on a cursor row that repainted
- [x] 6.3 Test (Red): `src/components/terminal/entryLifecycle.test.ts` for "The animation stops when the terminal is hidden": `hideResources` and `disposeResources` each clear all timers and release or dispose the cache; plus the quake close path through `setRegionVisible(false)` using the same helper
- [x] 6.4 Create `src/components/terminal/entryLifecycle.ts` and call it from `hideEntry`, `setRegionVisible(false)`, `destroy` and `dropShellEntry` in `terminalService.ts`

## 7. Window visibility

- [x] 7.1 Test (Red): `src/components/terminal/windowShown.test.ts` with injected deps for "The animation stops when the window is hidden": `document.hidden` true clears the flag; minimized from the Tauri window clears it; a focus or resize event with a non-minimized window sets it and notifies once; `visibilitychange` to hidden clears it; a deiconify with `document.hidden` stuck true, then a focus or resize event with `isMinimized()` false, sets it true; a Tauri event with the window minimized clears it
- [x] 7.2 Create `src/components/terminal/windowShown.ts` using `visibilitychange`, `getCurrentWindow().onFocusChanged`, `onResized` and `isMinimized`

## 8. Canvas wiring

- [x] 8.1 Build the per-entry `animations` player in `terminalService.ts` with `shouldRun` (rows reference the hash, container shown, region visible, entry active, window shown) and `onFrame` calling `repaintImageRows`
- [x] 8.2 Call `decodeAnimated` for kind 2 in the `decode` callback, and call `animations.forget` from the cache's `onDrop`
- [x] 8.3 Draw `frames[frameOf(hash)]` in `drawImageRuns` and call `animations.start`
- [x] 8.4 Stop a hash that leaves `rowsByHash` in `applyUpdate`, and repaint animated hashes of shown entries when the window flag turns true

## 9. Verification

- [x] 9.1 `cd src-tauri && cargo clippy -- -D warnings && cargo test && cargo fmt --check` with `CARGO_TARGET_DIR` set to the shared target directory
- [x] 9.2 `npx tsc --noEmit`
- [x] 9.3 `pnpm test`
- [x] 9.4 `openspec validate animated-gif-canvas`
- [x] 9.5 Comment audit: every added comment states a WHY, and `git diff -U0 <base> | grep -nE '^\+\s*(#|//|/\*|\*)'` shows nothing that restates the code
- [ ] 9.6 Manual: send a 3-frame GIF with `chafa -f iterm` or `imgcat` in a session terminal and confirm it animates with its timings
- [ ] 9.7 Manual: open the quake overlay, send the same GIF, and confirm it animates there
- [ ] 9.8 Manual: scroll the GIF out of the viewport, confirm CPU settles, scroll back, and confirm it resumes
- [ ] 9.9 Manual: select text across rows around the GIF, let it run 30 s, and confirm the tint on rows outside the GIF does not darken
- [ ] 9.10 Manual: switch to another session, close the quake overlay, and minimize then restore the window, and confirm the animation stops each time and restarts when shown; after restoring the window, measure the frame cadence over 10 s against the GIF's delays, because WebKit may throttle page timers while `document.hidden` stays true
- [ ] 9.11 Manual: send a still GIF, a GIF cut in the middle of a frame and a PNG and confirm they draw as before, the cut one showing its first frame; a GIF with only its trailer removed animates
