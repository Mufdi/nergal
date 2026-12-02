## MODIFIED Requirements

### Requirement: The canvas draws inline images
The canvas SHALL draw each image run of a painted row inside its cells: the source rectangle of the decoded image, scaled to the run's cell rectangle minus its padding, after the row's background and glyphs and before the selection and the cursor. The frontend SHALL fetch an image the first time a row references its hash, decode it without blocking the paint loop, and repaint the rows that reference it once the bitmap is ready. A row whose image is pending or failed SHALL paint its text only. A GIF with two or more frames (kind 2) SHALL animate in the terminal of every visible session pane and in quake shells: each frame shows for its own delay, with a delay of 10 ms or less shown for 100 ms, and the animation loops until it stops. Each frame change SHALL repaint only the rows that reference the image, and SHALL repaint the selection tint and the cursor only on those rows, so a selected row outside the image never gains tint from a frame change. The animation SHALL stop, and its timer SHALL be cleared, when no painted row references the image (it left the viewport or was deleted), when its terminal is hidden (another session or shell shown in its place, its pane closed, or the quake overlay closed) and when the window is hidden or minimized. It SHALL resume from the frame it stopped on when the image is painted again, as long as its bitmaps stay cached. When the cache drops or releases the animation, including a terminal hide, its frame position is forgotten and the next playback starts at frame 1. After a pause, the next frame SHALL be due one delay after the resume, with no burst of late frames. A single-frame GIF and every other format SHALL draw as before. This SHALL apply to the terminal of every visible session pane, focused or not, and to quake shells, live and scrolled into history.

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
- **WHEN** the user switches its pane to another session, closes its pane, or closes the quake overlay for a quake shell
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

#### Scenario: A GIF animates in a pane that is not focused
- **GIVEN** two panes hold `s1` and `s2`, pane 1 is focused, and a visible row of `s2` shows a 3-frame GIF with delays of 100, 200 and 300 ms
- **WHEN** 650 ms pass after the first frame draws
- **THEN** the canvas of `s2` has drawn frames 1, 2, 3 and 1 again
- **AND** an image run of `s2` is drawn in its cells although `s2` is not the focused session

#### Scenario: Closing a pane stops the GIF animation of its session
- **GIVEN** a 3-frame GIF is playing in `s2`, shown in pane 2 of `[s1, s2]`
- **WHEN** the user closes pane 2 with `leader u`
- **THEN** the frame timer of `s2` is cleared and the cache releases its frames
- **AND** opening `s2` again in a pane restarts the animation at frame 1

### Requirement: Canvas-based frontend renderer

The frontend SHALL render the grid using HTML `<canvas>` with a pre-generated glyph atlas. The renderer SHALL support multiple **regions** (`center` for agent terminals, `quake` for auxiliary shells). The `quake` region SHALL have one host element and one active terminal. The `center` region SHALL have one host element per session pane, each showing the terminal of its own session, so every visible pane renders at the same time as the quake region. The terminal of a pane SHALL be shown in, cleared from, and fitted to its pane host, and the focused pane SHALL be the target of keyboard input, focus and special keys. Terminals in different regions or panes render simultaneously.

#### Scenario: Cells drawn from atlas

- **WHEN** a `terminal:grid-update` arrives
- **THEN** changed cells SHALL be drawn by blitting glyph rectangles from the OffscreenCanvas atlas to the visible canvas
- **AND** glyphs not in the atlas SHALL fall back to direct `fillText` rendering

#### Scenario: Atlas regenerates on theme or font change

- **WHEN** the user changes the terminal font, font size, or color theme
- **THEN** the atlas SHALL be regenerated before the next render frame

#### Scenario: Regions render independently

- **WHEN** an agent terminal is active in the `center` region and an auxiliary shell is active in the `quake` region
- **THEN** both SHALL render at the same time, each into its own host

#### Scenario: Each center pane has its own host
- **GIVEN** the layout holds `[s1, s2]`
- **WHEN** both terminals paint
- **THEN** the canvas of `s1` is in the host of pane 1 and the canvas of `s2` in the host of pane 2
- **AND** the quake region keeps its single host

