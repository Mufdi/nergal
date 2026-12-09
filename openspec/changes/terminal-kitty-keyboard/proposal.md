Linear: FRI-683

## Why

Nergal tells programs it has no kitty keyboard protocol, because its key encoder (termwiz) cannot produce kitty sequences. Claude Code and Codex both ask for it. Without it, Ctrl+Enter, Shift+Enter, Ctrl+Backspace, Alt+key and similar chords need per-key hacks in `pty.rs` and `input.rs`. Every new chord in a program needs another hack. The wezterm tree already ships a kitty encoder (`encode_kitty` in `wezterm-input-types`) and wezterm-term already tracks the kitty flag stack; Nergal switches both off.

## What Changes

- Turn `enable_kitty_keyboard` on. wezterm-term then answers `CSI ? u` and tracks the flag stack per screen.
- When the active flags are non-zero, Nergal encodes the keys that need kitty form with the `wezterm-input-types` encoder, added as a dependency from the same git tag. Everything else keeps the current termwiz path.
- Fix three upstream encoder quirks in a thin wrapper: plain Delete, plain Escape with flag 1, and shifted text with flag 4.
- When no flags are active, behavior stays as today, including the Claude Code Ctrl+Enter override, the Shift+Enter line feed and the Ctrl+Backspace remap. When flags are active, the kitty encoding wins over those three hacks.
- Add the kill switch `NERGAL_DISABLE_KITTY_KEYBOARD=1`. It restores today's behavior: no answer to `CSI ? u`, flag pushes ignored.
- Known limits: no key release events (the frontend sends key down only), no modifier-only keys, no lock-key modifier bits except for keypad digits.
- **BREAKING (behavior)**: programs that push kitty flags now receive kitty sequences for chords they used to get as legacy bytes. Claude Code and Codex push flags 5. A program that crashes without popping them leaves the shell in kitty mode until `reset`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `terminal-wezterm`: RENAMED and MODIFIED "Kitty keyboard protocol not advertised" to "Kitty keyboard protocol is advertised and tracked"; MODIFIED "Input encoding via wezterm"; ADDED requirements for kitty key encoding, legacy fallback, hack precedence and the limits of the first version.

## Impact

- Rust: `src-tauri/Cargo.toml` (new git dependency), `src-tauri/src/terminal/config.rs`, a new `src-tauri/src/terminal/kitty_keys.rs`, `src-tauri/src/terminal/session.rs` (`key_down`, flag accessor, shared writer), `src-tauri/src/terminal/input.rs`, `src-tauri/src/terminal/types.rs` (two optional lock fields), `src-tauri/src/pty.rs` (`terminal_input_for_agent`).
- Frontend: `src/components/terminal/terminalService.ts` (`sendKeyEvent` adds the NumLock state), `src/lib/types.ts`.
- `Cargo.lock` gains the small crates `wezterm-input-types` needs. No schema change, no setting.
