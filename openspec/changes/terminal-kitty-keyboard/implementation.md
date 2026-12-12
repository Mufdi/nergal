# Implementation Plan: terminal-kitty-keyboard

> Grounded in the codebase of branch `mufdidev/fri-678-terminal-capabilities` at commit 5c302e31, symbols verified 2026-12-09. Line numbers drift when sibling changes land first; re-anchor by symbol name.

## Builder coordination

The five terminal changes of the FRI-678 batch are built one after the other on one branch. Re-read each shared file before editing it; anchors below were refreshed after `terminal-text-attributes-cursor` (72b838fb) and `terminal-links` (aecdbc48) landed, and `terminal-alerts-progress` is still to come. Re-anchor by symbol name.

- `src-tauri/src/terminal/session.rs`: `terminal-links` already touched it (link plumbing, aecdbc48). This change edits `TerminalSession::with_config_and_pixels` (the writer passed to `Terminal::new`, `session.rs:232-238`), `key_down` (`:655`) and adds `kitty_flags`. `terminal-alerts-progress` adds an `alerts` field, a handler install right after `Terminal::new` and an `observe` loop in `advance_bytes`. If it lands first, keep the handler install and the writer wrapper in separate statements; only the writer argument of `Terminal::new` changes here.
- `src-tauri/src/terminal/types.rs`: `terminal-links` added `wrapped` to `GridRow` and `GridSnapshot`. This change no longer edits `TerminalKeyEvent` (the Num Lock state comes from the typed key), so no struct literal in the tree changes.
- `src-tauri/src/pty.rs`: `terminal_input_for_agent` (`:3070`) and neighbors only. `terminal-alerts-progress` edits `build_terminal_session` (`:186`) and the reader thread; this change adds one `.with_kitty_keyboard(...)` call to the `NergalTerminalConfig::new()` expression at `:186`, so merge the two edits by hand if both touch that function.
- `src/components/terminal/terminalService.ts`: not edited by this change (no frontend change; `terminal-links` rewrote large parts of it).
- `src-tauri/Cargo.toml`: one new git dependency line; `Cargo.lock` gains a dependency edge only, the crate is already locked through termwiz.
- `src-tauri/src/terminal/mod.rs`: add `pub(crate) mod kitty_keyboard;` and its pure test module. The session-level tests use the `#[path = "..._tests.rs"]` pattern inside `session.rs` (see `:1814-1862`), and the pty-level tests the same pattern inside `pty.rs` (see `:3481-3501`, `:4230-4315`); do not declare them in `mod.rs`.

## Verified codebase facts (do not re-assume)

