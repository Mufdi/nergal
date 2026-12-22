Linear: FRI-683

## Why

Nergal tells programs it has no kitty keyboard protocol, because its key encoder (termwiz) cannot produce kitty sequences. Claude Code and Codex both ask for it. Without it, Ctrl+Enter, Shift+Enter, Ctrl+Backspace, Alt+key and similar chords need per-key hacks in `pty.rs` and `input.rs`. Every new chord in a program needs another hack. The wezterm tree already ships a kitty encoder (`encode_kitty` in `wezterm-input-types`) and wezterm-term already tracks the kitty flag stack; Nergal switches both off.

## What Changes

- Turn `enable_kitty_keyboard` on. wezterm-term then answers `CSI ? u` and tracks the flag stack per screen.
- When the active flags are non-zero, Nergal encodes the keys that need kitty form with the `wezterm-input-types` encoder, added as a dependency from the same git tag. Everything else keeps the current termwiz path.
- Fix three upstream encoder quirks in a thin wrapper: plain Delete, plain Escape with flag 1, and shifted text with flag 4.
- Kitty keys are active when the flags hold bit 1 or bit 8. While they are not active, behavior stays as today, including the Claude Code Ctrl+Enter override, the Shift+Enter line feed, the Ctrl+Backspace remap and modifyOtherKeys. While they are active, the kitty rules win over those hacks and over modifyOtherKeys (Claude Code pushes both `ESC[>4;2m` and `ESC[>5u`); typed text and plain Enter, Tab and Backspace are written directly and in order.
- Add the kill switch `NERGAL_DISABLE_KITTY_KEYBOARD=1`. It restores today's behavior: no answer to `CSI ? u`, flag pushes ignored.
- Tie modifyOtherKeys to the kitty lifetime: on each kitty push, pop, set or full reset that takes the flags from active to not active, Nergal clears the modifyOtherKeys level locally (decided per parsed action, not per read), so the shell after an agent exits receives legacy keys (Ctrl+C `0x03`, Ctrl+R `0x12`) even if the agent never resets it.
- Fix `map_event` for keypad keys with Num Lock off (`Numpad1` with key `End` sent `E`; now it is End).
- Known limits: no key release events (the frontend sends key down only), no modifier-only keys, no Caps Lock bit, and the Num Lock bit only for keypad digits under flag 8, read from the typed key.
- **BREAKING (behavior)**: programs that push kitty flags now receive kitty sequences for chords they used to get as legacy bytes. Claude Code and Codex push flags 5. A program that crashes without popping them leaves the shell in kitty mode until `reset`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `terminal-wezterm`: RENAMED and MODIFIED "Kitty keyboard protocol not advertised" to "Kitty keyboard protocol is advertised and tracked"; MODIFIED "Input encoding via wezterm"; ADDED requirements for kitty key encoding, kitty over modifyOtherKeys, legacy fallback, hack precedence, key ordering and the limits of the first version.

## Impact

- Rust: `src-tauri/Cargo.toml` (new git dependency), `src-tauri/src/terminal/config.rs`, a new `src-tauri/src/terminal/kitty_keyboard.rs`, `src-tauri/src/terminal/session.rs` (`key_down`, flag accessor, shared writer), `src-tauri/src/terminal/input.rs` (keypad navigation keys), `src-tauri/src/pty.rs` (`terminal_input_for_agent`).
- Frontend: no change.
- `Cargo.lock` gains a dependency edge only: `wezterm-input-types` is already locked through termwiz. No schema change, no setting.
