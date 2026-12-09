## 1. Dependency, config and kill switch

- [ ] 1.1 Test (Red): in `src-tauri/src/terminal/session_kitty_keys_tests.rs` assert the session scenarios of "Kitty keyboard protocol is advertised and tracked": `ESC[?u` answers `ESC[?0u`; after `ESC[>5u` it answers `ESC[?5u`; after `ESC[>1u` `ESC[>5u` `ESC[<u` it answers `ESC[?1u`; the alternate screen keeps its own stack (`ESC[?1049h`, `ESC[>1u`, `ESC[?1049l` gives `ESC[?0u`); `ESC[=1;1u` then query gives `ESC[?1u`; `ESC c` clears; 200 pushes do not panic. Assert `kitty_keyboard_enabled(None) == true`, `Some("1") == false`, `Some("0") == true`, and a session built with `with_kitty_keyboard(false)` answers nothing after `ESC[>5u` and `ESC[?u`.
- [ ] 1.2 Add `wezterm-input-types` (same git and tag, `default-features = false`) to `src-tauri/Cargo.toml`; run `cargo check` so `Cargo.lock` updates.
- [ ] 1.3 Add the `kitty_keyboard` field, `kitty_keyboard_enabled`, `with_kitty_keyboard` and the env read to `src-tauri/src/terminal/config.rs`; return the field from `enable_kitty_keyboard`; rewrite the struct doc comment.
- [ ] 1.4 Update the three tests that encode the old behavior: `kitty_keyboard_query_is_not_answered_by_default` and `kitty_flags_push_does_not_change_ctrl_enter` in `src-tauri/src/terminal/session.rs`, `app_session_ignores_legacy_kitty_keyboard_config_key` in `src-tauri/src/pty.rs` (now asserts `ESC[?0u`).

## 2. Routing and encoding (`src-tauri/src/terminal/kitty_keys.rs`)

- [ ] 2.1 Test (Red): in `src-tauri/src/terminal/kitty_keys_tests.rs` assert `route` and `encode` for every row of the Red-test matrix in `design.md`, columns flags 1, 5 and 9: bytes for Enter, Shift+Enter, Ctrl+Enter, Alt+Enter, Escape, Tab, Shift+Tab, Backspace, Ctrl+Backspace, Delete, Ctrl+Delete, a, Shift+a, Alt+a, Ctrl+c, Ctrl+Shift+a, Ctrl+Space, Space, é, Alt+é, IME `é`, Up, Ctrl+Up, F1, Ctrl+F5, F13, Numpad1 with `num_lock`, NumpadEnter. Assert `route` is `Legacy` for plain Delete, Shift-only text, arrows, F1 to F12 and code `IME`, and `Escape` only when flag 1 is set.
- [ ] 2.2 Implement `Route`, `route`, `encode`, the key and modifier mapping and `phys_code_for` in `src-tauri/src/terminal/kitty_keys.rs`, with `#[cfg(windows)]` stubs for `win32_uni_char` and `scan_code`.
- [ ] 2.3 Declare `pub(crate) mod kitty_keys;` and the test modules in `src-tauri/src/terminal/mod.rs`.

## 3. Session key path

- [ ] 3.1 Test (Red): in `src-tauri/src/terminal/session_kitty_keys_tests.rs` feed `TerminalKeyEvent`s to `TerminalSession::key_down` after the push sequence of each context and assert the bytes of every row of the matrix for columns shell (flags 0), nvim/helix (flags 1), cc/codex (flags 5) and all-keys (flags 9). Record the shell column first against the unchanged code, then keep it as the regression guard. Assert Ctrl+Backspace is `0x17` at flags 0 and `ESC[127;5u` at flags 1; assert `ESC[>4;2m` at flags 0 still gives `ESC[27;5;13~` for Ctrl+Enter; assert a lone Shift or Ctrl event writes nothing at flags 9; assert flags 3 with Ctrl+Enter writes `ESC[13;5u` once.
- [ ] 3.2 Add `num_lock` (serde default false) to `TerminalKeyEvent` in `src-tauri/src/terminal/types.rs` and to every literal in tests.
- [ ] 3.3 Wrap the writer in a shared sink and keep a handle in `TerminalSession` (`src-tauri/src/terminal/session.rs`).
- [ ] 3.4 Add `kitty_flags()` and the kitty branch of `key_down` in `src-tauri/src/terminal/session.rs`; add the no-remap variant of `map_event` in `src-tauri/src/terminal/input.rs` and use it while flags are non-zero.

