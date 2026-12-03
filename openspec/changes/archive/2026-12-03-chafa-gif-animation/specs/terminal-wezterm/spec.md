## MODIFIED Requirements

### Requirement: Nergal parses the PTY output and applies the actions

The system SHALL parse every terminal's PTY output with its own termwiz parser, from the same wezterm revision as the emulator, and SHALL apply the resulting actions to the emulator with `perform_actions`. Every action other than a kitty graphics action SHALL be applied unchanged and in order, with one addition: after a sixel image that ends with a graphics newline, one line feed follows it (requirement "A sixel image that ends with a graphics newline moves the cursor one row lower"). The emulator's own byte parser SHALL NOT be used, so the kitty gate and the emulator never disagree on where a sequence starts or ends.

#### Scenario: Ordinary output is unchanged

- **WHEN** the PTY output carries `hello`, `ESC [ 31 m`, `world` and `ESC ] 0 ; title BEL`
- **THEN** the grid and the title SHALL be the same as with the emulator's own parser

#### Scenario: A sequence split across reads is parsed once

- **WHEN** one PTY read ends with `ESC [ 3` and the next starts with `1 m red`
- **THEN** `red` SHALL be printed in red

### Requirement: Kitty memory stays under a lifetime cap per terminal

The system SHALL keep, per terminal and for the terminal's whole life, these forwarded totals: image bytes, counting each transmission at the larger of width × height × 4 and 4 KiB; placed cells, counting each placement at columns × rows; and the number of transmissions, placements and deletes. It SHALL never forward an action that would take any total past its cap: 256 MiB of image bytes, 131,072 cells, 4096 transmissions, 1024 placements and 4096 deletes. An `a=T` SHALL count as one transmission and one placement, and SHALL be dropped whole if either would pass a cap. The totals SHALL decrease only through in-place replacement (below), because the emulator retains at most what it was given (plus its own 16-entry image cache) and its deletes cannot be trusted to free it. These totals and caps SHALL cover only actions bound for the emulator; virtual images follow requirement "Virtual images stay under a live budget per terminal", and a delete counts only when it reaches the emulator. When a terminal reaches the byte, cell, transmission or placement cap, every later transmission and placement bound for the emulator SHALL be dropped; deletes SHALL keep passing until their own cap, so a program can still remove what it drew. Before a placement reaches the emulator, the system SHALL check the cells it covers; if any of them already holds 8 images, the placement SHALL be dropped and the terminal SHALL count as having reached a cap. Virtual placements cover no emulator cells and SHALL skip this check. The first time a terminal reaches a cap, the system SHALL log it and SHALL show the user a notice that kitty images are paused in that terminal until it is reopened.

The system SHALL give every forwarded `a=T` that names no image id an image id of its own, from a range counted down from 4,294,967,294, skipping every id that a kitty action of the program already brought to the emulator, and SHALL remember for each such image the screen (primary or alternate), the anchor cell (the stable row and the column of the cursor when it was placed) and its columns × rows. Remembering a placement SHALL drop the anchor of any older remembered image with the same screen, anchor cell and columns × rows, so one anchor names at most one image. In-place replacement: when a forwarded `a=T` without an image id is about to be placed on the same screen, at the same anchor cell and with the same columns × rows as a remembered image, and every cell of that rectangle still holds the remembered image, the system SHALL forward the new image under the remembered image's id, so the emulator replaces the old image and its placement. The stack check SHALL then not count the remembered image. When the placement reaches the emulator, the system SHALL subtract the old image's bytes, cells, one transmission and one placement from the totals. The new image SHALL be counted when it is admitted, before the placement is applied, so a frame that does not fit before the refund is dropped. The replacement SHALL not count as a delete. When any of these conditions fails, the image SHALL get a new id and SHALL count as a new image. A transmission that names an image id SHALL never be replaced in place and SHALL never be refunded. Any kitty action that names a remembered id (a transmission, a placement `a=p` or a delete), and a delete of all images, SHALL make the system forget those images without a refund, so a remembered id reaches the emulator only through its own `a=T` and in-place replacements.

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

- **WHEN** 9 distinct 1x1 images are each placed once with `i=1` to `i=9`, `c=2,r=2,C=1` at the same cursor position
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

#### Scenario: A chafa kitty animation plays in place

- **GIVEN** an 80x24 terminal with the cursor at row 1, column 1
- **WHEN** the PTY output carries 2000 frames, one per read, each a distinct 2x2 RGBA image sent as `a=T,f=32,s=2,v=2,c=2,r=2` with no image id, followed by `\r\n` and `ESC [ 2 A`
- **THEN** every frame SHALL reach the emulator, rows 1 and 2 SHALL each carry exactly one image run, showing the last frame, and no notice SHALL be shown

#### Scenario: In-place replacement refunds the byte total

