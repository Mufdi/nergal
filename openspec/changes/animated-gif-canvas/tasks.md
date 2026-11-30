## 1. Backend GIF frames (kind 2)

- [ ] 1.1 Test (Red): in `src-tauri/src/terminal/image_fetch_tests.rs`, cover the scenarios "Fetch an animated GIF" (kind 2, width, height, frame count 3, delays 100, 200, 300, 3 × 12288 bytes), "JPEG and still GIF stay encoded", "An oversized animation falls back to kind 1", "Animation decodes share the decode slots", an undecodable GIF returning an error, and a partial-frame GIF with disposal "restore to background" matching the expected composited pixels
- [ ] 1.2 Add `KIND_ANIMATED = 2` and `decode_gif_frames` in `src-tauri/src/terminal/image_fetch.rs`: decode with `image::codecs::gif::GifDecoder`, refuse over `MAX_DECODED_BYTES` in total, return `None` for a single frame
- [ ] 1.3 Branch `payload_for` for GIF magic: kind 2 for two or more frames, kind 1 for one frame or over the cap, `UnsupportedFormat` for a decode error
- [ ] 1.4 Pack kind 2 as frame count u32 LE, N delays u32 LE in ms, N RGBA frames, into one pre-sized buffer

## 2. Frame clock

- [ ] 2.1 Test (Red): `src/components/terminal/gifClock.test.ts` for delays of 100, 200, 300 ms: frame at 0, 100, 300, 600 ms elapsed returns 0, 1, 2, 0; a delay of 10 ms or less normalizes to 100; the next deadline is absolute
- [ ] 2.2 Create `src/components/terminal/gifClock.ts` with `normalizeDelay`, `frameAt` and `nextDeadline`

## 3. Cache header and size

- [ ] 3.1 Test (Red): in `src/components/terminal/imageCache.test.ts`, a kind 2 header parses with its frame count; the reserved size is width × height × 4 × N; "Animation frames count toward the budget"; "An evicted animation releases all its frames" with `bytes()` back to 0 after `releaseAll`; a header whose frame count mismatches the body length ends `dead`
- [ ] 3.2 Widen `ImageHeader.kind` to `0 | 1 | 2` and add `headerFrameCount` and `headerSize` in `src/components/terminal/imageCache.ts`
- [ ] 3.3 Use `headerSize` for the reserved size in `onFetched`

## 4. Player and canvas

- [ ] 4.1 Test (Red): `src/components/terminal/gifPlayer.test.ts` with an injected clock for "A GIF animates with its frame timings", "The animation stops when the image leaves the viewport" (resume keeps the frame), "The animation stops when the terminal is hidden", "The animation stops when the window is hidden", "A still GIF keeps today's behavior" (no timer), and zero pending timers after `stopAll`
- [ ] 4.2 Create `src/components/terminal/gifPlayer.ts`: per-hash state, absolute deadlines, `shouldRun` check on each tick, injected clock and callbacks
- [ ] 4.3 Build an `AnimatedBitmap` for kind 2 in the `decode` callback of `terminalService.ts`: `Promise.all` over frames, close all frames if one fails
- [ ] 4.4 Draw the current frame in `drawImageRuns` and start the player on first draw
- [ ] 4.5 Wire `shouldRun` (rows reference the hash, container shown, region visible, entry active, document visible) and `onFrame` to `repaintImageRows`
- [ ] 4.6 Clear timers in `hideEntry`, `setRegionVisible(false)`, `destroy` and `dropShellEntry`, stop a hash that leaves `rowsByHash`, and add the `visibilitychange` resume listener
- [ ] 4.7 Test (Red): "A frame change repaints only the covered rows" with a fake entry that records `paintRow` rows, covering rows 4 to 7 of 24, then make it pass

## 5. Verification

- [ ] 5.1 `cd src-tauri && cargo clippy -- -D warnings && cargo test && cargo fmt --check` with `CARGO_TARGET_DIR` set to the shared target directory
- [ ] 5.2 `npx tsc --noEmit`
- [ ] 5.3 `pnpm test`
- [ ] 5.4 `openspec validate animated-gif-canvas`
- [ ] 5.5 Comment audit: every added comment states a WHY, and `git diff -U0 <base> | grep -nE '^\+\s*(#|//|/\*|\*)'` shows nothing that restates the code
- [ ] 5.6 Manual: send a 3-frame GIF with `chafa -f iterm` or `imgcat` in a session terminal and confirm it animates with its timings
- [ ] 5.7 Manual: open the quake overlay, send the same GIF, and confirm it animates there
- [ ] 5.8 Manual: scroll the GIF out of the viewport, confirm CPU settles, scroll back, and confirm it resumes
- [ ] 5.9 Manual: switch to another session, close the quake overlay, and minimize the window, and confirm the animation stops each time and resumes when shown
- [ ] 5.10 Manual: send a still GIF and a PNG and confirm they draw as before
