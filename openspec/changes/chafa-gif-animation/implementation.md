## Verified codebase facts (do not re-assume)

`WZ` = the pinned wezterm checkout (tag `20240203-110809-5046fc22`, in cargo's git checkouts as `wezterm-*/5046fc2`). Nergal does not fork it.

### Kitty gate and session

- `KittyGate` fields and constructors: `src-tauri/src/terminal/kitty_gate.rs:183-255`. Lifetime totals live in `Totals` (`:78-85`); a per-action charge is `Charge` (`:87-93`); `fits`/`try_charge` (`:792-812`) only ever add.
- `judge` (`:363-433`): `TransmitDataAndDisplay` without `U=1` goes to `judge_transmit(transmit, Some((placement, cells)))` (`:410-425`). `judge_transmit` (`:503-536`) charges nothing yet: it checks `fits` and either opens a `Transfer` (chunked, `more_data_follows`) or calls `forward`. Chunked transfers end in `finish_transfer` → `forward` (`:608-630`).
- `forward` (`:696-723`) is the single place where an emulator transmission is charged (`try_charge`) and built; it rewrites the data to `DirectBin` and forces `Quiet` verbosity. The image id is whatever the program sent (`transmit.image_id`, possibly `None`). This is where a gate id is assigned to an id-less `a=T`.
- `judge_delete` (`:449-501`): `ByImageId` and `All` are the only deletes forwarded; under the keyed path, they also clear the virtual ledger.
- `check_transmit` (`:725-754`) computes the byte charge as `max(w*h*4, MIN_CHARGE)` and one transmission; `placement_cells` (`:888-901`) gives `columns * rows`.
- Every forwarded action is `Quiet` (`:402`, `:711`), so the emulator never replies with an id.
- `TerminalSession::apply_items` (`src-tauri/src/terminal/session.rs:405-435`): for every emulator item with a footprint (`placement_footprint`, `:36-49`) it flushes the pending actions first, so the cursor is current, then runs `stack_is_full` (`:437-467`). This is the hook point for the replacement check (before `stack_is_full`).
- `advance_bytes` (`:335-381`) has a fast path (`:368-375`) that applies a whole batch with `perform_actions` when there is no kitty action and no pending terminator swallow. Every other batch goes through the gate and `apply_items`.
- Cursor and stable rows: `self.terminal.cursor_pos()` (visible row `y`, column `x`) is already used at `session.rs:438`; `screen().visible_row_to_stable_row(vis)` exists (`WZ/term/src/screen.rs:535`); `is_alt_screen_active()` is public on the terminal state (`WZ/term/src/terminalstate/mod.rs:752`).
- Cell image ids: `cell.attrs().images()` lists a cell's `ImageCell`s (used at `session.rs:459-463`); `ImageCell::image_id()` is public (`WZ/termwiz/src/image.rs:158`). Reading lines: `screen.phys_row(row)` + `lines_in_phys_range(phys..phys + 1)` (pattern at `session.rs:452-466`, needed because `with_phys_lines` slices a wrapped ring buffer).
- wezterm replacement by id: `record_id_to_data` drops the old data for a nonzero id (`WZ/term/src/terminalstate/kitty.rs:37-44`); `kitty_img_place` removes the id's previous placements before drawing (`:103-105`), and the removal detaches the id from every cell of every recorded stable row (`:292-330`). An id-less image is stored under id 0 (`:753-756`), and both replacement steps skip id 0 (`:38`, `:103`). `max_image_id + 1` (`:759`) is used only for an image number (`I=`), and `max_image_id` follows the highest id seen (`:831`); the gate drops every action with an image number (`kitty_gate.rs:466`, `:837`), so gate ids never meet that path. Gate ids start at `u32::MAX - 1` for margin.
- wezterm stacks kitty images: `attach_image` inserts by z-index without removing anything (`WZ/termwiz/src/cell.rs:444-455`).
- Image bytes reach the frontend by content hash with weak references (`src-tauri/src/terminal/image_fetch.rs:103-110`), so reusing an image id across frames never serves a stale frame.

### Sixel

- termwiz parses a sixel into `Action::Sixel(Box<Sixel>)`; `Sixel::dimensions()` returns the raster size when present, else the size computed from the data (`WZ/termwiz/src/escape/mod.rs:292-331`). `SixelData::NewLine` is the `-` item.
- wezterm draws it in `TerminalState::sixel` (`WZ/term/src/terminalstate/sixel.rs:10-155`): it rejects images over 100,000,000 bytes at 4 bytes per pixel (`check_image_dimensions`, `WZ/term/src/terminalstate/image.rs:273-285`); with `sixel_display_mode` it draws at the top-left and restores the cursor (`sixel.rs:124-154`).
- Cursor after a sixel: `assign_image_to_cells` moves down `height_in_cells - 1` rows (`image.rs:220-222`) with `height_in_cells = floor(h / cell_h) + (h % cell_h > 0)` (`image.rs:108-137`), and moves right only when `sixel_scrolls_right` (`image.rs:232-247`). `cell_h = pixel_height / physical_rows` (`image.rs:73`).
- The session's cell size uses the same division: `cell_pixels()` (`session.rs:383-388`) from the pixel geometry passed to `TerminalSize` (`session.rs:195-203`, clamped by `clamp_pixel_geometry` so it is never 0 per cell).
- Mode codes: `DecPrivateModeCode::SixelDisplayMode = 80` and `SixelScrollsRight = 8452` (`WZ/termwiz/src/escape/csi.rs:813`, `:858`). wezterm sets and resets them at `WZ/term/src/terminalstate/mod.rs:1714-1719` and `:1871-1876`, and clears both only on `EscCode::FullReset` (`WZ/term/src/terminalstate/performer.rs:662-684`). Soft reset does not touch them.
- A line feed is `Action::Control(ControlCode::LineFeed)`; wezterm applies it with `new_line(false)` inside the margins (`performer.rs:363-375`): scroll at the bottom margin, column unchanged.
- Zero-size sixels already have a regression test (`src-tauri/src/terminal/sixel_zero_pixel_tests.rs`).

### Test helpers

- `session_kitty_tests.rs:50-145` has `session()`, `apc(keys, payload)`, `runs`, `total_runs`, `place_2x2`, `image_cells_on_screen`, `max_images_in_one_cell`, `distinct_pixel_b64`, `held_image_cells`, `place_pixel_at_cursor` (`:513-518`). They are private to that module: copy what a new test file needs, or move shared ones into a small `pub(crate)` test-helper module.
- New test modules are wired with `#[cfg(test)] #[path = "..."] mod ...;` at the end of `session.rs` (`:1465-1498`) or in `mod.rs` (`:28-35`).

## Execution order

1. `kitty_gate.rs`: gate ids and records (D2).
2. `session.rs`: replacement at apply time (D1, D3).
3. New `src-tauri/src/terminal/sixel_cursor.rs`: mode tracker + extra-row rule (D4), pure.
4. `session.rs`: run every applied action through the sixel step, on both paths.
5. Docs: none in `docs/` (no shortcut, no UI). The yazi note lives in design.md.

One Builder, one group per step; tests come first per `tasks.md`.

## Per-section plan

### 1. Gate ids and records (`kitty_gate.rs`)

- Add a gate-owned record map: gate id → `{ charge: Charge (bytes, cells), state: Fresh | Placed(key) | Unanchored }` with `key = { alt_screen, stable_row, col, columns, rows }`, and a next-id counter starting at `u32::MAX - 1`, decremented per assignment. Skip any id already in the map or 0.
- In `forward`, when the action is a `TransmitDataAndDisplay` whose `transmit.image_id` is `None`, assign the next gate id, write it into `transmit.image_id`, and insert a record with the charge just taken and state `Fresh`.
- Signal to the session (decided): no new `GateItem` variant. The session asks `is_fresh(id)` (state is `Fresh`). `admit` (`:284-302`) keeps its signature; it reaches `forward` too, so its id-less `a=T` also get gate ids and records that stay `Fresh`.
- Forget records (no refund) at the start of `judge` when the action names a gate id in any field (`Display.image_id`, `transmit.image_id`, `ByImageId.image_id`), before the action is judged as today; forget all on a forwarded `All` delete.
- New methods for the session: `is_fresh(id)`; `find_anchor(key) -> Option<u32>` (state `Placed(key)`); `record_place(fresh, key)`, which sets the fresh record to `Placed(key)` and any other `Placed(key)` record to `Unanchored`; `settle_replacement(old, fresh)`: subtract the old record's bytes and cells and one transmission and one placement from `totals`, move the fresh charge onto the old record, remove the fresh record.
- `totals` fields are `u64`/`u32`: subtract with `saturating_sub` only where the arithmetic is provably exact; a refund never exceeds what the record was charged.

### 2. Replacement at apply time (`session.rs`)

- In `apply_items`, for an emulator item with a footprint whose image id `is_fresh`: after the flush, compute `alt = is_alt_screen_active()`, `stable_row = visible_row_to_stable_row(cursor.y)`, `col = cursor.x`.
- `find_anchor` for `(alt, stable_row, col, columns, rows)`. If found, check intact: every cell in rows `cursor.y .. cursor.y + rows` (clipped to the screen) and columns `cursor.x .. cursor.x + columns` holds an image whose `image_id()` is the old id. Read lines one by one like `stack_is_full`.
- Run the stack check. On a match, it must not count the old id in each cell's list (the emulator removes it before drawing): give `stack_is_full` an optional id to skip.
- Stack full → drop as today (`mark_capped`), nothing settled, nothing recorded.
- Passes and matched → rewrite the action's image id to the old id, `settle_replacement(old, fresh)`, push to `ready`. Passes, no match → `record_place(fresh, key)`, push to `ready`.

### 3. Sixel rule (`sixel_cursor.rs`)

- `SixelModes { display_mode: bool, scrolls_right: bool }` with `observe(&Action)`: set/reset on `CSI::Mode(Mode::SetDecPrivateMode|ResetDecPrivateMode(DecPrivateMode::Code(SixelDisplayMode|SixelScrollsRight)))`, clear both on `Action::Esc(Esc::Code(EscCode::FullReset))`.
- `fn needs_extra_row(sixel: &Sixel, cell_height: u32, modes: SixelModes) -> bool`: false when either mode is on, when width or height is 0, or when `w * h * 4 > 100_000_000` (mirror of `check_image_dimensions`, computed in `u64`); else true when the last `SixelData` item that is `Data`, `Repeat` or `NewLine` is a `NewLine` (design Revision 1). `cell_height` is no longer used by the rule; keep the parameter only if a locked test calls it with one.

### 4. Apply path (`session.rs`)

- One private helper applies a `Vec<Action>`: it walks the actions, calls `observe` on each, and, after a `Sixel` action whose `needs_extra_row` is true, applies everything up to and including the sixel, then one `LineFeed`, then continues. Without a sixel action it applies the batch in one `perform_actions` call, as today.
- Use it in the fast path (`session.rs:373`) and for every `perform_actions` in `apply_items` (`:412`, `:424`, `:434`). The mode tracker must see every action in order on both paths.

## Per-phase risk

- Phase 1, gate ids collide with a program's ids → forget-on-name rule; test with an explicit `i=4294967294` (the first gate id).
- Phase 1, wezterm `max_image_id + 1` overflow → no `I=` action reaches the emulator; test that `a=T,I=5` after a gate id is dropped and the app keeps running.
- Phase 2, a stale record on the same key → `record_place` drops older anchors; regression test "A failed match does not block later replacements".
- Phase 1, chunked transfers → the id is assigned in `forward`, which both the single-chunk and the chunked paths reach; test with chafa's chunked framing (`session_kitty_tests.rs:575-590` has a captured sample).
- Phase 2, wrong stable row after scroll → anchors use stable rows, which survive scrolling; test a frame placed at the bottom row so the image scrolls the screen.
- Phase 2, refund for a placement that never reached the emulator → settle only after the stack check passes.
- Phase 2, refund while wezterm keeps the old image → intact check; regression test "Overwritten cells stop the replacement" plus `held_image_cells` after 2000 frames equal to one frame's cells.
- Phase 3, double counting `-` inside raster padding → `y_end` counts only `NewLine` items, never data rows.
- Phase 4, the fast path becoming slower → the split only happens when a `Sixel` action is present; the mode scan is one match per action.
- All phases: existing kitty, placeholder and APC guard suites must stay green (`cargo test` under `src-tauri`).

## Post-implementation anchors (after the work landed)

The facts above cite the base commit. After the change, on branch `fri-646-chafa-gif-animation`:

- `kitty_gate.rs`: `FIRST_GATE_ID` `:116`; `KittyGate` (with `records`, `program_ids`, `next_gate_id`) `:206`; `is_fresh` `:307`; `find_anchor` `:313`; `record_place` `:320`; `settle_replacement` `:336`; `assign_gate_id` `:351` (skips `records` and `program_ids`, `:355`); `admit` `:368`; `judge` `:447` (forget-on-name first); `program_ids` inserts on forwarded placements `:486`, deletes `:589` and transmissions `:804`; `judge_delete` `:539`; `forward` `:790` (gate id assignment); `check_transmit` `:835`; `fits`/`try_charge` `:902-921`; `placement_cells` `:1012`.
- `session.rs`: `advance_bytes` `:360` (fast path through `perform_with_sixel_rows`); `perform_with_sixel_rows` `:408`; `cell_pixels` `:436`; `apply_items` `:458`; `place_key` `:507`; `footprint_holds_image` `:518`; `stack_is_full` `:546` (`skip` parameter).
- `sixel_cursor.rs`: `SixelModes::observe` and `needs_extra_row`.