- **GIVEN** a terminal whose byte cap is 3 × 4096 bytes
- **WHEN** 10 distinct 32x32 RGBA images (4096 bytes each) are sent as `a=T,f=32,s=32,v=32,c=4,r=2` with no image id, one per PTY read, each at row 1, column 1
- **THEN** all 10 SHALL reach the emulator, the last SHALL be the one drawn, and no notice SHALL be shown

#### Scenario: A failed match does not block later replacements

- **GIVEN** a chafa kitty animation at row 1, column 1 (id-less `a=T,f=32,s=2,v=2,c=2,r=2`, then `\r\n` and `ESC [ 2 A`)
- **WHEN** after the third frame the PTY output carries `ESC [ 1 ; 1 H x ESC [ 1 ; 1 H`, and 2000 more frames follow, one per read
- **THEN** every frame SHALL reach the emulator, cell (2, 2) SHALL hold at most 2 images, and no notice SHALL be shown

#### Scenario: Deletes forget remembered images without a refund

- **GIVEN** a terminal whose placement cap is 3, and an id-less 2x2 image A placed with `c=2,r=2,C=1` at row 1, column 1
- **WHEN** the PTY output carries `a=d,d=a`; then id-less images B and C, each with `c=2,r=2,C=1` at row 1, column 1, one per read; then id-less images D at row 5, column 1 and E at row 9, column 1
- **THEN** B, C (replacing B) and D SHALL reach the emulator, E SHALL be dropped, and the user SHALL see the notice

#### Scenario: An id-less image at another anchor is a new image

- **WHEN** a 2x2 image without an id is placed with `c=2,r=2,C=1` at row 1, column 1, and a second one at row 1, column 5
- **THEN** both SHALL be drawn

#### Scenario: An id-less image of another size stacks

- **WHEN** a 2x2 image without an id is placed with `c=2,r=2,C=1` at row 1, column 1, and a second one with `c=1,r=1,C=1` at the same cell
- **THEN** cell (1, 1) SHALL hold both images

#### Scenario: Overwritten cells stop the replacement

- **GIVEN** a 2x2 image without an id placed with `c=2,r=2,C=1` at row 1, column 1
- **WHEN** `x` is printed at row 2, column 2, and a second 2x2 image without an id is placed with `c=2,r=2,C=1` at row 1, column 1
- **THEN** cell (1, 1) SHALL hold both images, and the totals SHALL count both

#### Scenario: Another screen stops the replacement

- **GIVEN** a 2x2 image without an id placed with `c=2,r=2,C=1` at row 1, column 1 on the primary screen
- **WHEN** the alternate screen is entered with `ESC [ ? 1049 h`, and a second 2x2 image without an id is placed with `c=2,r=2,C=1` at row 1, column 1
- **THEN** the second image SHALL be drawn on the alternate screen, and the first SHALL still be drawn after `ESC [ ? 1049 l`

#### Scenario: A placement naming a remembered id ends its replacement

- **GIVEN** a terminal whose placement cap is 4, and an id-less 2x2 image placed with `c=2,r=2,C=1` at row 1, column 1, which the system remembers under id 4,294,967,294
- **WHEN** the PTY output carries `ESC [ 1 ; 1 H ESC [ L ESC [ 1 ; 1 H`, then `a=p,i=4294967294,c=2,r=2,C=1`, then an id-less 2x2 image with `c=2,r=2,C=1` at row 1, column 1, then an id-less image at row 9, column 1, then one at row 13, column 1
- **THEN** the last image SHALL be dropped and the user SHALL see the notice, because no placement was refunded

#### Scenario: An id the program used first is never handed out

- **GIVEN** the program placed `a=T,f=32,s=1,v=1,i=4294967294,c=1,r=1` at row 10, column 1, and `ESC [ 1 ; 1 H ESC [ L` moved it to row 11
- **WHEN** an id-less 2x2 image is placed with `c=1,r=1,C=1` at row 12, column 1, then `ESC [ 1 ; 1 H ESC [ L` runs, then an id-less 1x1 image is placed with `c=1,r=1,C=1` at row 12, column 1
- **THEN** the first id-less image SHALL not get id 4,294,967,294, the second SHALL not replace it, and both id-less images SHALL still be drawn

#### Scenario: A frame that fits only after the refund is dropped

- **GIVEN** a terminal whose placement cap is 1
- **WHEN** two id-less 2x2 images are sent as `a=T,f=32,s=2,v=2,c=2,r=2,C=1` at row 1, column 1, one per read
- **THEN** the second SHALL be dropped, and the user SHALL see the notice

#### Scenario: An image with an id is never refunded

- **GIVEN** a terminal whose placement cap is 3
- **WHEN** a 2x2 image is sent 5 times as `a=T,f=32,s=2,v=2,i=7,c=2,r=2,C=1` at row 1, column 1
- **THEN** the first 3 SHALL reach the emulator, the fourth SHALL be dropped, and the user SHALL see the notice

