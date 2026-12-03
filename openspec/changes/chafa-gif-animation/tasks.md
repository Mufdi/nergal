## 1. Kitty in-place replacement

- [x] 1.1 Test (Red): spec scenarios "A chafa kitty animation plays in place", "In-place replacement refunds the byte total", "A failed match does not block later replacements", "Deletes forget remembered images without a refund", "An id-less image at another anchor is a new image", "An id-less image of another size stacks", "Overwritten cells stop the replacement", "Another screen stops the replacement" (an outcome test: the primary image survives), "A placement naming a remembered id ends its replacement", "An image with an id is never refunded" (feed one frame per `advance_bytes` call wherever the scenario says so); plus: chafa's chunked framing (`m=1` header, payload chunks, empty `m=0`) replaces in place; a frame placed on the bottom row (the image scrolls the screen) still replaces the next frame; after 2000 frames the emulator holds only one frame's image cells; an explicit `i=4294967294` (first gate id) transmission makes the gate forget that record and is judged as today; `a=T,I=5` after a gate id is dropped and the app keeps running; a `d=i` delete of a gate id forgets it without a refund; a matched replacement over a cell already holding 8 images (the old one among them) passes without a notice; nothing is written to the PTY in any of these. Use `set_kitty_limits` with small caps instead of 64 MiB images
- [x] 1.2 `kitty_gate.rs`: gate-owned ids counted down from `u32::MAX - 1` for forwarded id-less `a=T`, per-id records (charge, state `Fresh`/`Placed`/`Unanchored`), forget on any judged action naming a gate id (`a=p` included), `is_fresh`, `find_anchor`, `record_place` (drops older anchors on the same key), forget-on-name and forget-all rules, `settle_replacement` refund (implementation.md §1)
- [x] 1.3 `session.rs` `apply_items`: anchor match + intact check, stack check that skips the matched old id, settle and id rewrite only when the placement passes, record the placement otherwise (implementation.md §2)
- [x] 1.4 Existing kitty suites stay green unchanged (`session_kitty_tests`, `kitty_gate_tests`, `kitty_gate_keyed_tests`, `session_placeholder_tests`, `session_apc_guard_tests`)

## 2. Sixel trailing graphics newline

- [x] 2.1 Test (Red): every scenario of requirement "A sixel image that ends with a graphics newline moves the cursor one row lower", against the session with 8-pixel-high cells (including the two scenarios that go through a read with kitty actions); plus pure tests of the extra-row rule for cell heights 8, 17, 18, 19 and 20, each with an image height of 4 × cell height (raster `"1;1;32;4h`) and data of `ceil(4h / 6)` bands: chafa 1.8 framing (a `-` after every band) → one row; current chafa framing (no `-` after the last band) → no row; raster height padded to a multiple of 6 with no trailing `-` → no row
- [x] 2.2 New `src-tauri/src/terminal/sixel_cursor.rs`: `SixelModes` tracker and `needs_extra_row` (implementation.md §3)
- [x] 2.3 `session.rs`: one apply helper used by the fast path and by every `perform_actions` in `apply_items`; mode tracking on every action; one `LineFeed` right after a qualifying sixel (implementation.md §4)
- [x] 2.4 `sixel_zero_pixel_tests.rs` and the image-run suites stay green unchanged

## 3. Walk fix: sixel rule follows the trailing `-` (Revision 1)

- [x] 3.1 Test (Red): spec scenario "chafa 1.8 frames stay in place when the cell height is not a multiple of 6" (session with 17-pixel cells); pure tests of `needs_extra_row` with chafa 1.8's real framing for cell heights 17, 19 and 20 (raster height = cell rows × cell height cut down to a multiple of 6, a `-` after every band) → true
- [x] 3.2 `sixel_cursor.rs`: the extra row depends only on a trailing `-` after the last band (implementation.md §3); existing sixel tests stay green

## 4. Verification

- [x] 4.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test` green; `rustfmt --edition 2024 --config skip_children=true` on every touched Rust file (never bare `cargo fmt`); `npx tsc --noEmit` green
- [x] 4.2 `~/.claude/skills/work/scripts/work-gates.sh` green, output in `handoff/evidence.md`
- [x] 4.3 Release-profile timing test `the_worst_stacking_of_1024_placements_stays_under_two_seconds` still under 2 s (`cargo test --release -- --ignored`)
- [x] 4.4 Walk (installed `.deb`, a session terminal): `chafa -f kitty <animated gif>` animates in place with no notice for at least 60 s
- [ ] 4.5 Walk: `chafa -f sixel <animated gif>` animates in place, without climbing
- [x] 4.6 Walk: `chafa -f iterm <animated gif>` still animates; a static `chafa -f sixel <png>` followed by a shell prompt leaves the prompt right below the image
