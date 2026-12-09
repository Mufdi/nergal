# Implementation Plan: terminal-kitty-keyboard

> Grounded in the codebase of branch `mufdidev/fri-678-terminal-capabilities` at commit 5c302e31, symbols verified 2026-12-09. Line numbers drift when sibling changes land first; re-anchor by symbol name.

## Builder coordination

The five terminal changes of the FRI-678 batch are built one after the other on one branch. Re-read each shared file before editing it. This change is built after `terminal-alerts-progress`.

- `src-tauri/src/terminal/session.rs`: this change edits `TerminalSession::with_config_and_pixels` (writer wrapper), `key_down` and adds `kitty_flags`. `terminal-alerts-progress` adds an `alerts` field, a handler install line right after `Terminal::new` and an `observe` loop in `advance_bytes`. Keep the handler install and the writer wrapper in separate statements; the writer passed to `Terminal::new` becomes the wrapper handle, nothing else about that call changes.
- `src-tauri/src/terminal/types.rs`: this change adds an optional `num_lock: bool` (serde default) to `TerminalKeyEvent`. Other changes of the batch edit `CellSnapshot` and `GridSnapshot`, not this struct. Every `TerminalKeyEvent` literal in tests (`session.rs` `evt`, `input.rs`, `pty_cc_send_now_tests.rs`) needs the field; use `..Default`-free literals and add `num_lock: false`.
- `src-tauri/src/pty.rs`: this change edits `terminal_input_for_agent` and `claude_code_key_override` neighbors only. `terminal-alerts-progress` edits `build_terminal_session` and the reader thread.
- `src/components/terminal/terminalService.ts`: this change edits `sendKeyEvent` (one field) and `sendSpecialKeyToActive` (one field). Other changes edit paint and mouse code; keep the edit to those two functions.
- `src/lib/types.ts`: `TerminalKeyEvent` gains `numLock?: boolean`; other changes add payload types elsewhere in the file.
- `src-tauri/Cargo.toml` and `Cargo.lock`: this change adds one git dependency; no other change of the batch touches dependencies. A plain `cargo check` resolves it from the existing git checkout of the same repo and tag.
- `src-tauri/src/terminal/mod.rs`: add `pub(crate) mod kitty_keys;` and the test modules beside the existing ones.

## Verified codebase facts (do not re-assume)

