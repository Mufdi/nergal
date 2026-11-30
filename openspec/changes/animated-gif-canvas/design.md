## Context

The canvas terminal draws iTerm2, sixel and kitty images from a per-terminal image cache (`src/components/terminal/imageCache.ts`). The backend serves image bytes through `terminal_image`. A GIF is served as kind 1 (encoded file) and WebKit decodes only its first frame through `createImageBitmap`. The cache holds 256 MB of decoded data and refuses new decodes at 512 MB.

wezterm keeps the GIF as `ImageDataType::EncodedFile`, so no animation data reaches Nergal except the file bytes. The animation therefore needs a decoder and a scheduler in Nergal.

### Spike evidence (2026-11-30)

- The app runs on WebKitGTK 2.50.4 (`libwebkit2gtk-4.1-0` 2.50.4-0ubuntu0.22.04.1).
- A test page loaded in a real `WebKit2.WebView` (gi, WebKit2 4.0 API, same engine build) reported `typeof ImageDecoder` as `"undefined"` and `typeof VideoDecoder` as `"function"`.
- `ImageDecoder.isTypeSupported('image/gif')` therefore cannot run. WebCodecs `ImageDecoder` is absent.
- `createImageBitmap` on a 2-frame GIF Blob returned a 1x1 bitmap: one static image, no frame access.
- `VideoDecoder` does not decode GIF, so it does not help.

## Goals / Non-Goals

**Goals:**
- Animate GIFs with their frame timings in the main terminal and in quake shells.
- Repaint only covered rows, and stop on viewport exit, hidden terminal and hidden window.
- Count frames toward the existing image caps.
- Add no dependency.

**Non-Goals:**
- Animated PNG, WebP or kitty animation frames.
- Honoring the GIF loop count: the animation loops forever, as most terminals do.
- Pausing or controlling playback from the UI.

## Decisions

### Decision 1: Decode frames in the backend and serve payload kind 2

The backend decodes a multi-frame GIF with `image::codecs::gif::GifDecoder` and `AnimationDecoder::into_frames`. It sends the frame count, the delays in milliseconds and the full-canvas RGBA frames. The frontend turns each frame into an `ImageBitmap` with `createImageBitmap(new ImageData(...))`, the same call it uses for kind 0.

Alternatives considered:
- **WebCodecs `ImageDecoder`.** It is the cleanest fit, but the spike shows the API is absent in WebKitGTK 2.50.4. Rejected on evidence.
- **A JS GIF decoder npm package (gifuct-js, omggif).** It works in the webview and skips the larger payload. It adds a dependency that parses untrusted bytes in the renderer, and it duplicates a decoder the backend already has. Adding it needs user approval, and it is not needed.
- **Backend decode to wezterm `AnimRgba8`.** wezterm never draws it for us, because the canvas draws images. The frontend would still need the frames, so this adds a conversion without removing any frontend work.
- **A first-frame fallback only.** The user rejected interim patches for the animation.

The payload is larger than the GIF file. Four limits bound it:
- At most 1000 frames. Without it, a 1x1 GIF would fit about 25 million frames in the byte cap, and the frontend would make 25 million `createImageBitmap` calls.
- At most 100,000,000 bytes for frames plus delays: (width × height × 4 + 4) × N. The 4 bytes per frame are the delay.
- The 2 decode slots in `image_fetch.rs`.
- A pre-check before any frame decodes: when 2 × (w × h × 4 + 4) exceeds the cap, the GIF cannot be a valid animation, so it is served as kind 1 with no decode. Without it, `GifDecoder::new` uses `Limits::no_limits()` (`image-0.24.9/src/codecs/gif.rs:63`) and the first frame would allocate the canvas, the frame and the output, about 250 MB per slot. The decoder also gets `set_limits` with `MAX_DECODER_WORK_BYTES`, as `decode_with` does.

A still GIF does not get a full decode. The decoder reads the first frame and then asks for a second. With one frame it stops and the backend serves the file as kind 1, as today.

The payload layout is: frame count, then the frames, then the delays. Delays come last so the backend appends frames to one growing buffer as it decodes, with no pre-count and no second copy. The decoder checks both limits on a running total and stops at the first frame that crosses one. It does not pre-count frames: the `gif` crate decodes the LZW data to skip a frame, so a counting pass costs as much as the decode.

### Decision 2: Frame scheduling in a pure module

`gifClock.ts` holds pure functions: normalize delays (10 ms or less becomes 100 ms, the browser convention), and `advance(state, delays, now)`. The state is `{ frame, due }`. Advancing moves to the next frame and sets `due = max(prevDue + delay, now)`. A slow paint therefore does not drift the animation, and a long pause cannot produce a burst of late frames. On resume the player rebases `due` to `now + delay(frame)` and keeps the frame index. There is no elapsed-time lookup, because the frame index is the single source of truth.

Alternatives considered:
- **A `requestAnimationFrame` loop for all images.** It repaints at 60 Hz even when the next frame is 100 ms away. Rejected for wasted wakeups.
- **A shared global timer across terminals.** It couples the main and quake terminals. Rejected, because each terminal already owns its cache and visibility state.

On each timer tick the service advances the frame and calls `repaintImageRows`, which repaints only the rows in `rowsByHash` for that hash, then reselects and redraws the cursor. The next tick is scheduled only if the animation may still run.

