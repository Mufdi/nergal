## MODIFIED Requirements

### Requirement: Image bytes are fetched once per terminal
The backend SHALL keep, per terminal, a registry from image hash to the image data that visible rows reference (wezterm's images and the virtual images Nergal keeps), without extending the image's lifetime. A command `terminal_image(session_id, hash)` SHALL return that image as a raw IPC response that the frontend receives as bytes (an `ArrayBuffer`, never a JSON array): a header of 1 kind byte (0 = RGBA pixels, 1 = encoded file, 2 = animated RGBA frames), a little-endian u32 width and a little-endian u32 height (the image's pixel size for all kinds), then the bytes. For kind 2 the bytes are a little-endian u32 frame count N, then N full-canvas RGBA frames of width × height × 4 bytes each, then N little-endian u32 frame delays in milliseconds. N SHALL be at most 1000, and the animation's size, (width × height × 4 + 4) × N, SHALL be at most 100,000,000 bytes. Image bytes SHALL never be part of a `GridUpdate`. It SHALL return an error for an unknown or malformed hash and for an image no longer held by the emulator or by Nergal's virtual image store. It SHALL NOT block the main thread or hold the global PTY maps while it copies or decodes bytes.

#### Scenario: Fetch a sixel image
- **GIVEN** a visible row shows a 64x48 sixel image with hash H
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the response starts with kind 0, width 64 and height 48, followed by 12288 RGBA bytes

#### Scenario: Fetch an iTerm2 PNG
- **GIVEN** a visible row shows an iTerm2 PNG with hash H
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the response starts with kind 1, width 64 and height 48, and is followed by the PNG file bytes

#### Scenario: Unknown hash
- **WHEN** the frontend calls `terminal_image(session, H)` for a hash no visible row has shown
- **THEN** the command returns an error and no bytes

#### Scenario: Fetch a virtual image
- **GIVEN** a visible placeholder row shows image 42, sent as 20x40 RGB (`f=24`) with `a=T,U=1`, with hash H
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the response starts with kind 0, width 20 and height 40, followed by 3200 RGBA bytes

#### Scenario: Fetch a virtual PNG

- **GIVEN** a visible placeholder row shows image 42, sent as a 20x40 PNG (`f=100`) with `a=T,U=1`, with hash H
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the response starts with kind 1, width 20 and height 40, followed by the PNG file bytes

#### Scenario: A deleted virtual image is no longer served
- **GIVEN** a visible placeholder row showed image 42 with hash H
- **WHEN** the app deletes image 42 with `a=d,d=I,i=42` and the frontend then calls `terminal_image(session, H)`
- **THEN** the command returns an error and no bytes

#### Scenario: Fetch an animated GIF
- **GIVEN** a visible row shows an iTerm2 GIF of 64x48 pixels with 3 frames and delays of 100, 200 and 300 ms, with hash H
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the response starts with kind 2, width 64 and height 48
- **AND** the next bytes are the frame count 3
- **AND** 3 × 12288 RGBA bytes follow
- **AND** the delays 100, 200 and 300 follow the frames

### Requirement: The backend narrows encoded formats before WebKit
`terminal_image` SHALL serve an encoded file as kind 1 only when its magic bytes are PNG, JPEG or GIF, except that a GIF with two or more frames SHALL be decoded in the backend and served as kind 2. It SHALL serve a GIF as kind 1 (its first frame shows, as before this change) when it has more than 1000 frames, when its decoded frames and delays, (width × height × 4 + 4) × frames, would exceed 100,000,000 bytes, and when the backend decoder fails for any reason, including a frame larger than the decoder's own memory limit. A GIF whose decoder fails after two or more complete frames SHALL be served as kind 2 with those frames when the file ends exactly between blocks (only the trailer is missing), and as kind 1 when it is cut inside a block or when fewer than two frames are complete. The backend SHALL NOT decode a GIF again after it fell back to kind 1: it SHALL remember up to 256 such content hashes and serve kind 1 for them without decoding. The backend SHALL serve kind 1 without decoding any frame when two frames of the image, 2 × (width × height × 4 + 4) bytes, would exceed 100,000,000 bytes. It SHALL stop decoding as soon as a limit is crossed. It SHALL decode a single-frame GIF no further than its first frame, and it SHALL serve it as kind 1. It SHALL decode a TIFF (which `chafa -f iterm` sends), BMP or WebP in the backend and serve it as kind 0 RGBA, refusing, before the pixels are decoded, an image whose width × height × 4 exceeds 100,000,000 bytes (wezterm's per-image cap, so nothing wezterm placed is refused), and bounding the decoder's working memory at 300,000,000 bytes. Any other encoded format, and a file it cannot decode, SHALL return an error. At most 2 backend decodes SHALL run at once across the app; a further fetch waits for a free slot.

#### Scenario: Fetch an iTerm2 TIFF
- **GIVEN** a visible row shows an iTerm2 TIFF of 64x48 pixels with hash H
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the response starts with kind 0, width 64 and height 48, followed by 12288 RGBA bytes

#### Scenario: Unsupported encoded format
- **GIVEN** a visible row shows an iTerm2 image whose bytes are not PNG, JPEG or GIF and that the backend cannot decode
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the command returns an error and the cells show text only

#### Scenario: JPEG and GIF stay encoded
- **GIVEN** visible rows show an iTerm2 64x48 JPEG with hash J and an iTerm2 64x48 single-frame GIF with hash G, neither downscaled
- **WHEN** the frontend calls `terminal_image` for J and for G
- **THEN** each response starts with kind 1, width 64 and height 48, followed by the file bytes

#### Scenario: Other encoded formats are refused
- **GIVEN** a visible row shows an iTerm2 image in a format other than PNG, JPEG, GIF, TIFF, BMP or WebP (for example a binary PNM)
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the command returns an error

#### Scenario: A large single-strip TIFF decodes
- **GIVEN** a visible row shows a deflate-compressed 5000x5000 RGB TIFF written as one strip, placed at its native pixel size
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the response starts with kind 0, width 5000 and height 5000, followed by 100,000,000 RGBA bytes

#### Scenario: Fetch an iTerm2 WebP
- **GIVEN** a visible row shows an iTerm2 64x48 WebP with hash H
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the response starts with kind 0, width 64 and height 48, followed by 12288 RGBA bytes

#### Scenario: Backend decodes are bounded
- **GIVEN** both backend decode slots are taken
- **WHEN** a fetch of a visible TIFF starts
- **THEN** it does not complete while both slots stay taken
- **AND** it completes with kind 0 once a slot frees

#### Scenario: An oversized animation falls back to kind 1
- **GIVEN** a visible row shows an iTerm2 GIF of 2000x2000 pixels with 10 frames, whose decoded frames total 160,000,000 bytes
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the response starts with kind 1, followed by the file bytes
- **AND** the canvas shows the first frame

#### Scenario: Too many frames fall back to kind 1
- **GIVEN** a visible row shows an iTerm2 1x1 GIF with 1001 frames
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the response starts with kind 1, followed by the file bytes
- **AND** the backend stops decoding after frame 1001

#### Scenario: A GIF the decoder rejects falls back to kind 1
- **GIVEN** a visible row shows an iTerm2 GIF that is cut inside a block of its second or third frame, or whose frame is 3600x3600 pixels
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the response starts with kind 1, followed by the file bytes
- **AND** the command returns no error

#### Scenario: A GIF missing only its trailer animates its frames
- **GIVEN** a visible row shows an iTerm2 GIF of 3 frames whose final trailer byte 0x3B is removed
- **WHEN** the frontend calls `terminal_image(session, H)`
- **THEN** the response starts with kind 2 and the frame count 3

#### Scenario: A GIF that fell back to the still is not decoded again
- **GIVEN** a GIF cut inside its second frame was already served as kind 1
- **WHEN** the frontend calls `terminal_image(session, H)` again for the same image
- **THEN** the response starts with kind 1
- **AND** the backend decodes no frame

#### Scenario: Animation decodes share the decode slots
- **GIVEN** 2 backend decodes are running
- **WHEN** the frontend fetches an animated GIF
- **THEN** the fetch waits for a free slot before it decodes the frames

### Requirement: The canvas draws inline images
The canvas SHALL draw each image run of a painted row inside its cells: the source rectangle of the decoded image, scaled to the run's cell rectangle minus its padding, after the row's background and glyphs and before the selection and the cursor. The frontend SHALL fetch an image the first time a row references its hash, decode it without blocking the paint loop, and repaint the rows that reference it once the bitmap is ready. A row whose image is pending or failed SHALL paint its text only. A GIF with two or more frames (kind 2) SHALL animate in the main terminal and in quake shells: each frame shows for its own delay, with a delay of 10 ms or less shown for 100 ms, and the animation loops until it stops. Each frame change SHALL repaint only the rows that reference the image, and SHALL repaint the selection tint and the cursor only on those rows, so a selected row outside the image never gains tint from a frame change. The animation SHALL stop, and its timer SHALL be cleared, when no painted row references the image (it left the viewport or was deleted), when its terminal is hidden (another session or shell shown in its place, or the quake overlay closed) and when the window is hidden or minimized. It SHALL resume from the frame it stopped on when the image is painted again, as long as its bitmaps stay cached. When the cache drops or releases the animation, including a terminal hide, its frame position is forgotten and the next playback starts at frame 1. After a pause, the next frame SHALL be due one delay after the resume, with no burst of late frames. A single-frame GIF and every other format SHALL draw as before. This SHALL apply to the main terminal and to quake shells, live and scrolled into history.

#### Scenario: Image appears after decode
- **GIVEN** a grid update brings a row with an unseen hash H
- **WHEN** the row paints before H is decoded
- **THEN** the row shows its text only
- **AND** when the bitmap for H is ready, the row repaints with the image

#### Scenario: One fetch per image per terminal
- **GIVEN** a terminal has fetched H
- **WHEN** later grid updates reference H again, including after a scroll
- **THEN** no second `terminal_image` call for H is made while H is cached

#### Scenario: Images scroll with their lines
- **GIVEN** a primary-screen image is 5 rows above the viewport top in the scrollback
- **WHEN** the user scrolls up 5 rows
- **THEN** the image is drawn in the rows it occupies

#### Scenario: A GIF animates with its frame timings
- **GIVEN** a visible row shows a 3-frame GIF with delays of 100, 200 and 300 ms
- **WHEN** 650 ms pass after the first frame draws
- **THEN** the canvas has drawn frames 1, 2, 3 and 1 again, with frame 2 at 100 ms, frame 3 at 300 ms and frame 1 at 600 ms

#### Scenario: A quake shell animates too
- **GIVEN** a quake shell shows the 3-frame GIF with the quake overlay open
- **WHEN** the delays elapse
- **THEN** the quake canvas draws the frames in order

#### Scenario: A frame change repaints only the covered rows
- **GIVEN** a GIF covers rows 4 to 7 of a 24-row terminal
- **WHEN** the animation advances one frame
- **THEN** rows 4 to 7 repaint
- **AND** no other row repaints

#### Scenario: The animation stops when the image leaves the viewport
- **GIVEN** an animated GIF is playing
- **WHEN** the user scrolls so that no visible row references its hash
- **THEN** no further frame timer fires
- **AND** scrolling back resumes the animation from the frame it stopped on

#### Scenario: The animation stops when the terminal is hidden
- **GIVEN** an animated GIF is playing in a session terminal
- **WHEN** the user switches to another session, or closes the quake overlay for a quake shell
- **THEN** its frame timer is cleared and the cache releases its frames
- **AND** showing the terminal again fetches the image and restarts the animation at frame 1

#### Scenario: The animation stops when the window is hidden
- **GIVEN** an animated GIF is playing on frame 2
- **WHEN** the document becomes hidden, or the Tauri window reports minimized
- **THEN** no frame timer fires
- **AND** when the window is shown again the animation continues from frame 2 with the next change due one delay later
- **AND** a window focus or resize event with the window not minimized restarts the animation even when `document.hidden` still reads true

#### Scenario: Selection tint does not accumulate
- **GIVEN** rows 2 to 10 are selected and a GIF covers rows 4 to 7
- **WHEN** 100 frame changes happen
- **THEN** the pixels of rows 2, 3 and 8 to 10 equal their pixels before the first frame change

#### Scenario: A pause does not burst frames
- **GIVEN** a GIF with 100 ms delays is paused for 5 s
- **WHEN** it resumes
- **THEN** it draws one frame at once and the next frame 100 ms later

#### Scenario: A still GIF keeps today's behavior
- **GIVEN** a visible row shows a single-frame GIF
- **WHEN** the row paints
- **THEN** the canvas draws the image once and starts no timer

### Requirement: Each terminal caps its decoded images
Each terminal's frontend image cache SHALL hold at most 256 MB of decoded image data, counted as width × height × 4 bytes per bitmap, and (width × height × 4 + 4) × frame count for an animated image (frames plus delays), from the response header, reserved when its decode starts and released if the decode fails. When an insertion exceeds the budget, the cache SHALL drop the least recently drawn images until it fits, releasing their bitmaps, but SHALL NOT drop an image that a current row references; the cache may exceed the budget while referenced images alone exceed it. A decode failure SHALL be permanent for that hash; a fetch failure SHALL be retried at most twice, at most once per grid update. With 512 MB or more held (decoded plus reserved), the cache SHALL NOT start decoding a new image even when a row references it; while another decode is in flight, it SHALL NOT start one that would take the total past 512 MB. Such an image's cells show text until the cache shrinks. A single decode started below the ceiling may cross it by at most one image (wezterm caps one image at 100 MB). A dropped image's cells SHALL show text only until a row referencing it is painted again, which fetches it again. A terminal that is hidden (another session or shell shown in its place) SHALL release its bitmaps and fetch them again when shown. An animated image SHALL be one cache entry: it is evicted, released and retried as a whole, and dropping or releasing it clears its frame timer and its frame position. Closing a terminal, including a quake shell, SHALL release all its bitmaps, and afterwards a completing fetch SHALL skip the decode and a completing decode SHALL release its bitmap, both without drawing.

#### Scenario: Budget evicts the least recently drawn image
- **GIVEN** a cache with a 256 MB budget holding images A (drawn first) and B (drawn later), 100 MB each, neither referenced by a current row
- **WHEN** image C of 100 MB is decoded
- **THEN** A is dropped and B and C stay

#### Scenario: Concurrent decodes count toward the ceiling
- **GIVEN** a cache holding 500 MB of referenced images
- **WHEN** two referenced 10 MB images finish fetching before either decode resolves
- **THEN** only the first is decoded and the second waits for room

#### Scenario: Hidden terminal releases its images
- **GIVEN** a terminal showing an image
- **WHEN** the user switches to another session
- **THEN** the hidden terminal's bitmaps are released
- **AND** switching back fetches and draws the image again

#### Scenario: Referenced images are never evicted
- **GIVEN** rows reference images A and B of 150 MB each, both cached
- **WHEN** a 10 MB image C, also referenced, finishes decoding during an update that repaints none of A's or B's rows
- **THEN** A, B and C stay cached
- **AND** once A is no longer referenced, the next insertion drops A

#### Scenario: Evicted image is fetched again when it comes back
- **GIVEN** image A was dropped by the budget
- **WHEN** a row referencing A is painted
- **THEN** the frontend fetches A again and draws it once decoded

#### Scenario: Animation frames count toward the budget
- **GIVEN** a cache with a 256 MB budget holding an unreferenced 100 MB image A
- **WHEN** a referenced animated GIF of 1000x1000 pixels with 24 frames (96,000,096 bytes) is fetched, and a referenced 100 MB image B follows
- **THEN** the cache counts the GIF as 96,000,096 bytes when its decode starts
- **AND** A is dropped when B is inserted, because 296 MB would pass the budget

#### Scenario: An evicted animation releases all its frames
- **GIVEN** an unreferenced animated image is the least recently drawn entry
- **WHEN** a new insertion needs its bytes
- **THEN** the cache closes every frame bitmap of the animation and subtracts its full size
