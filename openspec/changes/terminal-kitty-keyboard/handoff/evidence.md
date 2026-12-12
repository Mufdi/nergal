## Build

Commands, run from the worktree (`src-tauri` for cargo):

- `cargo check`, then `cargo tree -i wezterm-input-types`: one node, shared by nergal and termwiz (same git tag, no new crate in the lock).
- `cargo clippy --all-targets -- -D warnings`: clean (only the pre-existing manifest warning about `pulldown-cmark`).
- `cargo test`: `2657 passed, 6 ignored (5 suites)`. Includes the 26 locked kitty Red tests (unedited, hashes unchanged in `.red-tests`), the new in-module tests of `input.rs` and the 3 new tests of `session_kitty_push_tests.rs`.
- `rtk proxy cargo fmt --check`: clean (touched files formatted with `rustfmt --edition 2024 --config skip_children=true`).
- `pnpm exec tsc --noEmit`: no errors. `pnpm test`: 209 files, 2110 tests passed. The diff touches no frontend file.
- `openspec validate terminal-kitty-keyboard`: valid (three long-requirement warnings, pre-existing).

Implementation notes and deviations:

- Design gap closed: D8 now also treats a kitty PUSH as a boundary action (`changes_kitty_flags` covers push, pop, set and `ESC c`). Regression tests in `src-tauri/src/terminal/session_kitty_push_tests.rs`: push 5, set level, push 2 gives `0x03` in one write and byte by byte; push 5, set level, push 9 stays kitty (`ESC[99;5u`); a level set after the push survives. Verified the first test fails when the push boundary is removed. Design D8, the spec requirement (plus a new scenario "Pushing inactive flags over active ones") and the proposal line were updated to say push, pop, set or full reset.
- Design M5 cell fixed: MOK0 Ctrl+Backspace is `ESC[27;5;119~` (measured), not `0x17`.
- `route` returns `Legacy` first when `map_event` yields nothing (lone modifiers, dead keys, F25, Num Lock off Numpad5 Clear), so those never reach a writer under any flags.
- Under flag 8 an unshifted ASCII alphanumeric or punctuation key stays `Text` unless flag 4 is set; keypad keys and space and non-ASCII text take the kitty encoder (matches the F9 and F13 matrix cells).
- `terminal_input_for_agent` now locks the session right after `instances`, reads the flags, and either drops the guard and writes the hack bytes through `instance.writer` (only when `!kitty_keys_active`) or calls `key_down` on the same guard. `note_input` is unchanged and still runs before `instances`.
- `app_session_ignores_legacy_kitty_keyboard_config_key` keeps the `true` JSON key (still ignored) and now builds through `build_terminal_session_with_config`, polling the sink up to 3 s for `ESC[?0u`.
- Task 6.1 verified by inspection only: the only `KeyEvent` and `RawKeyEvent` literals are in `kitty_keyboard::encode` and carry `#[cfg(windows)] win32_uni_char` and `scan_code`. `windows-check` and `macos-cross-check` were not run locally (no MSVC or macOS SDK on the host); they run on the PR.
- Task 7.8: neither `nvim` nor `hx` (nor `vim`) is installed on the dev host, so no probe was recorded.
- Tasks 7.3 to 7.7 are manual walks and stay unchecked.

## Gates (orchestrator, base 5d3ec6ea)
- work-gates.sh: 5 Deps WARN (new git dep wezterm-input-types from the same wezterm tag already in the lockfile, default-features off; no new advisory source), 6a/6b/6c/6d PASS, Red locks PASS (3). B5 security REQUIRED by path match: covered by the batch security review.
- Task 6.1 (windows-check) unchecked again: only CI can run it (no MSVC/macOS SDK locally); verify on the PR.
- Builder: clippy clean, cargo 2657 passed / 6 ignored, fmt clean, tsc clean, vitest 209 / 2110.

## Review fixes
New tests: `src-tauri/src/terminal/kitty_keyboard_review_tests.rs` (locked files untouched).

- Important 1 (Num Lock bit outside flag 8): red `the_num_lock_bit_is_only_set_for_keypad_digits_under_flag_8` gave `ESC[49;133u` / `ESC[49;131u` for Ctrl / Alt + Numpad1 at flags 1 and 5. Fix: `encode` sets `NUM_LOCK` only when `flags & ALL_KEYS != 0`. Green; flags 9 and 13 still give `ESC[57400;133u` (Ctrl) and `ESC[57400;131u` (Alt).
- Important 2 (push, set, pop in one write): `push_set_and_pop_in_one_write_...` and `..._byte_by_byte_...` for `ESC[>5u ESC[>4;2m ESC[<u` then Ctrl+c give `0x03`. They passed on first run (the implementation already handled it); added as the missing explicit scenario coverage.
- Nit 5 (alternate screen stack leak): red `flags_left_on_the_alternate_screen_do_not_reach_the_next_program_that_enters_it` and `entering_the_alternate_screen_again_starts_with_an_empty_stack` gave flags 1, want 0. Fix: `perform_alt_screen_toggle` in `session.rs` pops 128 entries on the alternate screen before leaving it and right after entering it; the main stack and the modifyOtherKeys level are untouched. Green. Recorded in design D8 and in the spec (requirement text plus scenario "Flags left on the alternate screen do not reach the next program"); `openspec validate` valid.
- Nit 1: `docs/shortcuts.md` now says Shift+Enter as LF and Ctrl+Backspace as Ctrl+W apply to every session at flags 0, and only the Ctrl+Enter override is Claude Code only (the review said both hacks apply everywhere; the Ctrl+Enter override is gated on `claude_code` in `terminal_input_for_agent`).
- Nit 2: `terminal_input` doc in `pty.rs` now names `kitty_keyboard.rs` as the encoder while kitty keys are active.
- Nit 3: the generator comment in the locked `session_kitty_keyboard_tests.rs` ("leaving the active state by a push is not a boundary") is stale since design D8 treats a push as a boundary; it cannot be edited, so tasks.md 3.6 now lists the push as a boundary action.
- Nit 4: `Route::Escape` stays because the locked `kitty_keyboard_tests.rs` pins it (`Cell::E`); the dead `"Delete"` arm of `key_code` is removed (Delete is in `NAMED_LEGACY_CODES`, so it never reaches the encoder).
