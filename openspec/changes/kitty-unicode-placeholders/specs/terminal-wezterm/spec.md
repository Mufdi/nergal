## ADDED Requirements

### Requirement: Nergal reads kitty keys the emulator parser ignores

The system SHALL feed every PTY read to a second parser from the same `vtparse` revision that termwiz uses, and SHALL collect the data of every APC it ends. Each collected APC SHALL be kept only when termwiz's own kitty parser (`KittyImage::parse_apc`) accepts it, so the collected list matches the kitty actions that the termwiz parser produces from the same bytes. For each kept APC, the system SHALL read the `U` key and the `q` key from the raw keys, the last value winning when a key repeats. The system SHALL pair each parsed kitty action with the next collected record of the same read, and SHALL use the record only when its parsed image equals the action. When they differ, or no record is left, that action and every later kitty action of the read SHALL be handled as having no `U` key and as quiet, so none of them is ever answered whatever its keys say, and the mismatch SHALL be logged. Only a kitty action paired with an equal record SHALL be able to produce a query answer.

#### Scenario: The U key is read

- **WHEN** the PTY output carries `ESC _ G a=T,U=1,q=2,f=32,s=1,v=1,i=42,c=1,r=1 ; AAAAAA== ESC \`
- **THEN** the parsed kitty action SHALL be paired with a record whose `U` is `1`

#### Scenario: A sequence split across reads pairs once

- **WHEN** the bytes of the scenario above arrive in two PTY reads, split at any byte position
- **THEN** exactly one kitty action SHALL be parsed, and it SHALL be paired with a record whose `U` is `1`

#### Scenario: APCs the kitty parser rejects are not collected

- **WHEN** one PTY read carries `ESC _ X hello ESC \`, `ESC _ G a=t,q=9 ESC \` and then the `a=T,U=1` sequence above
- **THEN** the only collected record SHALL be the `a=T,U=1` one, paired with the only parsed kitty action

#### Scenario: A mismatched record is not used

- **GIVEN** a read whose parsed kitty action is `a=T,f=32,s=1,v=1,i=42,c=1,r=1` and whose collected record carries a different image with `U=1`
- **WHEN** the action is paired
- **THEN** the action SHALL be handled as having no `U` key, so the emulator places it at the cursor

#### Scenario: An unpaired query is never answered

- **GIVEN** a read whose parsed kitty action is the query `i=31,s=1,v=1,a=q,t=d,f=24` and whose collected record differs from it or is missing
- **WHEN** the action is paired and admitted
- **THEN** nothing SHALL be written to the PTY

#### Scenario: tmux control mode cannot trigger a reply

- **GIVEN** the PTY output entered termwiz's tmux control mode with `ESC P 1000 p`
- **WHEN** a later read carries malformed tmux lines and `ESC _ G i=31,s=1,v=1,a=q,t=d,f=24,q=2 ; AAAA ESC \`
- **THEN** no kitty reply SHALL be written to the PTY

### Requirement: Nergal keeps kitty virtual placements

A transmission with a virtual placement (`a=T` with `U=1`) and a virtual placement (`a=p` with `U=1`) SHALL never reach the emulator, SHALL never draw at the cursor and SHALL never move the cursor. The system SHALL keep, per terminal, a store from image id to the decoded image, its pixel width and height, and its virtual placement's columns and rows. A virtual transmission SHALL carry direct data, no compression, no image number and an image id of at least 1, assembled from its chunks by the gate. Its format SHALL be either 24-bit RGB, 32-bit RGBA or no format, with width and height in 1..=4096 and exactly width × height × bytes-per-pixel decoded bytes; or PNG (`f=100`), whose decoded bytes SHALL start with the PNG signature followed by an `IHDR` chunk whose width and height are each in 1..=4096, and SHALL be at most 64 MiB. The system SHALL NOT decode a PNG: it keeps the bytes as an encoded file, takes the size from `IHDR` and ignores `s` and `v`. Its placement SHALL leave `x` and `y` absent or 0 and `w` and `h` absent. Its columns and rows SHALL each be in 1..=297, the number of kitty row and column diacritics; when both `c` and `r` are absent, they SHALL be `ceil(width / cell width)` and `ceil(height / cell height)` of the image size, with the cell size of the `CSI 16 t` answer. A virtual transmission to an id the store holds SHALL replace that entry. An `a=p,U=1` SHALL carry an image id of at least 1, no image number, and explicit `c` and `r` in 1..=297; it SHALL change the columns and rows of a held image and SHALL change nothing for an id the store does not hold. The store keeps one virtual placement per image id; the placement id (`p`, underline color) is ignored. `U` on an `a=t` without a placement SHALL be ignored. An accepted delete of all images (`d=a`, `d=A`) SHALL empty the store, and an accepted delete by id (`d=i`, `d=I`) SHALL remove that id from the store, whether or not the delete also reaches the emulator.

#### Scenario: A virtual transmission draws nothing at the cursor

- **GIVEN** an 80x24 terminal with 800x480 pixel geometry (10x20 px cells) and the cursor at row 0, column 0
- **WHEN** the PTY output carries `a=T,U=1,q=2,f=32,s=20,v=40,i=42,c=2,r=2` with 3200 decoded bytes
- **THEN** the cursor SHALL stay at row 0, column 0, the next grid snapshot SHALL carry no image run, and the store SHALL hold image 42 with 2 columns and 2 rows

#### Scenario: Claude Code's chunked transmission is kept once

- **WHEN** the PTY output carries `a=T,U=1,q=2,f=32,s=20,v=40,i=42,c=2,r=2,m=1` with the first 4096 base64 characters of 3200 bytes, then `m=0,q=2` with the rest, split across several PTY reads
- **THEN** the store SHALL hold image 42 with those 3200 bytes, and nothing SHALL reach the emulator

#### Scenario: Missing columns and rows follow the image size

- **GIVEN** the 10x20 px cells above
- **WHEN** the PTY output carries `a=T,U=1,q=2,C=1,f=32,s=25,v=30,i=5` with 3000 decoded bytes
- **THEN** the store SHALL hold image 5 with 3 columns and 2 rows

#### Scenario: Invalid virtual placements are dropped

- **WHEN** the PTY output carries `a=T,U=1` transmissions of a valid 1x1 RGBA image with `c=298,r=1`, with `c=1,r=1,x=1`, with `c=1,r=1,w=1`, with `c=1` and no `r`, and with no `i`
- **THEN** the store SHALL stay empty and nothing SHALL reach the emulator

#### Scenario: A PNG virtual image is kept undecoded

- **WHEN** the PTY output carries `a=T,U=1,q=2,f=100,i=42,c=2,r=2` with the base64 of a valid 20x40 PNG, in two chunks
- **THEN** the store SHALL hold image 42 as an encoded file with those PNG bytes, size 20x40, 2 columns and 2 rows, and nothing SHALL reach the emulator

#### Scenario: Missing columns and rows follow the PNG header

- **GIVEN** the 10x20 px cells above
- **WHEN** the PTY output carries `a=T,U=1,q=2,f=100,s=1,v=1,i=5` with the base64 of a valid 25x30 PNG
- **THEN** the store SHALL hold image 5, size 25x30, with 3 columns and 2 rows

#### Scenario: Invalid PNG data is dropped

- **WHEN** the PTY output carries `a=T,U=1,q=2,f=100,i=42,c=1,r=1` with a valid PNG whose first signature byte is changed, with a PNG whose `IHDR` width is 4097, with a PNG whose `IHDR` height is 0, with the 8 signature bytes followed by an `IDAT` chunk, with the 8 signature bytes alone, with the signature followed by 10 bytes of an `IHDR` chunk, and with the first 23 bytes of a valid PNG
- **THEN** the store SHALL stay empty, nothing SHALL reach the emulator, and the app SHALL keep running

#### Scenario: A PNG placement without U is still dropped

- **WHEN** the PTY output carries `a=T,f=100,i=1,c=1,r=1` with the base64 of a valid 2x2 PNG
- **THEN** nothing SHALL reach the emulator, the store SHALL stay empty, and the grid SHALL carry no image run

#### Scenario: A virtual placement updates a held image

- **GIVEN** the store holds image 42 with 2 columns and 2 rows
- **WHEN** the PTY output carries `a=p,U=1,i=42,c=4,r=3`, then `a=p,U=1,i=99,c=1,r=1`
- **THEN** the store SHALL hold image 42 with 4 columns and 3 rows, and SHALL hold no image 99

#### Scenario: U on a transmission without a placement is ignored

- **WHEN** the PTY output carries `a=t,U=1,f=32,s=2,v=2,i=1` with the 2x2 RGBA image, then `a=p,i=1,c=1,r=1`
- **THEN** the emulator SHALL place image 1 at the cursor, and the store SHALL stay empty

#### Scenario: Deletes remove kept images

- **GIVEN** the store holds images 42 and 43
- **WHEN** the PTY output carries `a=d,d=I,i=42,q=2`
- **THEN** the store SHALL hold only image 43
- **AND WHEN** the PTY output then carries `q=2,a=d,d=A`
- **THEN** the store SHALL be empty

### Requirement: Placeholder cells draw kitty image tiles

When the grid snapshot reads a visible cell whose text starts with `U+10EEEE`, the system SHALL treat it as a kitty placeholder cell. Up to three combining characters after `U+10EEEE` SHALL be read as the row, the column and the most significant image-id byte, each as its index in kitty's row/column diacritic table (297 code points, `rowcolumn-diacritics.txt` in the kitty repository); a third index above 255, more than three combining characters, or a character outside the table SHALL make the cell malformed. The image id SHALL be the foreground color: a palette color gives its palette index (`38;5;N` gives `N`), a true color (`38;2;R;G;B`) gives `R * 65536 + G * 256 + B`, and the default foreground gives no image; the most significant byte, when present, SHALL be added as bits 24 to 31. Missing values SHALL be inherited from the placeholder cell directly to the left, by kitty's three rules: with no diacritics and the same foreground and underline colors, row and byte from the left cell and column plus one; with only a row diacritic equal to the left cell's row and the same colors, column plus one and the left byte; with row and column diacritics, the same row and colors, and the column one more than the left cell's, the left byte. A value no rule supplies SHALL be 0. The system SHALL fit the held image into its virtual placement's box (columns × cell width by rows × cell height), keeping its aspect ratio and centering it, and SHALL draw in each placeholder cell the part of the fitted image that falls inside that cell, as image runs with z 0. Adjacent placeholder cells of one row that show contiguous slices of the same image SHALL form one run. Every placeholder cell SHALL be sent with the text `" "`, so the glyph never shows. A malformed cell, a cell whose image id the store does not hold, and a cell outside the box or outside the fitted image SHALL carry no run.

#### Scenario: A 2x2 placeholder draws two runs

- **GIVEN** the store holds image 42, 20x40 px, with 2 columns and 2 rows, in a terminal with 10x20 px cells
- **WHEN** the PTY output carries `ESC [ H ESC [ 38 ; 5 ; 42 m`, then `U+10EEEE U+0305 U+0305 U+10EEEE U+0305 U+030D`, then `ESC [ 39 m CR LF ESC [ 38 ; 5 ; 42 m`, then `U+10EEEE U+030D U+0305 U+10EEEE U+030D U+030D ESC [ 39 m`
- **THEN** row 0 SHALL carry one run with column 0, span 2, `u0` 0, `u1` 1, `v0` 0, `v1` 0.5, padding 0 and z 0
- **AND** row 1 SHALL carry one run with column 0, span 2, `v0` 0.5 and `v1` 1
- **AND** the four cells SHALL be sent with the text `" "`

#### Scenario: A PNG virtual image draws

- **GIVEN** the store holds image 42 as a 20x40 PNG with 2 columns and 2 rows, in a terminal with 10x20 px cells
- **WHEN** the placeholder rows of the scenario above are printed
- **THEN** rows 0 and 1 SHALL carry the same runs as in the scenario above, with the hash of the PNG bytes

#### Scenario: Row diacritics alone are enough

- **GIVEN** the store holds image 42 with 3 columns and 2 rows
- **WHEN** the PTY output carries, in color `38;5;42`, `U+10EEEE U+0305 U+10EEEE U+10EEEE` on row 0 and `U+10EEEE U+030D U+10EEEE U+10EEEE` on row 1, from column 0
- **THEN** each row SHALL carry one run with column 0 and span 3, and row 0's run SHALL have `v1` 0.5

#### Scenario: The third diacritic adds the high byte

- **GIVEN** the store holds image 33554474 (`42 + (2 << 24)`) with 1 column and 1 row
- **WHEN** the PTY output carries `ESC [ 38 ; 5 ; 42 m U+10EEEE U+0305 U+0305 U+030E`
- **THEN** the cell SHALL carry a run for image 33554474

#### Scenario: A true color names a 24-bit id

- **GIVEN** the store holds image 658188 with 1 column and 1 row
- **WHEN** the PTY output carries `ESC [ 38 ; 2 ; 10 ; 11 ; 12 m U+10EEEE U+0305 U+0305`
- **THEN** the cell SHALL carry a run for image 658188

#### Scenario: A fitted image is centered

- **GIVEN** the store holds image 5, 25x30 px, with 3 columns and 2 rows, in a terminal with 10x20 px cells
- **WHEN** placeholders for rows 0 and 1, columns 0 to 2, are printed from row 0, column 0
- **THEN** row 0 SHALL carry one run with span 3, `pad_top` 2, `v0` 0 and `v1` 0.5
- **AND** row 1 SHALL carry one run with span 3, `pad_bottom` 2, `v0` 0.5 and `v1` 1

#### Scenario: Unknown images and malformed placeholders show blank

- **GIVEN** the store holds image 42 and no image 7
- **WHEN** the PTY output carries `ESC [ 38 ; 5 ; 7 m U+10EEEE U+0305 U+0305` and `ESC [ 38 ; 5 ; 42 m U+10EEEE U+0301`
- **THEN** neither cell SHALL carry a run, and both SHALL be sent with the text `" "`

#### Scenario: A deleted image leaves blank cells

- **GIVEN** the 2x2 placeholder scenario above is on screen
- **WHEN** the PTY output carries `a=d,d=I,i=42,q=2`
- **THEN** the next grid snapshot SHALL carry no run on rows 0 and 1, and the four cells SHALL be sent with the text `" "`

#### Scenario: yazi-style placeholders draw

- **GIVEN** a terminal with 10x20 px cells
- **WHEN** the PTY output carries `a=T,U=1,q=2,C=1,f=32,s=30,v=40,i=658188,m=0` with 4800 decoded bytes, then, for rows 0 and 1, `ESC [ <row+1> ; 1 H ESC [ 38 ; 2 ; 10 ; 11 ; 12 m` and three cells of `U+10EEEE`, the row diacritic and the column diacritic
- **THEN** rows 0 and 1 SHALL each carry one run with column 0 and span 3
- **AND WHEN** the PTY output then carries `q=2,a=d,d=A`
- **THEN** the next grid snapshot SHALL carry no run on rows 0 and 1

#### Scenario: Placeholders in the scrollback still draw

- **GIVEN** the 2x2 placeholder scenario above
- **WHEN** 30 more lines are printed and the view is scrolled back to the placeholder rows
- **THEN** those rows SHALL carry the same runs

### Requirement: Nergal answers the kitty graphics query

The system SHALL answer a kitty query (`a=q`) by writing `ESC _ G i=<id> ; OK ESC \` to the PTY only when all of these hold: the query was paired with an equal key record (requirement "Nergal reads kitty keys the emulator parser ignores"); it names an image id of at least 1; it has no `q` key or `q=0`; it is not chunked (`m` absent or 0); it is a transmission that the gate would forward (direct data, no compression, 24-bit RGB, 32-bit RGBA or no format, width and height in 1..=4096, no image number, exact decoded length); kitty is not turned off with `NERGAL_DISABLE_KITTY=1`; and the answer is not turned off with `NERGAL_KITTY_QUERY=0`. Both variables SHALL be read once, when the terminal is created. `NERGAL_KITTY_QUERY=0` SHALL change nothing else: kitty actions are still drawn, so a program that does not probe (chafa `-f kitty`) keeps working while probing programs fall back to their other protocols. A terminal that reached a kitty lifetime cap SHALL still answer, because virtual images follow their own live budget and still draw there. Every other query SHALL stay unanswered, including file, temp-file and shared-memory queries. A query SHALL never reach the emulator and SHALL never store an image. The answer SHALL go through the terminal's PTY write queue after the actions that come before the query in the same read are applied and before the actions after it are applied, so it reaches the PTY before any answer wezterm writes for sequences that follow the query.

#### Scenario: Claude Code's probe is answered before its DA1 answer

- **WHEN** one PTY read carries `ESC _ G i=31,s=1,v=1,a=q,t=d,f=24 ; AAAA ESC \` followed by `ESC [ c`
- **THEN** the bytes written to the PTY SHALL start with `ESC _ G i=31 ; OK ESC \`, followed by the DA1 answer `ESC [ ? 65 ; 4 ; 6 ; 18 ; 22 c`

#### Scenario: A split probe is answered once

- **WHEN** one PTY read ends inside the probe above and the next read carries the rest
- **THEN** `ESC _ G i=31 ; OK ESC \` SHALL be written to the PTY once

#### Scenario: The file probe is not answered

- **WHEN** the PTY output carries `ESC _ G i=31,s=1,v=1,a=q,t=f,f=32 ; <base64 of an existing file path> ESC \`, and the same query with `t=t` and `t=s`
- **THEN** nothing SHALL be written to the PTY, and the file SHALL still exist with its content unchanged

#### Scenario: Other queries are not answered

- **WHEN** the PTY output carries the probe above with `q=1`, with `q=2`, without `i`, with `f=100`, with `s=2,v=2` (wrong length), and with `m=1`
- **THEN** nothing SHALL be written to the PTY

#### Scenario: A disabled terminal does not answer

- **WHEN** a terminal of a Nergal started with `NERGAL_DISABLE_KITTY=1` receives the probe above
- **THEN** nothing SHALL be written to the PTY

#### Scenario: The answer can be turned off alone

- **GIVEN** a terminal of a Nergal started with `NERGAL_KITTY_QUERY=0`
- **WHEN** it receives the probe above, then `a=T,f=32,s=2,v=2,i=1,c=1,r=1` with the 2x2 image
- **THEN** nothing SHALL be written to the PTY, and the emulator SHALL place image 1 at the cursor

#### Scenario: A paused terminal still answers

- **GIVEN** a terminal that reached its kitty lifetime cap and shows the paused notice
- **WHEN** it receives the probe above
- **THEN** `ESC _ G i=31 ; OK ESC \` SHALL be written to the PTY

### Requirement: Nergal tells Claude Code that kitty images draw

Every PTY that Nergal spawns, session terminals and quake shells alike, SHALL get `CLAUDE_CODE_FORCE_TERMINAL_IMAGES=1` in its environment when kitty is on (no `NERGAL_DISABLE_KITTY=1`) and the query answer is on (no `NERGAL_KITTY_QUERY=0`). Otherwise the variable SHALL be absent from the PTY environment, also when Nergal's own environment sets it. The decision SHALL read both variables with the same rules as the kitty gate. Nergal SHALL NOT change its XTVERSION answer.

#### Scenario: Kitty and the answer are on

- **GIVEN** neither `NERGAL_DISABLE_KITTY=1` nor `NERGAL_KITTY_QUERY=0` is set
- **WHEN** Nergal builds the command for a PTY
- **THEN** the command environment SHALL hold `CLAUDE_CODE_FORCE_TERMINAL_IMAGES` with the value `1`

#### Scenario: Kitty is off

- **GIVEN** `NERGAL_DISABLE_KITTY=1`, with or without `NERGAL_KITTY_QUERY=0`
- **WHEN** Nergal builds the command for a PTY
- **THEN** the command environment SHALL NOT hold `CLAUDE_CODE_FORCE_TERMINAL_IMAGES`

#### Scenario: The answer is off

- **GIVEN** `NERGAL_KITTY_QUERY=0` and kitty on
- **WHEN** Nergal builds the command for a PTY
- **THEN** the command environment SHALL NOT hold `CLAUDE_CODE_FORCE_TERMINAL_IMAGES`

#### Scenario: A value inherited from the user is removed when off

- **GIVEN** a command whose environment already holds `CLAUDE_CODE_FORCE_TERMINAL_IMAGES=1`, and `NERGAL_KITTY_QUERY=0`
- **WHEN** Nergal applies the kitty switches to it
- **THEN** the command environment SHALL NOT hold `CLAUDE_CODE_FORCE_TERMINAL_IMAGES`

#### Scenario: Only the values 1 and 0 switch

- **GIVEN** `NERGAL_DISABLE_KITTY=true` and `NERGAL_KITTY_QUERY=no`
- **WHEN** Nergal reads the kitty switches
- **THEN** kitty SHALL be on and the answer SHALL be on, as the gate reads them

### Requirement: Virtual images stay under a live budget per terminal

The images in Nergal's virtual image store SHALL count while they exist, per terminal: each image at the larger of width × height × 4, its stored byte length and 4 KiB, and each image as one virtual placement. The live totals SHALL never exceed 256 MiB and 1024 images. Replacing an image (a virtual transmission to a held id) SHALL refund the old entry before the new one is checked, and a delete that removes images from the store (`d=a`, `d=A`, `d=i`, `d=I`) SHALL refund them. A virtual transmission that would take a live total past its limit SHALL be dropped, the held entry for that id SHALL stay unchanged, and the drop SHALL be logged; the terminal SHALL NOT count as having reached a cap and SHALL show no notice, because the budget recovers when images are deleted. Virtual images SHALL NOT count toward the lifetime totals and SHALL NOT be dropped by a terminal that reached a lifetime cap. A kitty delete by id SHALL reach the emulator, and count toward the lifetime delete cap, only once the terminal has forwarded at least one transmission to the emulator. A kitty delete of all images SHALL reach the emulator, and count, only when a transmission or a placement reached the emulator since the last delete of all images that reached it. A delete that does not reach the emulator SHALL only update the store. Reaching a lifetime cap SHALL NOT cancel a virtual transmission whose chunks are still arriving.

#### Scenario: A preview loop stays drawable

- **GIVEN** a terminal whose live budget is set to 4 images and 1 MiB
- **WHEN** a program transmits 500 images of 100x100 RGBA with `a=T,U=1,q=2,C=1,i=7`, each followed by its placeholder cells, and sends `q=2,a=d,d=A` between previews
- **THEN** every preview SHALL draw image runs, the store SHALL hold at most one image, and no notice SHALL be shown

#### Scenario: Repeated deletes of all images reach the emulator once

- **GIVEN** a terminal where `chafa` placed one image through the emulator
- **WHEN** a program then sends `q=2,a=d,d=A` 5000 times, with only virtual transmissions between them
- **THEN** exactly one of those deletes SHALL reach the emulator, and no notice SHALL be shown

#### Scenario: A cap reached mid-transfer keeps the virtual image

- **GIVEN** 8 images stacked on the cells at the cursor
- **WHEN** one read carries a ninth placement at the cursor and then the first chunk (`m=1`) of `a=T,U=1,q=2,f=32,s=20,v=40,i=42,c=2,r=2`, and the next read carries its final chunk (`m=0,q=2`)
- **THEN** the ninth placement SHALL be dropped and the notice shown, and the store SHALL hold image 42

#### Scenario: Replacing the same id refunds the old image

- **GIVEN** a terminal whose live budget is set to 1 MiB
- **WHEN** 100 images of 256x256 RGBA (256 KiB each) are transmitted with `a=T,U=1,c=1,r=1,i=9` and no delete
- **THEN** every one SHALL be kept in turn, and the live bytes SHALL stay at 256 KiB

#### Scenario: Live bytes never exceed the budget

- **GIVEN** a terminal whose live budget is set to 1 MiB
- **WHEN** 256x256 RGBA images are transmitted with `a=T,U=1,c=1,r=1` to ids 1 to 5
- **THEN** ids 1 to 4 SHALL be kept, id 5 SHALL be dropped, the live bytes SHALL be 1 MiB, and no notice SHALL be shown
- **AND WHEN** the program then sends `a=d,d=I,i=1` and transmits id 5 again
- **THEN** id 5 SHALL be kept

#### Scenario: The live image count is capped

- **GIVEN** a terminal whose live budget is set to 4 images
- **WHEN** 5 distinct 1x1 images are transmitted with `a=T,U=1,c=1,r=1`
- **THEN** the first 4 SHALL be kept and the last SHALL be dropped, with no notice

#### Scenario: The default budget holds 256 MiB and 1024 images

- **GIVEN** a terminal with the default limits
- **WHEN** 4096x4096 RGBA images (64 MiB each) are transmitted with `a=T,U=1,c=1,r=1` to ids 1 to 5, then all are deleted with `a=d,d=A`, then 1025 distinct 1x1 images are transmitted the same way
- **THEN** ids 1 to 4 SHALL be kept and id 5 dropped, and later the first 1024 small images SHALL be kept and the last dropped, with no notice

#### Scenario: Deletes without emulator images do not count

- **GIVEN** a terminal that has forwarded no kitty transmission to the emulator
- **WHEN** the PTY output carries `q=2,a=d,d=A` 5000 times
- **THEN** no delete SHALL reach the emulator and no notice SHALL be shown

## MODIFIED Requirements

### Requirement: Grid rows carry inline image placements
Each `GridRow` of a `GridUpdate` SHALL list the image runs it shows, read from the wezterm-term cell attributes of that visible line and from its kitty placeholder cells (requirement "Placeholder cells draw kitty image tiles"). A run SHALL be a maximal sequence of adjacent cells that show contiguous slices of the same image at the same `z`. A run SHALL carry the image hash (hex SHA-256 from wezterm), the first column, the cell span, the source rectangle as fractions of the image (`u0`, `v0`, `u1`, `v1`), the padding in pixels as wezterm reports it (left and top of every cell, right of the last cell, bottom of the last row), and `z`; cells merge into a run only when their left and top padding match. `col` is the terminal column. A row without images SHALL carry no image field. A change in a row's runs SHALL make the differ resend that row.

#### Scenario: Sixel image becomes placements
- **GIVEN** an 80x24 terminal with 800x480 pixel geometry (10x20 px cells)
- **WHEN** the app writes a 64x48 sixel image at column 0 of row 0
- **THEN** rows 0, 1 and 2 each carry one run with column 0 and span 7
- **AND** row 0's run has `v0` = 0 and row 2's run has `v1` = 1

#### Scenario: iTerm2 image becomes placements
- **GIVEN** the same terminal
- **WHEN** the app writes an OSC 1337 `File=inline=1` PNG of 64x48 pixels at the cursor
- **THEN** the covered rows carry runs whose hash matches the image fetched by `terminal_image`

#### Scenario: Overwriting the cells removes the placement
- **GIVEN** row 0 shows an image run
- **WHEN** the app clears the screen (`ESC[2J`) or prints text over every covered cell
- **THEN** the next grid update resends row 0 without image runs

#### Scenario: Image rows resend when only the image changes
- **GIVEN** the differ has emitted a row showing image A
- **WHEN** the app replaces it with image B of the same size and the text is unchanged
- **THEN** the next grid update includes that row with image B's hash

#### Scenario: A placeholder row resends when its image arrives
- **GIVEN** the differ has emitted a row of placeholder cells for image 42 while the store holds no image 42
- **WHEN** the app transmits image 42 with `a=T,U=1` and the text is unchanged
- **THEN** the next grid update includes that row with image 42's runs

### Requirement: Image bytes are fetched once per terminal
The backend SHALL keep, per terminal, a registry from image hash to the image data that visible rows reference (wezterm's images and the virtual images Nergal keeps), without extending the image's lifetime. A command `terminal_image(session_id, hash)` SHALL return that image as a raw IPC response that the frontend receives as bytes (an `ArrayBuffer`, never a JSON array): a header of 1 kind byte (0 = RGBA pixels, 1 = encoded file), a little-endian u32 width and a little-endian u32 height (the image's pixel size for both kinds), then the bytes. Image bytes SHALL never be part of a `GridUpdate`. It SHALL return an error for an unknown or malformed hash and for an image no longer held by the emulator or by Nergal's virtual image store. It SHALL NOT block the main thread or hold the global PTY maps while it copies or decodes bytes.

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

### Requirement: Only safe kitty graphics actions reach the emulator

The system SHALL drop every parsed kitty graphics action except these, under these conditions:
- a transmission (`a=t` or `a=T`) with direct data, no compression, format 24-bit RGB, 32-bit RGBA or no format (RGBA), width and height each between 1 and 4096, no image number, and exactly width × height × bytes-per-pixel decoded bytes;
- a placement (`a=T`, or `a=p` with an image id of at least 1 and no image number), with explicit columns between 1 and the terminal's columns, explicit rows between 1 and the terminal's rows, the source rectangle starting at the image origin (`x` and `y` absent or 0), and explicit width and height above zero when given;
- a delete of all images or of one image by id (`a=d` with `d=a`, `d=A`, `d=i` or `d=I`).
An `a=T` or `a=p` with `U=1` SHALL never reach the emulator; it is handled by requirement "Nergal keeps kitty virtual placements". Queries (`a=q`), animation frames (`a=f`), frame composition (`a=c`), other media, compression, PNG (accepted only for virtual images), other formats and other delete variants SHALL be dropped; a query may be answered by Nergal itself (requirement "Nergal answers the kitty graphics query"). Every forwarded action SHALL be applied with quiet verbosity, so the emulator never writes a kitty reply to the PTY. Every forwarded placement and delete SHALL carry no placement id, so the emulator holds at most one placement per image id and a placement over cells that already hold images never copies those images again. The gate SHALL forward every transmission with its decoded bytes, decoding with the emulator's own base64 rules: the standard alphabet, required padding, and ignored trailing bits, which `chafa` emits. It SHALL collect the chunks of a chunked transmission, decoding each chunk, and SHALL forward one complete transmission, or drop it whole; a continuation chunk SHALL carry only direct data, the more-data flag and the quiet key `q` (Claude Code sends `m=1,q=2`), and any other kitty action before the final chunk SHALL drop the transfer. The emulator's chunk accumulator SHALL never be used.

#### Scenario: A direct RGBA image is placed

- **WHEN** the PTY output carries `ESC _ G a=T,f=32,s=2,v=2,i=1,c=1,r=1 ; /wAA/wD/AP8AAP///////w== ESC \`
- **THEN** the emulator SHALL place the image

#### Scenario: File, temp-file and shared-memory media never touch the file system

- **GIVEN** a file at a temporary path P
- **WHEN** the PTY output carries kitty actions with `t=f`, `t=t` and `t=s` naming P, as transmissions, as queries, and as continuation chunks
- **THEN** P SHALL still exist with its content unchanged, and nothing SHALL be placed

#### Scenario: No kitty reply reaches the PTY

- **WHEN** the PTY output carries `a=q,i=31,s=1,v=1,t=f,f=32` naming an existing file, a transmission with `I=5`, and a valid transmission with `q=0`
- **THEN** nothing SHALL be written to the PTY

#### Scenario: Compression, animation and PNG are dropped

- **WHEN** the PTY output carries kitty actions with `o=z`, `a=f`, `a=c` and `f=100`
- **THEN** none SHALL change the grid

#### Scenario: A degenerate placement cannot crash the app

- **WHEN** the PTY output carries placements of a forwarded 2x2 image with `w=0,c=1,r=1`, `x=1,c=1,r=1`, `y=1,c=1,r=1`, `w=00,c=1,r=1`, `c=4000000000,r=1`, no `c`, no `r`, and `a=p,i=0`
- **THEN** none SHALL reach the emulator, and the app SHALL keep running

#### Scenario: Cached dimensions cannot crash the app

- **WHEN** the PTY output carries `a=t,i=1,f=32,s=1,v=4` with 16 zero bytes, then `a=T,f=32,s=4,v=1,x=2,c=1,r=1` with the same 16 bytes
- **THEN** the second action SHALL be dropped, and the app SHALL keep running

#### Scenario: A forwarded placement over cached dimensions draws

- **WHEN** the PTY output carries `a=t,i=1,f=32,s=1,v=4` with 16 zero bytes, then `a=T,f=32,s=4,v=1,w=4,c=1,r=1` with the same 16 bytes
- **THEN** the app SHALL keep running and the snapshot SHALL carry an image run

#### Scenario: A size mismatch is dropped

- **WHEN** a transmission declares `s=2,v=2,f=32` and carries 12 decoded bytes
- **THEN** it SHALL be dropped

#### Scenario: A chunked transfer is forwarded once

- **WHEN** a transmission arrives in three chunks (`m=1`, `m=1`, `m=0`) whose decoded bytes match its size, with base64 padding inside a middle chunk
- **THEN** the emulator SHALL receive one complete transmission with the decoded bytes

#### Scenario: Continuation chunks may carry q

- **WHEN** a transmission `a=T,f=32,s=2,v=2,i=1,c=1,r=1,m=1` arrives with the first 12 base64 characters of the 2x2 image, then `m=0,q=2` with the rest
- **THEN** the emulator SHALL receive one complete transmission with the 16 decoded bytes

#### Scenario: An interrupted or oversized transfer is dropped whole

- **WHEN** a chunked transfer exceeds its declared size, or another kitty action, or a continuation with any key besides `m` and `q`, arrives before its `m=0`
- **THEN** nothing of that transfer SHALL reach the emulator

#### Scenario: Placements with placement ids stay linear

- **WHEN** a forwarded 1x1 image is placed 30 times with `p=1` to `p=30`, `c=16,r=8`, each after `ESC [H`, in an 80x24 terminal
- **THEN** the emulator SHALL hold at most 128 image cells for it, and every image cell SHALL hold at most one image

#### Scenario: Placing an unknown image changes nothing

- **WHEN** the PTY output carries `a=p,i=99,c=1,r=1` and no image 99 was forwarded
- **THEN** the grid SHALL not change, and the app SHALL keep running

#### Scenario: A virtual placement never reaches the emulator

- **WHEN** the PTY output carries `a=T,U=1,q=2,f=32,s=2,v=2,i=1,c=1,r=1` with the 2x2 image, then `a=p,U=1,i=1,c=1,r=1`
- **THEN** no kitty action SHALL reach the emulator

### Requirement: Kitty memory stays under a lifetime cap per terminal

The system SHALL keep, per terminal and for the terminal's whole life, these forwarded totals: image bytes, counting each transmission at the larger of width × height × 4 and 4 KiB; placed cells, counting each placement at columns × rows; and the number of transmissions, placements and deletes. It SHALL never forward an action that would take any total past its cap: 256 MiB of image bytes, 131,072 cells, 4096 transmissions, 1024 placements and 4096 deletes. An `a=T` SHALL count as one transmission and one placement, and SHALL be dropped whole if either would pass a cap. The totals SHALL never decrease, because the emulator retains at most what it was given and its deletes cannot be trusted to free it. These totals and caps SHALL cover only actions bound for the emulator; virtual images follow requirement "Virtual images stay under a live budget per terminal", and a delete counts only when it reaches the emulator. When a terminal reaches the byte, cell, transmission or placement cap, every later transmission and placement bound for the emulator SHALL be dropped; deletes SHALL keep passing until their own cap, so a program can still remove what it drew. Before a placement reaches the emulator, the system SHALL check the cells it covers; if any of them already holds 8 images, the placement SHALL be dropped and the terminal SHALL count as having reached a cap. Virtual placements cover no emulator cells and SHALL skip this check. The first time a terminal reaches a cap, the system SHALL log it and SHALL show the user a notice that kitty images are paused in that terminal until it is reopened.

#### Scenario: Repeated placements stop at the cell cap

- **WHEN** a forwarded 1x1 image is placed 10,000 times with `c=80,r=24` in an 80x24 terminal
- **THEN** at most 68 placements SHALL reach the emulator (68 × 1920 = 130,560 cells)
- **AND** the image cells held by the emulator in the screens and the scrollback SHALL be at most 131,072

#### Scenario: Retransmissions stop at the byte cap

- **WHEN** 4096x4096 RGBA images (64 MiB each) are transmitted again and again, to the same id and to new ids
- **THEN** at most 4 transmissions SHALL reach the emulator

#### Scenario: Tiny transmissions stop at the count cap

- **WHEN** 10,000 1x1 images are transmitted to distinct ids
- **THEN** at most 4096 transmissions SHALL reach the emulator

#### Scenario: Deletes pass after the byte cap

- **GIVEN** a terminal reached its byte cap
- **WHEN** the PTY output carries `a=d,d=i,i=1`
- **THEN** the delete SHALL reach the emulator

#### Scenario: Reaching a cap shows a notice once

- **WHEN** a terminal reaches a cap, and later kitty actions keep arriving
- **THEN** the user SHALL see one notice that kitty images are paused in that terminal

#### Scenario: A ninth stacked image pauses kitty images

- **WHEN** 9 distinct 1x1 images are each placed once with `c=2,r=2,C=1` at the same cursor position
- **THEN** the first 8 SHALL reach the emulator, the ninth SHALL be dropped, and the user SHALL see the notice

#### Scenario: The worst stacking stays cheap

- **WHEN** 1024 distinct 1x1 images are each placed once with `c=16,r=8,C=1` at the same cursor position, then the grid is snapshotted three times, then all images are deleted with `a=d,d=a`
- **THEN** each of the 8 rows SHALL carry exactly 8 runs, and the whole sequence SHALL finish in under 2 seconds in a release-profile test

#### Scenario: The cap is per terminal

- **WHEN** one terminal reaches its cap
- **THEN** another terminal SHALL still accept kitty images

#### Scenario: Virtual images do not count toward the lifetime totals

- **WHEN** 5000 1x1 images are transmitted with `a=T,U=1,c=297,r=297,i=3`, replacing each other
- **THEN** the last SHALL be kept, no notice SHALL be shown, and a forwarded `a=T,f=32,s=2,v=2,i=1,c=1,r=1` afterwards SHALL still reach the emulator

#### Scenario: A paused terminal keeps virtual images

- **GIVEN** a terminal that reached its byte cap for emulator images
- **WHEN** the PTY output carries `a=T,U=1,q=2,f=32,s=2,v=2,i=42,c=1,r=1` with the 2x2 image
- **THEN** the store SHALL hold image 42, and its placeholder cells SHALL draw

#### Scenario: Virtual placements skip the stack check

- **WHEN** 9 distinct 1x1 images are each transmitted with `a=T,U=1,c=2,r=2` at the same cursor position
- **THEN** all 9 SHALL be kept, and no notice SHALL be shown