## ADDED Requirements

### Requirement: A sixel image that ends with a graphics newline moves the cursor one row lower

After the emulator draws a sixel image, the system SHALL apply one line feed with the emulator's line-feed rules, when all of these hold: sixel display mode (`?80`) is off; sixel-scrolls-right (`?8452`) is off; the emulator accepted the image (width and height above zero, width × height × 4 at most 100,000,000); and the image data ends with a graphics newline (`-`) after its last band, ignoring color and carriage-return items after it. The line feed puts the cursor on the row right after the image, whatever the cell height. The extra movement SHALL be at most one row per image. The system SHALL track `?80` and `?8452` from the parsed set and reset sequences, and SHALL turn both off on a full reset (`ESC c`). The extra row SHALL apply on every path that applies parsed actions, before any action that follows the image.

#### Scenario: chafa 1.8 sixel frames stay in place

- **GIVEN** a terminal with 8-pixel-high cells and the cursor at row 5, column 1
- **WHEN** the PTY output carries 50 frames, each a sixel with raster size `"1;1;16;16` whose data ends with `-` after its last band, followed by `ESC [ 2 A`
- **THEN** after every frame the cursor SHALL be at row 5, and the image runs SHALL cover only rows 5 and 6

#### Scenario: chafa 1.8 frames stay in place when the cell height is not a multiple of 6

- **GIVEN** a terminal with 17-pixel-high cells and the cursor at row 5, column 1
- **WHEN** the PTY output carries 20 frames, each a sixel with raster size `"1;1;32;66` (4 cell rows of 17 px is 68 px, which chafa 1.8 cuts down to a multiple of 6) of 11 bands, each band followed by `-`, then `ESC [ 4 A`
- **THEN** after every frame the cursor SHALL be at row 5, and the image runs SHALL cover only rows 5 to 8

#### Scenario: A trailing graphics newline adds one row

- **GIVEN** a terminal with 8-pixel-high cells and the cursor at row 1, column 3
- **WHEN** a 16x16 sixel whose data ends with `-` after its last band is drawn
- **THEN** the cursor SHALL be at row 3, column 3

#### Scenario: Without a trailing graphics newline the cursor stays on the last image row

- **GIVEN** a terminal with 8-pixel-high cells and the cursor at row 1, column 1
- **WHEN** a 16x16 sixel whose data has no `-` after its last band is drawn
- **THEN** the cursor SHALL be at row 2, column 1

#### Scenario: Many trailing graphics newlines add only one row

- **GIVEN** a terminal with 8-pixel-high cells and the cursor at row 1, column 1
- **WHEN** a 16x16 sixel whose data ends with ten `-` is drawn
- **THEN** the cursor SHALL be at row 3

#### Scenario: Sixel display mode adds no row

- **GIVEN** `ESC [ ? 80 h` was received and the cursor is at row 5, column 5
- **WHEN** a 16x16 sixel whose data ends with `-` is drawn
- **THEN** the cursor SHALL stay at row 5, column 5

#### Scenario: Sixel scrolls right adds no row

- **GIVEN** a terminal with 8x8-pixel cells and `ESC [ ? 8452 h` was received
- **WHEN** a 16x16 sixel whose data ends with `-` is drawn at row 1, column 1
- **THEN** the cursor SHALL be at row 2, column 3

#### Scenario: A full reset turns the modes off

- **GIVEN** `ESC [ ? 80 h` was received, then `ESC c`
- **WHEN** a 16x16 sixel whose data ends with `-` is drawn at row 1, column 1 with 8-pixel-high cells
- **THEN** the cursor SHALL be at row 3

#### Scenario: A rejected sixel adds no row

- **WHEN** a sixel with raster size `"1;1;0;0` and no data, ending with `-`, is received at row 1, column 1
- **THEN** the cursor SHALL stay at row 1, column 1

#### Scenario: The extra row comes before the next action

- **GIVEN** a terminal with 8-pixel-high cells and the cursor at row 1, column 1
- **WHEN** one PTY read carries a 16x16 sixel ending with `-` followed by `X`
- **THEN** `X` SHALL be printed at row 3, column 1

#### Scenario: The rule also applies to reads that carry kitty actions

- **GIVEN** a terminal with 8-pixel-high cells and the cursor at row 1, column 1
- **WHEN** one PTY read carries `a=d,d=a`, then a 16x16 sixel ending with `-`, then `X`
- **THEN** `X` SHALL be printed at row 3, column 1

#### Scenario: A mode set in one read applies in a later read with kitty actions

- **GIVEN** a terminal with 8-pixel-high cells
- **WHEN** one PTY read carries `ESC [ 5 ; 5 H ESC [ ? 80 h`, and the next read carries `a=d,d=a` and a 16x16 sixel ending with `-`
- **THEN** the cursor SHALL stay at row 5, column 5
