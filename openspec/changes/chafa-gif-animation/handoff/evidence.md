# Evidence: chafa-gif-animation (FRI-646)

## Planning (2026-12-03)

- Root cause, kitty: chafa 1.8 `-f kitty` sends each frame as an id-less chunked `a=T,f=32,s=320,v=72,c=40,r=9`, then `\n` and `ESC [ 9 A` (50 frames in 1.5 s). wezterm stacks id-less images (id 0), so the 8-deep stack check trips at frame 9.
- Root cause, sixel: chafa 1.8 frames are a DCS with raster `"1;1;320;72` whose data ends with `-`, then `ESC [ 9 A`, no newline. wezterm leaves the cursor on the last image row, so each frame climbs one row.
- yazi: first frame only in every terminal (sxyazi/yazi#1195).
- User decision: in-place replacement for id-less kitty frames.
- iprev (opus): R1 REVISE, R2 REVISE, R3 APPROVED. `openspec validate` green.

## Baseline

Base `c13c0e73` (main). The commits since the last verified code (`a0716ebb`) are docs only, so the base gates are those of the FRI-642 batch close (green). No pre-existing failure recorded.

## Red (groups 1 and 2, 2026-12-03)

- Test-writers (sonnet), one per group. Files locked in `.red-tests`: `session_kitty_replace_tests.rs` (16 tests), `session_sixel_cursor_tests.rs` (11), `sixel_cursor_tests.rs` (8).
- Stub: `sixel_cursor.rs` (signature only, `needs_extra_row` returns false, `observe` empty), declared in `mod.rs` with `#[allow(dead_code)]` until session.rs uses it. The Builder replaces the stub and removes the allow.
- Spec fix during Red: scenario "chafa 1.8 sixel frames stay in place" started at row 1, where `ESC [ 2 A` clamps at the top and hides the drift; it now starts at row 5.
- Run: `cargo test --lib -- kitty_replace_tests sixel_cursor` → `test result: FAILED. 16 passed; 19 failed` (all failures are assertions on the missing behavior; the 16 passes are guards for behavior that must not change).
- Ruling recorded for the Builder: `naming_the_first_gate_id_makes_the_gate_forget_that_image` expects 2 runs after the fix (the explicit `i=4294967294` image replaces the old frame by id in wezterm; the next id-less frame is new and stacks), as design D2 says.