- Config: `NergalTerminalConfig` impl of `TerminalConfiguration` returns `false` for `enable_csi_u_key_encoding` and `enable_kitty_keyboard` at `src-tauri/src/terminal/config.rs:79-85`; the struct doc comment at `config.rs:26-45` explains why and must be rewritten. `NergalTerminalConfig::new()` is `config.rs:44-46`; `with_colors` builds the struct (`:48-56`). Leave `enable_csi_u_key_encoding` false: turning it on wraps Ctrl+Backspace in `ESC[8;5u` for the wezterm path.
- wezterm-term: push, set and query are guarded by `self.config.enable_kitty_keyboard()` (`term/src/terminalstate/performer.rs:507-558`); query reply `write!(self.writer, "\x1b[?{}u", flags.bits())` at `:552`; `get_keyboard_encoding()` is `pub` at `term/src/terminalstate/mod.rs:2752`; stack per `Screen` at `term/src/screen.rs:38`; `Screen::full_reset` clears it (`:89`), reached from RIS (`performer.rs:702`). `TerminalState::key_up_down` chooses `KeyboardEncoding::CsiU` when `enable_csi_u_key_encoding` (`term/src/terminalstate/keyboard.rs:7-20`).
- termwiz `KeyboardEncoding` is `Xterm | CsiU | Win32 | Kitty(KittyKeyboardFlags)` (`termwiz/src/input.rs:29`); `KittyKeyboardFlags` is `termwiz::escape::csi::KittyKeyboardFlags` (bitflags: 1 disambiguate, 2 event types, 4 alternate keys, 8 all keys as escape codes, 16 associated text).
- Encoder: `KeyEvent::encode_kitty(&self, flags: wezterm_input_types::KittyKeyboardFlags) -> String` at `wezterm-input-types/src/lib.rs:1638-1830`. `KeyEvent` fields: `key: KeyCode, modifiers: Modifiers, leds: KeyboardLedStatus, repeat_count: u16, key_is_down: bool, raw: Option<RawKeyEvent>` plus `#[cfg(windows)] win32_uni_char` (`lib.rs:1408-1429`). `RawKeyEvent` has `key, modifiers, leds, phys_code: Option<PhysKeyCode>, raw_code: u32, repeat_count, key_is_down, handled: Handled` plus `#[cfg(windows)] scan_code` (`lib.rs:1237-1257`). `KeyCode` has no Enter, Tab, Backspace, Escape or Delete variants: they are `Char('\r')`, `Char('\t')`, `Char('\x08')`, `Char('\x1b')`, `Char('\x7f')` (`lib.rs:22-90` comments). `wezterm_input_types::KittyKeyboardFlags` is a separate bitflags type (`lib.rs` near `bitflags::bitflags! { pub struct KittyKeyboardFlags: u16`); convert with `from_bits_truncate(termwiz_flags.bits())`.
- Probed encoder bytes are tabulated in `design.md` ("Encoder behavior"). Three deviations the wrapper must handle: plain `Char('\x7f')` returns `\x08`; plain `Char('\x1b')` returns `\x1b` with flag 1; `Char('A')` with SHIFT and flag 4 returns `CSI 97:65;2u`.
- `wezterm-input-types` builds standalone at the pinned tag with `default-features = false` (scratch build, offline). Its dependencies: `bitflags 1.3`, `euclid 0.22`, `lazy_static`, `wezterm-dynamic` (path crate in the same git repo), plus transitive `thiserror`, `ordered-float`, `num-traits`.
- Key path: frontend `sendKeyEvent` (`src/components/terminal/terminalService.ts:1635`) builds `TerminalKeyEvent`; `sendSpecialKeyToActive` is at `:948`; the `keydown` listener filters modifier-only and dead keys with `isModifierOrDead` and there is no `keyup` listener; IME text goes through `sendText` with `code: "IME"` (`:1657`). `TerminalKeyEvent` (Rust) is `src-tauri/src/terminal/types.rs:156`.
- Backend: `terminal_input` is `src-tauri/src/pty.rs:3003`; it calls `terminal_input_for_agent` (`pty.rs:3070`). Inside, `cc_override` comes from `claude_code_key_override` (`pty.rs:3055-3060`, returns `ESC[27;5;13~` for Ctrl+Enter or Ctrl+NumpadEnter only); `shift_enter` (computed after the `instances` lock, near `pty.rs:3100`) writes `\n` through `instance.writer`; both skip `session.key_down` (until the `session.lock()` near `pty.rs:3125`). `note_input` runs before `instances` is taken because the documented lock order is `session_ptys -> instances` (`pty.rs:3090`); the session lock is taken under `instances` after the direct writes, and the reader thread must never wait on a lock held across a blocking write.
- `map_event` is `src-tauri/src/terminal/input.rs:19-100`; Ctrl+Backspace becomes `Char('w')` + CTRL at `input.rs:48-56`; lone modifier codes return `None` at `:20-40`; keypad codes `Numpad0..9` fall to the text branch (`:92-100`), `NumpadEnter` maps to `KeyCode::Enter` (`:58`).
- `TerminalSession::key_down` is `session.rs:655-661`: `map_event` then `self.terminal.key_down`. `TerminalSession` receives the writer as `Box<dyn Write + Send>` and hands it to `Terminal::new` (`session.rs:232-238`); wezterm-term wraps it in a threaded writer (`pty_cc_send_now_tests.rs:20-28` comment). `status_reply` (`session.rs:149-166`) is the existing second writer, set in `build_terminal_session` (`pty.rs:188`).
- Existing tests that encode today's behavior and must change: `kitty_keyboard_query_is_not_answered_by_default` (`session.rs:1575`), `kitty_flags_push_does_not_change_ctrl_enter` (`session.rs:1580`), `app_session_ignores_legacy_kitty_keyboard_config_key` (`pty.rs:3737`, asserts silence and passes vacuously today because the writer is asynchronous). Tests that must keep passing: `modify_other_keys_distinguishes_ctrl_enter` (`session.rs:1590`), `default_mode_keeps_ctrl_enter_legacy_until_modify_other_keys` (`:1600`), `shift_enter_matches_plain_enter_by_default` (`:1435`, asserts `\r` at the session layer), and `pty_cc_send_now_tests.rs` (all, flags are 0 there).
- The env-switch pattern: `KittySwitches::from_values(Option<&str>, Option<&str>)` and `from_env` (`terminal/kitty_gate.rs:228-248`); env names `DISABLE_ENV`/`QUERY_ENV` are `NERGAL_DISABLE_KITTY` and `NERGAL_KITTY_QUERY`.
- Probe results for Claude Code 2.1.341 and Codex 0.175.0 are in `design.md` ("Empirical probes"). Neither `nvim` nor `hx` is installed on the dev host.
- Pop is unguarded: `PopKittyState` at `performer.rs:541-545` does not check `enable_kitty_keyboard`; the stack is empty while the config is off so it is harmless.
- `wezterm-input-types` is already in `Cargo.lock` as a termwiz dependency (`termwiz/Cargo.toml:48`) and `termwiz::input::Modifiers` re-exports its type; no new crate, no `bitflags` major conflict.
- wezterm-term keeps `modify_other_keys` in `TerminalState`; RIS (`performer.rs:662-705`) does not clear it, DECSTR (`reset`) does. Claude Code writes `CSI > 4;2 m` next to `CSI > 5 u`. With `Some(2)`, termwiz encodes `Char(c)` with any modifier through `csi_u_encode`, including Shift+Space (`termwiz/src/input.rs:274-282`, `611-617`).
- `TerminalKeyEvent` literals live in `terminal/input.rs:126`, `terminal/session.rs:1303`, `pty_cc_send_now_tests.rs:8`, `pty_launch_rename_input_tests.rs:23` and `pty_program_status_tests.rs:39`; none changes in this plan.
- Writers are asynchronous: wezterm-term's `ThreadedWriter` plus the `PtyWriteQueue` give two hops, so tests poll with a deadline (Phase 1, task 1.4) and the legacy and `key_sink` paths are not mutually ordered (design D7).
- `NergalTerminalConfig::new()` is used by tests (`session.rs:185`, `session_search_tests.rs:206`, `session_kitty_tests.rs:225`, `session_placeholder_tests.rs:716`) and `with_colors` by `session_compat_tests.rs:47,57`, `mouse_tracking_tests.rs:10`, `mouse_scroll_gate_tests.rs:40` and `pty_user_paste_tests.rs:10`; both therefore default `kitty_keyboard` to true without reading the environment.

