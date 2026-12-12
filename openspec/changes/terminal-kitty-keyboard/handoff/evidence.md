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