- Config: `NergalTerminalConfig` impl of `TerminalConfiguration` returns `false` for `enable_csi_u_key_encoding` and `enable_kitty_keyboard` at `src-tauri/src/terminal/config.rs:79-85`; the struct doc comment at `config.rs:26-45` explains why and must be rewritten. `NergalTerminalConfig::new()` is `config.rs:48-50`; `with_colors` builds the struct (`:52-60`). Leave `enable_csi_u_key_encoding` false: turning it on wraps Ctrl+Backspace in `ESC[8;5u` for the wezterm path.
- wezterm-term: all kitty operations are guarded by `self.config.enable_kitty_keyboard()` (`term/src/terminalstate/performer.rs:507-558`); query reply `write!(self.writer, "\x1b[?{}u", flags.bits())` at `:552`; `get_keyboard_encoding()` is `pub` at `term/src/terminalstate/mod.rs:2752`; stack per `Screen` at `term/src/screen.rs:38`; `Screen::full_reset` clears it (`:89`), reached from RIS (`performer.rs:702`). `TerminalState::key_up_down` chooses `KeyboardEncoding::CsiU` when `enable_csi_u_key_encoding` (`term/src/terminalstate/keyboard.rs:7-20`).
- termwiz `KeyboardEncoding` is `Xterm | CsiU | Win32 | Kitty(KittyKeyboardFlags)` (`termwiz/src/input.rs:29`); `KittyKeyboardFlags` is `termwiz::escape::csi::KittyKeyboardFlags` (bitflags: 1 disambiguate, 2 event types, 4 alternate keys, 8 all keys as escape codes, 16 associated text).
- Encoder: `KeyEvent::encode_kitty(&self, flags: wezterm_input_types::KittyKeyboardFlags) -> String` at `wezterm-input-types/src/lib.rs:1638-1830`. `KeyEvent` fields: `key: KeyCode, modifiers: Modifiers, leds: KeyboardLedStatus, repeat_count: u16, key_is_down: bool, raw: Option<RawKeyEvent>` plus `#[cfg(windows)] win32_uni_char` (`lib.rs:1408-1429`). `RawKeyEvent` has `key, modifiers, leds, phys_code: Option<PhysKeyCode>, raw_code: u32, repeat_count, key_is_down, handled: Handled` plus `#[cfg(windows)] scan_code` (`lib.rs:1237-1257`). `KeyCode` has no Enter, Tab, Backspace, Escape or Delete variants: they are `Char('\r')`, `Char('\t')`, `Char('\x08')`, `Char('\x1b')`, `Char('\x7f')` (`lib.rs:22-90` comments). `wezterm_input_types::KittyKeyboardFlags` is a separate bitflags type (`lib.rs` near `bitflags::bitflags! { pub struct KittyKeyboardFlags: u16`); convert with `from_bits_truncate(termwiz_flags.bits())`.
- Probed encoder bytes are tabulated in `design.md` ("Encoder behavior"). Three deviations the wrapper must handle: plain `Char('\x7f')` returns `\x08`; plain `Char('\x1b')` returns `\x1b` with flag 1; `Char('A')` with SHIFT and flag 4 returns `CSI 97:65;2u`.
- `wezterm-input-types` builds standalone at the pinned tag with `default-features = false` (scratch build, offline). Its dependencies: `bitflags 1.3`, `euclid 0.22`, `lazy_static`, `wezterm-dynamic` (path crate in the same git repo), plus transitive `thiserror`, `ordered-float`, `num-traits`.
- Key path: frontend `sendKeyEvent` builds `TerminalKeyEvent` at `src/components/terminal/terminalService.ts:1408-1421`; `keydown` listener at `:~905-960` filters modifier-only and dead keys with `isModifierOrDead` and there is no `keyup` listener; IME text goes through `sendText` with `code: "IME"` (`:1427-1440`). `TerminalKeyEvent` (Rust) is `src-tauri/src/terminal/types.rs:108-123`; (TS) `src/lib/types.ts:173-181`.
- Backend: `terminal_input` is `src-tauri/src/pty.rs:2966`; it calls `terminal_input_for_agent` (`pty.rs:3033`). Inside, `cc_override` comes from `claude_code_key_override` (`pty.rs:3018-3022`, returns `ESC[27;5;13~` for Ctrl+Enter or Ctrl+NumpadEnter only); `shift_enter` (`pty.rs:3068-3073`) writes `\n` through `instance.writer`; both skip `session.key_down` (`pty.rs:3074-3086`). The session lock is taken only after the direct writes, and the doc at `pty.rs:333` states the reader thread must never wait on a lock held across a blocking write; keep the lock order.
- `map_event` is `src-tauri/src/terminal/input.rs:19-100`; Ctrl+Backspace becomes `Char('w')` + CTRL at `input.rs:47-49`; lone modifier codes return `None` at `:20-40`; keypad codes `Numpad0..9` fall to the text branch (`:92-100`), `NumpadEnter` maps to `KeyCode::Enter` (`:58`).
- `TerminalSession::key_down` is `session.rs:652-658`: `map_event` then `self.terminal.key_down`. `TerminalSession` receives the writer as `Box<dyn Write + Send>` and hands it to `Terminal::new` (`session.rs:229-235`); wezterm-term wraps it in a threaded writer (`pty_cc_send_now_tests.rs:20-28` comment). `status_reply` (`session.rs:149-166`) is the existing second writer, set in `build_terminal_session` (`pty.rs:188`).
- Existing tests that encode today's behavior and must change: `kitty_keyboard_query_is_not_answered_by_default` (`session.rs:1474`), `kitty_flags_push_does_not_change_ctrl_enter` (`session.rs:1479`), `app_session_ignores_legacy_kitty_keyboard_config_key` (`pty.rs:3700`, asserts silence). Tests that must keep passing: `modify_other_keys_distinguishes_ctrl_enter` (`session.rs:1489`), `default_mode_keeps_ctrl_enter_legacy_until_modify_other_keys` (`:1499`), `shift_enter_matches_plain_enter_by_default` (`:1334`), and `pty_cc_send_now_tests.rs` (all, flags are 0 there).
- The env-switch pattern: `KittySwitches::from_values(Option<&str>, Option<&str>)` and `from_env` (`terminal/kitty_gate.rs:228-248`); env names `DISABLE_ENV`/`QUERY_ENV` are `NERGAL_DISABLE_KITTY` and `NERGAL_KITTY_QUERY`.
- Probe results for Claude Code 2.1.341 and Codex 0.175.0 are in `design.md` ("Empirical probes"). Neither `nvim` nor `hx` is installed on the dev host.