## Plan

### Phase 1. Dependency and config

- `src-tauri/Cargo.toml`: add `wezterm-input-types` next to `termwiz` (`:84-86`) with the same git and tag, `default-features = false`. Confirm with `cargo tree -i wezterm-input-types` that it resolves to the one locked crate.
- `src-tauri/src/terminal/config.rs`: add `kitty_keyboard: bool` to `NergalTerminalConfig`, set to `true` by `with_colors` and therefore by `new()` (neither reads the environment, so tests do not depend on the runner), a builder `with_kitty_keyboard(bool)`, and a pure `pub fn kitty_keyboard_enabled(disabled: Option<&str>) -> bool` (true unless the value is `"1"`). `enable_kitty_keyboard` returns the field. Rewrite the struct doc comment to the new reason (encoder exists; kill switch).
- `src-tauri/src/pty.rs` `build_terminal_session` (`:186`): the only production reader of `NERGAL_DISABLE_KITTY_KEYBOARD`: `NergalTerminalConfig::new().with_kitty_keyboard(kitty_keyboard_enabled(std::env::var("NERGAL_DISABLE_KITTY_KEYBOARD").ok().as_deref()))`.

### Phase 2. `terminal/kitty_keyboard.rs` (pure)

- `pub fn kitty_keys_active(flags: u16) -> bool { flags & 0b1001 != 0 }`.
- `pub fn route(event: &TerminalKeyEvent, flags: u16) -> Route` with `Route::{Legacy, Text, Direct(&'static [u8]), Escape, Kitty}` implementing the ordered list in `design.md` D2. Classification works from `event.code` and `event.key`/`text`, not from termwiz types: Enter/NumpadEnter, Tab, Backspace, Escape, F13..F24, `Numpad*`, text = a single printable char from `text` or `key` (reject `char::is_control`, like `map_event`). `Route::Escape` applies only to Escape with no modifier, flag 1 and not flag 8; modified Escape goes to `Kitty`.
- `pub fn encode(event, flags) -> Option<Vec<u8>>`: builds a `wezterm_input_types::KeyEvent` (`key_is_down: true`, `repeat_count: 1`, `leds` empty except `NUM_LOCK` for keypad digits when the typed key is a single digit, `raw: Some(RawKeyEvent{...})` only when a `phys_code` is known), sets the `#[cfg(windows)]` fields to stubs, calls `encode_kitty`, returns the bytes. `Route::Escape`'s `ESC [ 2 7 u` stays out of the encoder.
- `phys_code_for(code: &str, flags: u16) -> Option<PhysKeyCode>`: keypad codes (`Numpad0..9`, `NumpadDecimal/Divide/Multiply/Subtract/Add/Enter/Equals`) only when flag 8 is set, so NumpadEnter is plain Enter otherwise; `Key[A-Z]` and `Digit[0-9]` for flag 4's base-layout field.
- Key mapping into `wezterm_input_types::KeyCode`: Enter `Char('\r')`, Tab `Char('\t')`, Backspace `Char('\x08')`, Delete `Char('\x7f')`, Escape `Char('\x1b')`, text `Char(c)`, `Function(n)`. Modifiers map Shift, Ctrl, Alt, Meta -> SUPER. Pass the typed char (`Char('A')`) with SHIFT as the probe did.

