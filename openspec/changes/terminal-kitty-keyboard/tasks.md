## 1. Dependency, config and kill switch

- [ ] 1.1 Test (Red): in `src-tauri/src/terminal/session_kitty_keyboard_tests.rs` (declared with `#[path]` inside `session.rs`) assert the session scenarios of "Kitty keyboard protocol is advertised and tracked": `ESC[?u` answers `ESC[?0u`; after `ESC[>5u` it answers `ESC[?5u`; after `ESC[>1u` `ESC[>5u` `ESC[<u` it answers `ESC[?1u`; the alternate screen keeps its own stack (`ESC[?1049h`, `ESC[>1u`, `ESC[?1049l` gives `ESC[?0u`); `ESC[=1;1u` then query gives `ESC[?1u`; `ESC c` clears; 200 pushes do not panic. Assert `kitty_keyboard_enabled(None) == true`, `Some("1") == false`, `Some("0") == true`. Kill switch at the session layer: a session built with `with_kitty_keyboard(false)` answers nothing after `ESC[>5u` and `ESC[?u` (fixed wait for the negative assertion), and after `ESC[>5u` the S0-column rows of the Layer A matrix still hold. The pty-layer kill-switch expectations are in 4.1.
- [ ] 1.2 Add `wezterm-input-types` (same git and tag, `default-features = false`) to `src-tauri/Cargo.toml`; run `cargo check`, then `cargo tree -i wezterm-input-types` to confirm one node.
- [ ] 1.3 Add the `kitty_keyboard` field (true in `new()` and `with_colors`, no environment read), `kitty_keyboard_enabled` and `with_kitty_keyboard` to `src-tauri/src/terminal/config.rs`; return the field from `enable_kitty_keyboard`; rewrite the struct doc comment. In `src-tauri/src/pty.rs` keep `build_terminal_session` as the only env reader and add `build_terminal_session_with_config(..., config)` for tests.
- [ ] 1.4 Update the three tests that encode the old behavior: `kitty_keyboard_query_is_not_answered_by_default` and `kitty_flags_push_does_not_change_ctrl_enter` in `src-tauri/src/terminal/session.rs`, and `app_session_ignores_legacy_kitty_keyboard_config_key` in `src-tauri/src/pty.rs`. The pty test now builds the session through `build_terminal_session_with_config` and expects `ESC[?0u`; the writer is asynchronous (ThreadedWriter plus PtyWriteQueue), so poll the captured sink with a deadline of a few seconds instead of asserting right after `advance_bytes`. No test sets an environment variable.

## 2. Routing and encoding (`src-tauri/src/terminal/kitty_keyboard.rs`)

- [ ] 2.1 Test (Red): in `src-tauri/src/terminal/kitty_keyboard_tests.rs` assert `kitty_keys_active` (1, 5, 9 and 8 true; 0, 2, 4, 16 false), `route` and `encode` for the Layer A matrix rows 1 to 32 in columns F1, F5 and F9 of `design.md`: Escape is `Escape` only without modifiers, with flag 1 and without flag 8; Ctrl/Alt/Shift+Escape are `Kitty`; Delete, arrows, F1 to F12, keypad keys with a navigation `key` are `Legacy`; Shift-only text, Shift+Space and code `IME` are `Text`; unmodified Enter, Tab and Backspace are `Direct` without flag 8; control characters are never text; NumpadEnter with Ctrl is `ESC[13;5u` without flag 8 and `ESC[57414;5u` with it; Numpad1 typed `1` carries the Num Lock bit (`ESC[57400;129u`); `raw.modifiers` carries the modifiers (rows 16 to 18 at F5).
- [ ] 2.2 Implement `kitty_keys_active`, `Route`, `route`, `encode`, the key and modifier mapping and `phys_code_for` in `src-tauri/src/terminal/kitty_keyboard.rs`, with `#[cfg(windows)]` stubs for `win32_uni_char` and `scan_code`.
- [ ] 2.3 Declare `pub(crate) mod kitty_keyboard;` and the pure test module in `src-tauri/src/terminal/mod.rs`.

## 3. Session key path

