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
- Ruling recorded for the Builder (kept): `naming_the_first_gate_id_makes_the_gate_forget_that_image` expects 2 runs after the fix (the explicit `i=4294967294` image replaces the old frame by id in wezterm; the next id-less frame is new and stacks), as design D2 says.

## Green (groups 1 and 2, 2026-12-03)

- Builder (sonnet): `kitty_gate.rs` (gate ids, records `Fresh`/`Placed`/`Unanchored`, forget-on-name in `judge`, forget-all on a forwarded `All` delete, `is_fresh`, `find_anchor`, `record_place`, `settle_replacement`), `session.rs` (`apply_items` anchor match + intact check + stack check skipping the matched id, settle only after the check passes; `perform_with_sixel_rows` on every apply path), `sixel_cursor.rs` (real `observe` and `needs_extra_row`), `mod.rs` (allow removed).
- Builder deviation: `footprint_holds_image` treats a footprint clipped by the screen bottom as not intact (the old image cannot be fully checked). Only a first frame placed past the bottom is affected; the next frame lands on the scrolled image and matches.
- Locked-test conflict, ruling: clippy `cloned_ref_to_slice_refs` at `session_kitty_replace_tests.rs:171` (`[last.clone()]`). Lint-only, same assertion: changed to `std::slice::from_ref(&last)` by the orchestrator and re-locked. The test's meaning did not change.
- Orchestrator fix: `named_image_id` had been inserted between `continuation` and its doc comment; the comment was moved back.
- Comment audit: two added doc comments, both WHY (`settle_replacement`, `needs_extra_row`).

### Gates

- `cargo clippy --all-targets -- -D warnings`: Finished, only the pre-existing `unused dependency pulldown-cmark` manifest warning.
- `cargo test`: `test result: ok. 2245 passed; 0 failed; 5 ignored` (lib) + 3 × `ok. 1 passed`.
- `cargo test --lib -- kitty sixel` after the comment move: `ok. 189 passed; 0 failed; 2 ignored`.
- rustfmt `--edition 2024 --config skip_children=true --check` on kitty_gate.rs, session.rs, sixel_cursor.rs, mod.rs, session_kitty_replace_tests.rs: OK.
- Release timing `the_worst_stacking_of_1024_placements_stays_under_two_seconds`: `1 passed` (Builder run).
- `tsc --noEmit`: not applicable, no TypeScript file changed (the worktree has no node_modules).

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| 2. Red locks | PASS | 3 locked file(s) unchanged |

## Review fixes (2026-12-03)

- Adversarial review (opus): VERDICT FIX, 1 Important (I1 pre-claimed gate id) + 5 nits; details in `REVIEW.md`.
- Spec + design updated through the native flow (new scenarios "An id the program used first is never handed out", "A frame that fits only after the refund is dropped").
- Test-writer (sonnet) appended both tests to `session_kitty_replace_tests.rs`: the first FAILED on "the gate reused the program's id: [4294967294]"; the second passed (guard). Re-locked.
- Builder (sonnet): `program_ids` set + nits 2, 3, 5. Locks verified unchanged afterwards.
- Builder verify: clippy `--all-targets -D warnings` clean (only the pre-existing `pulldown-cmark` manifest warning); `cargo test`: `ok. 2247 passed; 0 failed; 5 ignored`; rustfmt check OK.
- Orchestrator: nit 4 re-anchored in design.md and implementation.md; `openspec validate` green.
- Commits: `93da3d06` (Green), `c88e7b11` (review fixes).

## Build and timing (2026-12-03)

- `.deb` built 11:41 from `c88e7b11` (`pnpm tauri build --bundles deb`; the signing-key error at the end is the known one, the bundle is written).
- Release timing after the review fixes: `the_worst_stacking_of_1024_placements_stays_under_two_seconds ... ok` (`1 passed`, 0.01s).

## Walk 1 (user, 2026-12-03) and Revision 1

- W1 kitty: OK. W3 iterm + static sixel prompt: OK. W2 sixel: OK in the quake terminal, still climbing in a session terminal.
- Root cause: chafa 1.8 cuts the sixel raster height down to a multiple of 6 and always steps back the image height in cells. Captured in a PTY with 40 rows: cell 17 → raster 438, `ESC[26A`; cell 18 → 432, `ESC[24A`; cell 19 → 432, `ESC[23A`; cell 20 → 438, `ESC[22A`. The D4 arithmetic only reached the row after the image when the cell height is a multiple of 6 (the quake's font). Design Revision 1: the extra row depends only on a trailing `-` after the last band.
- Regression tests first (test-writer, sonnet): `chafa_1_8_frames_cut_below_the_cell_grid_stay_in_place` (17-px cells) and `chafa_1_8_raster_cut_down_to_a_multiple_of_six_needs_the_extra_row` (17/19/20) failed on assertions; re-locked.
- Builder (sonnet): `needs_extra_row` follows the trailing `-`; `cell_height` kept as `_cell_height` (the locked tests call it).
- Conflict and ruling: the parity test `the_session_parser_gives_the_same_grid_and_title_as_the_emulators_own` failed because its corpus sixel ends with `-`, so Nergal now adds a line feed the emulator's own parser does not. Spec: the MODIFIED requirement "Nergal parses the PTY output and applies the actions" now names this one addition. Orchestrator changed the parity fixture (`session_kitty_tests.rs:182`) to a sixel without a trailing `-`; the deviation stays covered by the sixel tests.
- Gates: clippy `--all-targets -D warnings` clean (only the pre-existing `pulldown-cmark` manifest warning); `cargo test`: `ok. 2249 passed; 0 failed; 5 ignored` + 3 × `ok`; rustfmt check OK; work-gates: all PASS, 3 locks unchanged; release timing: `ok. 1 passed`.

## Walk 2 (user, 2026-12-03)

- W2 sixel in a session terminal: OK with the `.deb` built 12:35 from `79d57a72`. Every task is closed.
