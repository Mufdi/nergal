## Context

FRI-646, walk of 2026-12-02. In a Nergal terminal, `chafa <animated gif>`:
- with `-f kitty`, shows the "kitty images paused" notice and stops;
- with `-f sixel`, plays, but the image climbs one row per frame;
- with `-f iterm`, works (FRI-612 animates iTerm2 GIFs in the frontend).

Evidence: a capture of chafa 1.8.0 (the Ubuntu package on the dev machine) at `-s 40x15`, 1.5 s.

- Kitty: 50 frames. Each frame is `a=T,f=32,s=320,v=72,c=40,r=9,m=1` in chunks, with no image id, then `\n` and `ESC [ 9 A`. wezterm stores an id-less image under id 0 (`WZ/term/src/terminalstate/kitty.rs:753-756`), skips the replace-by-id logic for id 0 (`:38`, `:103`), and attaches the image on top of whatever the cells hold (`attach_image`, `WZ/termwiz/src/cell.rs:444-455`). On the ninth frame, the stack-depth check of FRI-613 Revision 2 drops the placement and trips the cap (`session.rs:414-416`). The archived design listed this as an accepted limit (`openspec/changes/archive/2026-11-26-kitty-graphics-canvas/design.md:103`). Even without the stack check, the lifetime caps (1024 placements, 256 MiB) stop a looping GIF within a minute.
- Sixel: 50 frames. Each frame is a DCS with raster size `"1;1;320;72`, whose data ends with `-` after its last band, then `ESC [ 9 A` with no newline. wezterm leaves the cursor on the image's last text row (`WZ/term/src/terminalstate/image.rs:220-247`), so `ESC [ 9 A` lands one row above the image's top. chafa 1.8 relies on xterm moving the text cursor with the trailing `-`. Upstream chafa removed the trailing `-` in June 2024 and now emits its own newline (hpjansson/chafa#192). xterm, foot and WezTerm leave the cursor on the last image row when there is no trailing `-`.

`WZ` = the pinned wezterm checkout, tag `20240203-110809-5046fc22`. It is not forked (user, FRI-613).

yazi previews only the first frame of a GIF in every terminal: its previewer decodes one frame (`DynamicImage`), and the maintainer closed the feature request into the roadmap list (sxyazi/yazi#1195, #51). Nothing to change in Nergal.

## Goals / Non-Goals

**Goals:**
- `chafa -f kitty` and `chafa -f sixel` animate a GIF in place, with no notice, for as long as chafa runs.
- Kitty memory stays bounded: the FRI-613 lifetime caps keep holding for everything except the one replacement this change allows.
- Old and new chafa both draw sixel images where they expect.

**Non-Goals:**
- Kitty animation frames (`a=f`, `a=c`): still dropped.
- Replacement for images that name an id, or for placements that only partly overlap.
- Animating yazi previews.
- Matching xterm for every sixel cursor detail (DEC band rounding, `?8452` column rules beyond today's emulator behavior).

## Decisions

### D1. In-place replacement of an id-less kitty image (user, 2026-12-03)

An id-less `a=T` placed at exactly the spot of the previous id-less image reuses that image's id. The emulator then replaces it on its own path: `record_id_to_data` drops the old data (`WZ/.../kitty.rs:37-44`) and `kitty_img_place` removes the id's previous placement from every cell of its recorded rows before drawing (`kitty.rs:103-105`, `:292-330`). The stack stays at one image. The gate subtracts the old image's charge from the totals.

"Exactly the spot" means four checks, all at apply time:
1. same screen (primary or alternate);
2. same anchor: the cursor's stable row and column now equal the ones recorded when the old image was placed;
3. same columns × rows;
4. intact: every cell of that rectangle holds the old image id now.

Check 4 is what keeps the refund honest. wezterm removes the old placement by the stable rows it recorded, and Nergal recorded the same stable rows. When lines moved (IL, DL, scroll regions, resize) or text overwrote a cell, some cell of the rectangle no longer holds the image, check 4 fails, the new frame gets a new id, and nothing is refunded. That is today's behavior for that case.

Alternatives (asked, user chose D1):
- Live counts for every cap, refunded on every delete. Rejected by FRI-613 D4: wezterm's deletes miss cells after screen switches, line moves and resizes, and every miss would be unbounded memory.
- Raise the stack depth and placement caps. Only delays the notice: a looping GIF reaches any lifetime cap, and a deeper stack costs O(depth²) clones per placement.
- Delete the old image with an explicit `a=d,d=I` before placing the new one under a fresh id. Same effect, but it spends the delete cap and adds an action; id reuse uses wezterm's native replacement.

### D2. Gate-owned ids for id-less transmissions

To reuse an id, Nergal must know it. The gate gives every forwarded id-less `a=T` an id from its own range, counting down from `u32::MAX - 1`, and keeps a record per gate id: its charge (bytes, cells), and, once placed, its screen, anchor and footprint. The gate writes the id into the forwarded transmission. Programs never learn it: every forwarded action is quiet, so no reply carries it.

Why not `u32::MAX`: a gate id becomes wezterm's `max_image_id` (`kitty.rs:831`), and an image number (`I=`) would make wezterm compute `max_image_id + 1` (`kitty.rs:759`), which overflows at `u32::MAX`. The gate already drops every action with an image number (`kitty_gate.rs:466`, `:837`); the range start keeps one more step of margin, and a test pins the invariant that no `I=` action reaches the emulator.

One anchor, one record: when the session records the placement of a fresh gate id, it drops the anchor of any older record with the same key (screen, anchor, footprint). Without this, a frame that failed the intact check (for example after tty echo landed on the anchor row) would leave two records on one key, the lookup could keep finding the stale one, and the stack would grow back to 8 (iprev round 1).

Behavior change in wezterm's maps: today every id-less image overwrites the id-0 slot of `id_to_data`. With gate ids, each id-less image that is not replaced keeps its own `id_to_data` and `placements` entry until it is deleted. This stays bounded by the lifetime caps, which already charge every such image.

Pre-claimed ids (adversarial review): a program can use a future gate id before the gate hands it out. Its cells would then carry the id that the gate later assigns, the intact check would trust them, and a refund could free nothing while wezterm keeps the real frame in moved rows. So the gate keeps a set of every id that a program's kitty action brought to the emulator, and `assign_gate_id` skips those ids. The set grows only with forwarded actions, so the transmission, placement and delete caps bound it. Delete-all does not clear it, because orphaned cells may still carry those ids.

Collision: gate ids are deterministic, so any stream (a `cat` of a file, a hostile program) can name one. When any judged kitty action names an id that is in the gate's records (a transmission, a placement `a=p` or a delete), the gate forgets that record (no refund) and the action is judged as today. This keeps one invariant: a gate id reaches the emulator only through its own `a=T` and in-place replacements, so wezterm's recorded rows for it always equal the anchor Nergal checks. Without the `a=p` part, `CSI L` plus `a=p,i=<gate id>` at the old anchor would make wezterm detach only the recorded rows, leave a charged-for frame in the moved row, and pass the intact check, so each cycle would refund memory wezterm still holds (iprev round 2).

Records are bounded: one per forwarded id-less image, and forwarded images are bounded by the 4096-transmission lifetime cap minus refunds. A refund removes the replaced record's charge but keeps the record, now holding the new frame's charge; so the record count never grows from replacements. A delete-all (`a=d,d=a`) or a delete of a gate id forgets the affected records without refunds.

Alternatives:
- Read the id wezterm assigned from the cell after placement (`ImageCell::image_id`, `WZ/termwiz/src/image.rs:158`). The cell's list is sorted by z-index, and equal z-indexes do not fix which entry is the newest, so the read is ambiguous.
- Keep id-less images at wezterm's id 0. wezterm never replaces id 0, so Nergal could not address one frame without addressing all of them.

### D3. Where each check lives

The gate charges and rewrites at judge time; it does not know the cursor. The session applies the admitted items in order and already flushes before every placement to run the stack check (`session.rs:405-435`), so the cursor is current there. The session therefore decides the replacement:
- the gate emits the id-less `a=T` with a fresh gate id and charges it at judge time, as today. Signal: each record has an explicit state, `Fresh` (assigned in `forward`, not applied yet), `Placed` (anchored) or `Unanchored` (an older record whose key a newer placement took). The session asks the gate `is_fresh(id)`, so `GateItem` keeps its variants;
- at apply time, after the flush, the session looks for a matching record (D1 checks 1–4);
- the stack check runs next; on a match it does not count the old id, because the emulator removes it before drawing;
- only when the placement passes and joins the batch does the session rewrite the action's id to the old id and ask the gate to settle: refund the old charge, move the new charge onto the old record, retire the fresh id. On no match it records screen, anchor and footprint for the fresh id (dropping any older anchor with the same key).

The replacement does not count as a delete. If the stack check drops the placement, nothing is settled and the old image stays charged.

Order of charging: the gate charges the new image at judge time, before any refund, so a frame that fits only after the refund is dropped, and several frames in one PTY read are all charged before the first settles. For chafa a frame is about 90 KiB of base64, larger than one PTY read, and from the second frame on each charge is matched by a refund, so the totals stay at about one frame. A single frame bigger than the remaining room is dropped as today.

`admit` (the unkeyed FRI-613 entry, `kitty_gate.rs:368`) keeps its signature. It also reaches `forward`, so its id-less `a=T` get gate ids and records too; those records are never placed, never replaced and stay bounded by the transmission cap.

### D4. Sixel: honor a trailing graphics newline, at most one row

After the emulator applies a sixel action, Nergal computes:
- `cell_h` = the emulator's cell height in pixels (same integer division as `WZ/.../image.rs:73`, from the session's pixel geometry);
- `h_cells` = image height in cells, rounded up (`image.rs:136-137`), using `Sixel::dimensions()` (`WZ/termwiz/src/escape/mod.rs:292-331`);
- `y_end` = 6 × number of `SixelData::NewLine` items;
- `extra` = `y_end / cell_h − (h_cells − 1)`, clamped to 0..=1.

When `extra` is 1, the image was accepted, and neither `?80` nor `?8452` is on, Nergal applies one `LineFeed` control action right after the sixel action, before the next action. The line feed follows the emulator's rules: with LNM on it also returns to column 0, and outside left/right margins it does not scroll (`WZ/.../performer.rs:363-383`). xterm's own move after a trailing `-` is a plain index; the difference only shows under LNM or DECLRMM, which chafa does not use.

Which chafa images get the row: chafa sizes the image as `rows × cell_h` from the PTY's pixel geometry, which Nergal sets to the emulator's geometry (`src-tauri/src/pty.rs:593-607`). With a trailing `-` after every band, `y_end = 6 × ceil(h / 6)`, which is at least `h` and less than `h + cell_h` for cells of 6 px or more, so `y_end / cell_h = rows` and `extra` = 1. Current chafa (no trailing `-`) gets `y_end < h` and `extra` = 0. If a tool pads the raster height to a multiple of 6, wezterm already rounds `h_cells` up one row and `extra` is 0.

Mode tracking: wezterm keeps `sixel_display_mode` and `sixel_scrolls_right` private (`WZ/term/src/terminalstate/mod.rs:300,361`). Nergal tracks them from the parsed `SetDecPrivateMode`/`ResetDecPrivateMode` for codes 80 and 8452, and clears both on `EscCode::FullReset`, the only reset that clears them in wezterm (`WZ/.../performer.rs:662-684`). Soft reset leaves them alone in wezterm too.

The cap of one row keeps a hostile stream of `-` from scrolling the screen, and covers every cell height of 6 px or more.

Alternatives:
- Always add one row after a sixel (xterm-like "cursor below"). Breaks current chafa and every tool that emits its own newline: their text would land two rows below the image.
- Upgrade wezterm. Ruled out (FRI-613: no fork, and the pinned tag is old).
- Detect the modes from the cursor before and after. A one-row image leaves the cursor unchanged with and without `?80`, so the result is ambiguous.

### Flow

```mermaid
flowchart TD
  P[PTY bytes] --> G[APC guard + termwiz parser]
  G --> K{kitty action?}
  K -- no --> A[apply actions in order]
  K -- yes --> GT[KittyGate: allowlist, caps, gate id for id-less a=T]
  GT --> S[session apply_items]
  S --> M{fresh gate image matches a record? screen, anchor, c x r, intact}
  M -- yes --> SCX[stack check without the old id]
  M -- no --> SC[stack check]
  SCX -- passes --> R[rewrite to old id, gate refunds old charge]
  SC -- passes --> N[record screen, anchor, c x r; drop older anchor with same key]
  SCX -- full --> D[drop, cap notice]
  SC -- full --> D
  R --> A
  N --> A
  A --> X{sixel action?}
  X -- yes --> L{trailing '-' row below, ?80 off, ?8452 off, accepted}
  L -- yes --> LF[apply one LineFeed]
  L -- no --> NEXT[next action]
  LF --> NEXT
  X -- no --> NEXT
```

## Risks / Trade-offs

- [A refund while wezterm still holds the old image] → only when all covered cells hold it (check 4), so wezterm's row-based removal finds it. A resize that rewraps an image row into two rows could leave a copy outside the rectangle; that copy lives in grid cells, which the grid's size bounds, and the 8-image stack cap still holds per cell. Accepted.
- [A program names a gate id] → any kitty action naming it (transmission, `a=p`, delete) makes the gate forget the record before the action is judged; that image loses in-place replacement and its charge stays in the totals.
- [wezterm's 16-entry image cache keeps replaced frames] → `image_cache` (`WZ/term/src/terminalstate/mod.rs:571`, `LruCache::new(16)`) holds up to 16 recent images outside the totals, at most 16 × 64 MiB. It is bounded, and sixel and iTerm2 images already pass through it. Accepted.
- [Semi-transparent frames] → a replaced frame no longer shows through the next one. chafa sends fully composed frames, so nothing changes for it.
- [Sixel tools that send a trailing `-` and also their own newline] → they get one more row than in WezTerm, the same as in xterm.
- [Cell heights under 6 px] → the extra row is capped at one; such cells do not occur with Nergal's font sizes.

## Migration Plan

No data or config. Revert the commit to roll back.

## Open Questions

None.

## Revision 1: the sixel rule follows the trailing `-`, not the pixel arithmetic (walk, 2026-12-03)

**What failed.** In the walk, `chafa -f sixel` stayed in place in the quake terminal but still climbed in a session terminal. The two terminals use the same geometry path (`pty_size_for` → `clamp_pixel_geometry`, `src-tauri/src/pty.rs:594-608`, and `resize_with_pixels`, `pty.rs:1446-1448`), so the PTY and the emulator agree; the difference is the cell height.

**Evidence.** chafa 1.8 run in a PTY with 40 rows and different cell heights:

| cell height | raster height | `ESC [ n A` | row the D4 rule left the cursor on |
|---|---|---|---|
| 17 | 438 | 26 | 25 (one too high) |
| 18 | 432 | 24 | 24 |
| 19 | 432 | 23 | 22 (one too high) |
| 20 | 438 | 22 | 21 (one too high) |

chafa 1.8 cuts the sixel height down to a multiple of 6, ends every band with `-`, and always steps back `n` = the image height in cells. So it expects the cursor on the row right after the image, whatever the cell height. D4's `y_end / cell_h` arithmetic reached that row only when the cell height is a multiple of 6. The D4 "Which chafa images get the row" paragraph assumed `h = rows × cell_h`, which is wrong for chafa 1.8.

**Decision.** The extra row depends only on the framing: when the image data ends with a `-` after its last band (ignoring color and carriage-return items after it), the image is accepted, and neither `?80` nor `?8452` is on, Nergal applies one `LineFeed`. The cursor then sits on the row after the image (`h_cells` rows below the top). Current chafa sends no trailing `-` and gets no extra row, as before. The `y_end`, `cell_h` and `extra` arithmetic of D4 is dropped; the mode tracking, the one-row cap and the apply path stay.

**Alternatives.** Keep the arithmetic and round `y_end` up to a whole cell: still couples the rule to how a tool rounds its raster, and gives the same answer as the framing rule for every case measured. Match xterm's exact pixel rule: xterm drifts with chafa 1.8 at these cell heights too, so it is not the target; the realistic program is.