- [ ] 3.1 Test (Red): in `session_kitty_keyboard_tests.rs` feed `TerminalKeyEvent`s to `TerminalSession::key_down` after the push sequence of each context and assert the bytes of the Layer A matrix (columns S0, F1, F5, F9) and of the modifyOtherKeys table (columns MOK0, CC, POP). Session-layer expectations only: Shift+Enter is `\r` at S0. Use one session per cell and a drain with a grace period; negative assertions ("writes nothing") use a fixed wait. Record the S0 column (except row 29) and the MOK0 column against the unchanged code first, then keep them as the regression guard. Add the `shell_after_agent` rows: columns POP, EXIT and RIS of the modifyOtherKeys table (Ctrl+c `0x03`, Ctrl+r `0x12`, Ctrl+Backspace `0x17` after the flags go to 0), M7 (alternate screen does not clear it), and MOK without kitty untouched. Also assert: Ctrl+Backspace is `0x17` at S0 and `ESC[127;5u` at F1; push 5, pop, Ctrl+Backspace gives `0x17` again; flags 2 alone behave as S0; a lone Shift or Ctrl writes nothing at F9; flags 3 with Ctrl+Enter writes `ESC[13;5u` once; `h`, `i`, Shift+Enter, `x` at F5 reach the sink in that order; after `ESC[>4;2m` `ESC[>5u` the PTY never receives `ESC[27;...~` for Shift+Space or Shift+É.
- [ ] 3.2 Test (Red, with 3.1): in `src-tauri/src/terminal/input.rs` tests, `Numpad1` with key `End` maps to End, `Numpad8` with key `ArrowUp` to Up, `Numpad5` with key `Clear` to `None`, and `Numpad1` with key `1` stays text; today they give `E`, `A` and `C`.
- [ ] 3.3 Wrap the writer in a shared sink and keep a handle in `TerminalSession` (`src-tauri/src/terminal/session.rs`, `with_config_and_pixels`).
- [ ] 3.4 Add `kitty_flags()` and the kitty branch of `key_down` in `src-tauri/src/terminal/session.rs`, using `map_event` on both paths.
- [ ] 3.5 Add the keypad navigation mapping to `map_event` in `src-tauri/src/terminal/input.rs` (design D9).
- [ ] 3.6 Implement D8 in `TerminalSession::advance_bytes`: compare `(kitty_keys_active, alt screen)` before and after each chunk and feed `ESC[>4m` locally on an active-to-inactive transition without an alt-screen change.

## 4. Hack precedence (`src-tauri/src/pty.rs`)

- [ ] 4.1 Test (Red): in `src-tauri/src/pty_kitty_keyboard_tests.rs` (declared with `#[path]` inside `pty.rs`), with `terminal_input_for_agent`, assert the Layer B table, including the kill-switch context (sessions built with `NergalTerminalConfig::new().with_kitty_keyboard(false)` through `with_config_and_pixels`, as `pty_cc_send_now_tests.rs` does: after `ESC[>5u`, a shell gives `0x0d` for Ctrl+Enter and `0x0a` for Shift+Enter and a Claude Code session gives `ESC[27;5;13~`): P1 to P4 for a shell session at flags 0 and 5 and a Claude Code session at flags 0, 2 and 5 (Shift+Enter `0x0a` or `ESC[13;2u`; Ctrl+Enter `ESC[27;5;13~` or `ESC[13;5u`; Ctrl+NumpadEnter likewise; Ctrl+Backspace `0x17` or `ESC[127;5u`); no `0x0a` and no `ESC[27;5;13~` at flags 5; a Claude Code Ctrl+Enter still records `InputKind::Submit` at flags 0 and 5. Poll the captured writer with a deadline.
- [ ] 4.2 In `terminal_input_for_agent`, keep `note_input` before the `instances` lock; after taking `instances`, lock the session once, read the kitty flags, and either drop the guard and write the hack bytes (only when `!kitty_keys_active(flags)`) or call `key_down` on the same guard. `kind` stays as is.

## 5. Docs

- [ ] 5.1 Update the `src-tauri/src/terminal/mod.rs` module comment and any `docs/` sentence that says kitty keyboard is unadvertised (`grep -rn "kitty" docs/`).

## 6. Cross-platform

- [ ] 6.1 Confirm every `KeyEvent` and `RawKeyEvent` literal carries the `#[cfg(windows)]` fields; the `windows-check` and `macos-cross-check` CI gates run on the PR.

## 7. Verification

- [ ] 7.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && rtk proxy cargo fmt --check`
- [ ] 7.2 `npx tsc --noEmit` and `pnpm test` (no frontend file changes expected; confirm the diff touches none)
- [ ] 7.3 Manual, Claude Code session: type text (Shift+Space, capitalised Spanish letters), Enter, Shift+Enter inserts a newline, Ctrl+Enter sends now, Alt+Enter, Shift+Tab cycles the mode, `@ # [ ] { } ~` type correctly (AltGr), Ctrl+G opens the external editor (nano: Ctrl+X and Ctrl+O work) and returns the draft, Escape interrupts, Ctrl+Backspace deletes a word, Ctrl+C, arrows and history. If Shift+Enter fails, apply the fallback of design D5 and record it.
- [ ] 7.4 Manual, Codex session: type, Enter, Shift+Enter, Esc, Ctrl+C, Ctrl+T (alternate screen), arrows.
- [ ] 7.5 Manual, plain bash: Ctrl+Backspace deletes a word, Ctrl+C, Alt+b and Alt+f move by word, Shift+Enter, Ctrl+Enter.
- [ ] 7.6 Manual, kill switch: start the app with `NERGAL_DISABLE_KITTY_KEYBOARD=1`; a Claude Code session behaves as before this change.
- [ ] 7.7 Manual, leftovers: after `/exit` of Claude Code, in the same shell, Ctrl+C, Ctrl+R and Ctrl+Backspace work (the invariant `shell_after_agent`; D8 guarantees it even if the agent does not reset modifyOtherKeys). Then `kill -9` a Claude Code process, observe Ctrl+C breaks, run `reset`, confirm it recovers.
- [ ] 7.8 Record the probe results of nvim or helix in `handoff/evidence.md` when one is installed; otherwise note that neither was available.
- [ ] 7.9 Audit added comments (WHY only) and scan the change dir and untracked files for real machine paths.
