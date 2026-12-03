# Evidence: chafa-gif-animation (FRI-646)

## Planning (2026-12-03)

- Root cause, kitty: chafa 1.8 `-f kitty` sends each frame as an id-less chunked `a=T,f=32,s=320,v=72,c=40,r=9`, then `\n` and `ESC [ 9 A` (50 frames in 1.5 s). wezterm stacks id-less images (id 0), so the 8-deep stack check trips at frame 9.
- Root cause, sixel: chafa 1.8 frames are a DCS with raster `"1;1;320;72` whose data ends with `-`, then `ESC [ 9 A`, no newline. wezterm leaves the cursor on the last image row, so each frame climbs one row.
- yazi: first frame only in every terminal (sxyazi/yazi#1195).
- User decision: in-place replacement for id-less kitty frames.
- iprev (opus): R1 REVISE, R2 REVISE, R3 APPROVED. `openspec validate` green.