## Plan

### Phase 1. Dependency and config

- `src-tauri/Cargo.toml`: add `wezterm-input-types` next to `termwiz` (`:84-86`) with the same git and tag, `default-features = false`.
- `src-tauri/src/terminal/config.rs`: add `kitty_keyboard: bool` to `NergalTerminalConfig`, a pure `pub fn kitty_keyboard_enabled(disabled: Option<&str>) -> bool` (true unless the value is `"1"`), constructor `with_kitty_keyboard(bool)`, and have `new()` read `NERGAL_DISABLE_KITTY_KEYBOARD`. `enable_kitty_keyboard` returns the field. Rewrite the struct doc comment to the new reason (encoder exists; kill switch).

### Phase 2. `terminal/kitty_keys.rs` (pure)

- `pub fn route(event: &TerminalKeyEvent, flags: u16) -> Route` with `Route::{Legacy, Escape, Kitty}` implementing the table in `design.md` D2. Key classification works from `event.code` and `event.key`/`text`, not from termwiz types: Enter/NumpadEnter, Tab, Backspace, Escape, F13..F24, `Numpad*`, text key = a single printable char from `text` or `key`.
- `pub fn encode(event, flags) -> Option<Vec<u8>>`: builds a `wezterm_input_types::KeyEvent` (`key_is_down: true`, `repeat_count: 1`, `leds` empty except NUM_LOCK for keypad digits when `event.num_lock`, `raw: Some(RawKeyEvent{...})` only when a `phys_code` is known), sets the `#[cfg(windows)]` fields to stubs, calls `encode_kitty`, returns the bytes. `Route::Escape` returns `ESC [ 2 7 u` without calling the encoder.
- `phys_code_for(code: &str) -> Option<PhysKeyCode>`: `Numpad0..9`, `NumpadDecimal/Divide/Multiply/Subtract/Add/Enter/Equals`, `Key[A-Z]`, `Digit[0-9]`. The letter and digit codes feed flag 4's base-layout field; keep the table small and total.
- Key mapping into `wezterm_input_types::KeyCode`: Enter `Char('\r')`, Tab `Char('\t')`, Backspace `Char('\x08')`, Delete `Char('\x7f')`, Escape `Char('\x1b')`, text `Char(c)`, `Function(n)`, arrows, Home, End, PageUp, PageDown, Insert. Modifiers map Shift, Ctrl, Alt, Meta -> SUPER. Do not set `Modifiers::SHIFT` on a text key when the typed char is already shifted; pass the typed char (`Char('A')`) with SHIFT as the probe did.

### Phase 3. Session