## 4. Hack precedence (`src-tauri/src/pty.rs`)

- [ ] 4.1 Test (Red): in `src-tauri/src/pty_kitty_keys_tests.rs`, with `terminal_input_for_agent`: a Claude Code session at flags 0 sends `ESC[27;5;13~` once for Ctrl+Enter; the same session after `ESC[>5u` sends `ESC[13;5u` for Ctrl+Enter and `ESC[13;2u` for Shift+Enter and writes no `0x0a` and no `ESC[27;5;13~`; a shell session at flags 0 sends `0x0a` for Shift+Enter; a Claude Code Ctrl+Enter still records `InputKind::Submit` at flags 5.
- [ ] 4.2 In `terminal_input_for_agent`, read the kitty flags with a short session lock, release it, and compute `cc_override` and `shift_enter` only when the flags are 0. Keep `InputKind::Submit` for Claude Code Ctrl+Enter at any flags.

## 5. Frontend

- [ ] 5.1 Test (Red): in `src/components/terminal/keyPayload.test.ts` (new pure helper `buildKeyPayload(e)` extracted from `sendKeyEvent`) a `KeyboardEvent`-shaped object with `getModifierState("NumLock") === true` yields `numLock: true`, and one without the method yields `numLock: false`.
- [ ] 5.2 Extract `buildKeyPayload` and use it in `sendKeyEvent` and keep `sendSpecialKeyToActive` unchanged except for the optional field; add `numLock?: boolean` to `TerminalKeyEvent` in `src/lib/types.ts`.

## 6. Docs

- [ ] 6.1 Update the `src-tauri/src/terminal/mod.rs` module comment and any `docs/` sentence that says kitty keyboard is unadvertised (`grep -rn "kitty" docs/`).

## 7. Cross-platform

- [ ] 7.1 Confirm every `KeyEvent` and `RawKeyEvent` literal carries the `#[cfg(windows)]` fields; the `windows-check` and `macos-cross-check` CI gates run on the PR.

## 8. Verification

- [ ] 8.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && rtk proxy cargo fmt --check`
- [ ] 8.2 `npx tsc --noEmit` and `pnpm test`
- [ ] 8.3 Manual, Claude Code session: type, Enter, Shift+Enter inserts a newline, Ctrl+Enter sends now, Alt+Enter, Escape interrupts, Ctrl+Backspace deletes a word, Ctrl+C, arrows and history. If Shift+Enter fails, apply the fallback of design D5 and record it.
- [ ] 8.4 Manual, Codex session: type, Enter, Shift+Enter, Esc, Ctrl+C, arrows.
- [ ] 8.5 Manual, plain bash: Ctrl+Backspace deletes a word, Ctrl+C, Alt+b and Alt+f move by word, Shift+Enter, Ctrl+Enter.
- [ ] 8.6 Manual, kill switch: start the app with `NERGAL_DISABLE_KITTY_KEYBOARD=1`; a Claude Code session behaves as before this change.
- [ ] 8.7 Manual, stale flags: `kill -9` a Claude Code process, observe Ctrl+C breaks, run `reset`, confirm it recovers.
- [ ] 8.8 Record the probe results of nvim or helix in `handoff/evidence.md` when one is installed; otherwise note that neither was available.
- [ ] 8.9 Audit added comments (WHY only) and scan the change dir and untracked files for real machine paths.