### Decision 3: Stop conditions are checked at the tick and at the events

An animation runs only while all of these hold: a painted row references its hash, the terminal's container is shown, the region is not hidden, the terminal is the active one for its region, and `document.hidden` is false. The tick re-checks these. The hide paths (`hideEntry`, `setRegionVisible`, `destroy`, `dropShellEntry`) also clear the timers. The frame index is kept per hash while the bitmaps stay cached, so a scroll-off or a window pause resumes where it stopped. A hide releases the bitmaps, and the cache's drop callback forgets the index, so playback restarts at frame 1 after a hide.

**Hidden window.** A spike in a real `WebKit2.WebView` inside a `Gtk.Window` on X11 (WebKitGTK 2.50.4) iconified the window. `document.hidden` became `true` and one `visibilitychange` event fired (`hidden`). After a deiconify, `document.hidden` stayed `true` for 3 s and no `visible` event arrived. So the document signal reliably stops the animation but does not reliably restart it. It also says nothing about a window under another window, or about Wayland.

The design therefore adds a Tauri fallback. `getCurrentWindow()` (already used in `src/lib/notifications.ts`) offers `onFocusChanged` and `onResized`. A small `windowShown.ts` keeps one flag. The rules are: `visibilitychange` to hidden sets it false. A Tauri window event (`onFocusChanged` or `onResized`) with `isMinimized()` false sets it true, even when `document.hidden` still reads true, because the spike showed that value can stick. A Tauri event with the window minimized sets it false. A `visibilitychange` to visible sets it true. A change to true repaints the animated hashes of shown entries, which restarts their timers. Every normal draw also starts the player, so any grid update restarts a stopped animation as a last resort.

Alternative considered: poll `isMinimized()` on a timer. Rejected, because it wakes the app while it is idle.

### Decision 4: One cache entry per animation, sized by frames

The cache entry holds an `AnimatedBitmap` with `frames`, `delays`, `width`, `height` and `close()`. `onFetched` reads the frame count from the kind 2 header body and reserves (width × height × 4 + 4) × N before it decodes. A count above 1000 or a body of the wrong length ends the entry as `dead`. Eviction, the ceiling and `releaseAll` treat the entry as one unit, and `close()` closes every frame.

The cache gains an optional `onDrop(hash)` callback. It fires from `evictFor`, `releaseAll`, `dispose` and the decode-failure path, so the player calls `forget(hash)` and its state map cannot outgrow the cache.

The frontend decodes frames with `Promise.allSettled`. When any frame fails, it closes every bitmap that did resolve, then rejects. `Promise.all` would reject at the first failure and leak the frames still resolving.

Alternative considered: one cache entry per frame. It would let the LRU drop single frames, and it would break the draw loop whenever a frame is missing. Rejected.

### Decision 5: Fallbacks keep today's behavior

A GIF with one frame stays kind 1. A GIF with more than 1000 frames, or a total above 100,000,000 bytes, is served as kind 1, so the first frame shows. Any decoder failure also serves kind 1. The `gif` crate has its own per-frame memory limit, 50 MB by default. A 3600x3600 frame that wezterm accepts can fail there. A truncated GIF that WebKit tolerates can fail there too: when only the trailer is missing and two or more frames decoded, those frames are served as kind 2; a cut inside a block keeps kind 1, because the decoder reports both the same way and the byte walk tells them apart. A GIF that fell back to kind 1 is remembered by content hash (256 at most) so a refetch skips the decode. Today's first-frame behavior is the floor, never an error. Only a failure to read the GIF dimensions returns an error, as today.

```mermaid
flowchart LR
  A[OSC 1337 GIF] --> B[wezterm EncodedFile]
  B --> C[terminal_image]
  C -->|1 frame, over cap or decoder error| D[kind 1, first frame]
  C -->|2+ frames| E[kind 2: delays + RGBA frames]
  E --> F[cache entry: N ImageBitmaps]
  F --> G[frame timer per hash]
  G -->|rows referencing hash| H[repaintImageRows]
  G -->|offscreen, hidden, window hidden| I[timer cleared]
```

## Risks / Trade-offs

- [Disposal methods render wrong frames] → The `image` 0.24 GIF decoder composes frames onto the canvas. A Red test with a GIF that uses disposal "restore to background" and a partial-size frame pins the output before Green.
- [Memory spikes: a 100 MB animation holds 100 MB of RGBA in IPC, then again as bitmaps] → The decode slots stay at 2, the budget counts the full size, and the backend frees its buffer after the response.
- [A frame bitmap leaks when a sibling frame fails] → `allSettled` plus closing every resolved bitmap, covered by a test.
- [Selection tint builds up when only some rows repaint] → The selection and the cursor repaint only on the rows that repaint, covered by a pixel test.
- [Many animations at once cost CPU] → Each animation repaints only its rows and only while visible. One timer per hash keeps wakeups at the GIF's own rate.
- [Many frames make many `createImageBitmap` calls] → The backend caps frames at 1000, and the calls run together through `Promise.allSettled`.
- [The loop count is ignored] → Accepted. Looping forever is the simplest default, and a loop count can follow as its own change.

## Migration Plan

No data or config migration. The change ships with the app. Rollback is a revert: kind 1 still serves every GIF.

## Open Questions

None. The decision needs no new dependency, so no user approval is pending.