### Phase 3. Session

- `src-tauri/src/terminal/session.rs`: wrap the incoming writer in `SharedSink(Arc<Mutex<Box<dyn Write + Send>>>)` (implements `Write`); give `Terminal::new` a `Box<SharedSink>` clone and keep one as `key_sink` (design D7). The mutex is held for one `write_all` plus `flush`, never across a session-lock acquisition.
- `pub fn kitty_flags(&self) -> u16`: `match self.terminal.get_keyboard_encoding() { KeyboardEncoding::Kitty(f) => f.bits(), _ => 0 }`.
- `key_down`: `let flags = self.kitty_flags(); if kitty_keys_active(flags) { match route(event, flags) { Text/Direct/Escape/Kitty => write the bytes to key_sink, return Ok(true); Legacy => map_event_raw then terminal.key_down } }`. Add `map_event_raw` (no Ctrl+Backspace remap) to `input.rs`, or a `kitty: bool` argument; one call site per path. At flags 0 or inactive flags the existing `map_event` path is untouched, and the S0 column of the matrix guards that.

### Phase 4. `pty.rs` precedence

- In `terminal_input_for_agent` (`:3070`) leave the order alone: `session_ptys` lookup, `cc_override` and `kind` (still `Submit` for Claude Code Ctrl+Enter whatever the flags), `note_input`, then `instances`. After taking `instances`, read `let flags = handle.session.lock().map(|s| s.kitty_flags()).unwrap_or(0);` and drop the guard before touching `instance.writer`. Compute `shift_enter` and the `direct` bytes only when `!kitty_keys_active(flags)`. Do not move the `instances` lock earlier and do not hold the session lock while writing.
- Known TOCTOU between this read and `key_down` re-reading the flags: one key in flight may use the newer state (design D5); no mitigation.

### Phase 5. Docs and specs

- `docs/architecture.md`: add the kitty key path under the input section if it describes the encoder; `docs/conventions.md` only if it states "kitty keyboard off".
- Update the module doc comment of `src-tauri/src/terminal/mod.rs` ("leaves Kitty keyboard protocol unadvertised").
- Update the existing spec through the archive of this change; no manual edit of `openspec/specs`.

## Per-phase risk

| Phase | Risk | Mitigation |
|---|---|---|
| 1 | The new dependency edge resolves differently from termwiz's copy. | Same git and tag; `cargo tree -i wezterm-input-types` shows one node. The macOS and Windows gates run in CI. |
| 1 | A test reads the real environment and flips with the runner. | `new()` and `with_colors` never read it; only `build_terminal_session` does. |
| 2 | `KeyEvent` literal breaks `windows-check`. | One constructor with `#[cfg(windows)]` stubs; no other literal in the tree. |
| 2 | Wrong shifted-char handling changes flag 4 output. | Matrix rows 14, 15 and 18; Shift-only text never reaches the encoder. |
| 2 | Keypad codes change Ctrl+NumpadEnter. | `phys_code_for` yields keypad codes only under flag 8; rows 30 and 31 and P3. |
| 3 | The shared sink deadlocks if wezterm-term writes while the session holds the sink. | The sink mutex is held only for one `write_all` + `flush`. |
| 3 | modifyOtherKeys 2 rewrites text while kitty is active. | Text is direct bytes (D2 rows 2 and 7); matrix rows M1 to M4. |
| 4 | A hack is skipped by mistake at flags 0, or fires while kitty keys are active. | Layer B table P1 to P4, plus the existing `pty_cc_send_now_tests.rs`. |
| 4 | Lock order inverted. | `note_input` and `instances` stay where they are; the flags are read under `instances` with a short session lock. |
| 4 | Holding the session lock while writing blocks the reader thread. | Read flags, drop the lock, then branch. |

## Manual checks (walk)

Claude Code session: type text (including Shift+Space and capitalised Spanish letters), Enter, Shift+Enter (newline in the draft), Ctrl+Enter (send now), Alt+Enter, Shift+Tab (cycles the mode), Escape (interrupt / dismiss), Ctrl+Backspace (delete word), Ctrl+C, arrows, history. After `/exit`, in the same shell, Ctrl+C, Ctrl+R and Ctrl+Backspace must work (checks that Claude Code resets modifyOtherKeys and the kitty flags). Codex session: type, Enter, Shift+Enter, Esc, Ctrl+C, Ctrl+T (alternate screen, its own stack at flags 0), arrows. Plain bash: Ctrl+Backspace deletes a word, Ctrl+C, Alt+b/Alt+f, Shift+Enter. Set `NERGAL_DISABLE_KITTY_KEYBOARD=1` for the app and confirm the old behavior. Kill `claude` with `kill -9`, see Ctrl+C break, run `reset` and see it recover. Record results in `handoff/evidence.md`.
