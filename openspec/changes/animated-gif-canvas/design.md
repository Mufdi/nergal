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

The payload is larger than the GIF file. The cost is bounded by the 100,000,000 byte cap per image and by the 2 decode slots in `image_fetch.rs`.

### Decision 2: Frame scheduling in a pure module

`gifClock.ts` holds pure functions: normalize delays (10 ms or less becomes 100 ms, the browser convention), find the frame for an elapsed time, and compute the delay until the next frame. `terminalService.ts` owns one timer per animated hash per terminal. Each timer targets an absolute deadline, so a slow paint does not drift the animation.

Alternatives considered:
- **A `requestAnimationFrame` loop for all images.** It repaints at 60 Hz even when the next frame is 100 ms away. Rejected for wasted wakeups.
- **A shared global timer across terminals.** It couples the main and quake terminals. Rejected, because each terminal already owns its cache and visibility state.

On each timer tick the service advances the frame and calls `repaintImageRows`, which repaints only the rows in `rowsByHash` for that hash, then reselects and redraws the cursor. The next tick is scheduled only if the animation may still run.

### Decision 3: Stop conditions are checked at the tick and at the events

An animation runs only while all of these hold: a painted row references its hash, the terminal's container is shown, the region is not hidden, the terminal is the active one for its region, and `document.hidden` is false. The tick re-checks these. Existing hide paths (`hideEntry`, `setRegionVisible`, `releaseAll`, `dispose`) also clear the timers. A `visibilitychange` listener resumes visible animations. The frame index is kept per hash so a resume continues where it stopped.

### Decision 4: One cache entry per animation, sized by frames

The cache entry holds an `AnimatedBitmap` with `frames`, `delays`, `width`, `height` and `close()`. `onFetched` reads the frame count from the kind 2 header body and reserves width × height × 4 × N before it decodes. Eviction, the ceiling and `releaseAll` treat the entry as one unit, and `close()` closes every frame. The rest of the cache logic stays unchanged.

Alternative considered: one cache entry per frame. It would let the LRU drop single frames, and it would break the draw loop whenever a frame is missing. Rejected.

### Decision 5: Fallbacks keep today's behavior

A GIF with one frame stays kind 1. A GIF whose total decoded size exceeds 100,000,000 bytes is served as kind 1, so the first frame shows. A GIF the decoder rejects returns an error, as an undecodable file does today.

```mermaid
flowchart LR
  A[OSC 1337 GIF] --> B[wezterm EncodedFile]
  B --> C[terminal_image]
  C -->|1 frame or over cap| D[kind 1, first frame]
  C -->|2+ frames| E[kind 2: delays + RGBA frames]
  E --> F[cache entry: N ImageBitmaps]
  F --> G[frame timer per hash]
  G -->|rows referencing hash| H[repaintImageRows]
  G -->|offscreen, hidden, window hidden| I[timer cleared]
```

## Risks / Trade-offs

- [Disposal methods render wrong frames] → The `image` 0.24 GIF decoder composes frames onto the canvas. A Red test with a GIF that uses disposal "restore to background" and a partial-size frame pins the output before Green.
- [Memory spikes: a 100 MB animation holds 100 MB of RGBA in IPC, then again as bitmaps] → The decode slots stay at 2, the budget counts the full size, and the backend frees its buffer after the response.
- [Many animations at once cost CPU] → Each animation repaints only its rows and only while visible. One timer per hash keeps wakeups at the GIF's own rate.
- [Hundreds of tiny frames make hundreds of `createImageBitmap` calls] → The calls run together through `Promise.all`, and the frame count is bounded by the 100 MB byte cap.
- [The loop count is ignored] → Accepted. Looping forever is the simplest default, and a loop count can follow as its own change.

## Migration Plan

No data or config migration. The change ships with the app. Rollback is a revert: kind 1 still serves every GIF.

## Open Questions

None. The decision needs no new dependency, so no user approval is pending.