- `src-tauri/src/terminal/session.rs`: wrap the incoming writer in `SharedSink(Arc<Mutex<Box<dyn Write + Send>>>)` (implements `Write`); give `Terminal::new` a `Box<SharedSink>` clone and keep one as `key_sink`.
- `pub fn kitty_flags(&self) -> u16`: `match self.terminal.get_keyboard_encoding() { KeyboardEncoding::Kitty(f) => f.bits(), _ => 0 }`.
- `key_down`: `let flags = self.kitty_flags(); if flags != 0 { match route(event, flags) { Kitty|Escape => write encoded bytes to key_sink, return Ok(true); Legacy => fallthrough } }`. The fallthrough must skip the Ctrl+Backspace remap while `flags != 0`: split `map_event` into `map_event` (keeps the remap, used at flags 0) and `map_event_raw` (no remap) in `input.rs`, or add a `kitty: bool` argument; keep one call site per path.
- Code `IME` and Shift-only text return `Legacy`; the legacy path writes the char via termwiz, so no special writer is needed.

### Phase 4. `pty.rs` precedence

- In `terminal_input_for_agent`, before computing `cc_override` and `shift_enter`, read the flags with a short lock: `let flags = handle.session.lock().map(|s| s.kitty_flags()).unwrap_or(0)` and drop the guard. Compute `cc_override` and `shift_enter` only when `flags == 0`. Do not hold the session lock while taking `instance.writer`.
- The `InputKind::Submit` classification uses `cc_override.is_some()`; under kitty with Claude Code, Ctrl+Enter must still count as a submit for `note_input`. Make `classify_key` cover Ctrl+Enter (it already receives `event.code`, `ctrl`) or set `kind = Submit` when `claude_code && ctrl-enter` regardless of the flags; check `classify_key` first and add a test.

### Phase 5. Frontend

- `terminalService.ts`: `sendKeyEvent` adds `numLock: e.getModifierState("NumLock")`; `sendSpecialKeyToActive` leaves it undefined.
- `src/lib/types.ts`: `numLock?: boolean`. Rust `TerminalKeyEvent` gets `#[serde(default)] pub num_lock: bool`.

### Phase 6. Docs and specs

- `docs/architecture.md`: add the kitty key path under the input section if it describes the encoder; `docs/conventions.md` only if it states "kitty keyboard off".
- Update the module doc comment of `src-tauri/src/terminal/mod.rs` ("leaves Kitty keyboard protocol unadvertised").
- Update the existing spec through the archive of this change; no manual edit of `openspec/specs`.

## Per-phase risk

| Phase | Risk | Mitigation |
|---|---|---|
| 1 | Cargo adds crates and bumps nothing else. | Check `cargo tree -d` for a second `bitflags` major (termwiz may use 2.x; the encoder needs 1.3, two majors coexist). Run the macOS and Windows gates in CI. |
| 2 | `KeyEvent` literal breaks `windows-check`. | One constructor with `#[cfg(windows)]` stubs; no other literal in the tree. |
| 2 | Wrong shifted-char handling changes flag 4 output. | Rows 13 and 16 of the matrix; Shift-only text never reaches the encoder. |
| 3 | The shared sink deadlocks if wezterm-term writes while the session holds the sink. | The sink mutex is held only for one `write_all` + `flush`; never across a session lock acquisition. |
| 4 | A hack is skipped by mistake at flags 0, or fires at flags != 0. | `pty_kitty_keys_tests.rs` rows 2 and 3, plus the existing `pty_cc_send_now_tests.rs`. |
| 4 | Holding the session lock while writing to the PTY blocks the reader thread. | Read flags, drop the lock, then branch. |
| 5 | `getModifierState` differs under some WebKitGTK versions. | Optional field; missing means NumLock off, which only affects flag 8 keypad keys. |

## Manual checks (walk)

Claude Code session: type text, Enter, Shift+Enter (newline in the draft), Ctrl+Enter (send now), Alt+Enter, Escape (interrupt / dismiss), Ctrl+Backspace (delete word), Ctrl+C, arrows, history. Codex session: type, Enter, Shift+Enter, Esc, Ctrl+C, arrows. Plain bash: Ctrl+Backspace deletes a word, Ctrl+C, Alt+b/Alt+f, Shift+Enter. Set `NERGAL_DISABLE_KITTY_KEYBOARD=1` for the app and confirm the old behavior. Kill `claude` with `kill -9`, see Ctrl+C break, run `reset` and see it recover. Record results in `handoff/evidence.md`.
