# Design: terminal-kitty-keyboard

Linear: FRI-683. Tier L, ceremony deep, risk medium.

## Context

`NergalTerminalConfig` returns `enable_kitty_keyboard() == false` and `enable_csi_u_key_encoding() == false` (`src-tauri/src/terminal/config.rs:79-85`). The doc comment gives the reason: termwiz never encodes kitty keys, so answering `CSI ? u` made apps skip modifyOtherKeys and Ctrl+Enter stayed `\r`. FRI-503 recorded that kitty comes back only with a real encoder.

The encoder exists: `KeyEvent::encode_kitty(flags)` in the wezterm checkout `wezterm-input-types/src/lib.rs:1638`, used by `wezterm-gui/src/termwindow/keyevent.rs:200-208` after reading `pane.get_keyboard_encoding()`. wezterm-term tracks the stack and exposes the current value through `TerminalState::get_keyboard_encoding()` (`term/src/terminalstate/mod.rs:2752`, `pub`, returns `KeyboardEncoding`; `Kitty(flags)` is the kitty case). `Terminal` derefs to `TerminalState`, so `session.terminal().get_keyboard_encoding()` works with no patch.

Stack operations in wezterm-term (`term/src/terminalstate/performer.rs:507-558`): push `CSI > f u`, pop `CSI < n u`, set `CSI = f ; m u`, query `CSI ? u` answered as `CSI ? <bits> u`. The stack lives on each `Screen` (`screen.rs:38`), so main and alternate screen are separate. `Screen::full_reset` clears it (`screen.rs:89`), reached from `ESC c` (`performer.rs:702`). All four operations are guarded by `config.enable_kitty_keyboard()`, so turning the config on is the only switch needed.

## Empirical probes (scratchpad PTY scripts, not in the repo)

A `pty.fork()` script ran each program with `TERM=xterm-256color`, no `TERM_PROGRAM`, answered DA1, DA2, XTVERSION and DECRQM 2026 like Nergal does, and logged the escape sequences the program wrote. Only the reply to `CSI ? u` changed between runs.

| Program | `CSI ? u` unanswered (today) | `CSI ? u` answered `CSI ? 0 u` |
|---|---|---|
| Claude Code 2.1.341 (`claude --model haiku`) | writes `CSI ? u`; no `CSI > n u`, no `CSI > 4;2 m` | writes `CSI ? u`, then `CSI > 4;2 m` (modifyOtherKeys 2) and `CSI > 5 u` (flags 1+4); writes `CSI < u` first at startup and again on exit |
| Codex 0.175.0 (`codex`) | writes `CSI ? u`, `CSI > 4;0 m`, `CSI > 5 u` | identical: Codex pushes flags 5 whether or not the query is answered |

Consequences:
1. Claude Code and Codex both ask for flags 5: disambiguate (1) and alternate keys (4). Neither asks for flag 2 (event types) or 8 (all keys). The first version does not need key release events for them.
2. Today wezterm-term ignores Codex's push because the config is off. Turning the config on changes Codex's key input too. Codex handles kitty `CSI u` natively (crossterm), so Ctrl+Enter, Shift+Enter and Alt+Enter become distinct for it.
3. Claude Code only enables its kitty and modifyOtherKeys modes when the query is answered. After this change it will push flags 5, and the Ctrl+Enter override and Shift+Enter line feed stop firing for it (they apply only at flags 0). Claude Code accepts both forms, so there is no regression. The builder verifies Claude Code behaviour in a real session (see tasks 8.x).
4. The probe could not confirm that Claude Code emits OSC 9;4 (`terminal-alerts-progress` D8). It does not matter here.

### Encoder behavior (probed with a scratch crate against the same git tag)

The standalone crate `wezterm-input-types` (git tag `20240203-110809-5046fc22`, `default-features = false`) built offline with `euclid`, `lazy_static`, `bitflags 1.3`, `wezterm-dynamic`, `thiserror`, `ordered-float`, `num-traits`. A scratch program fed `KeyEvent`s to `encode_kitty` and logged the bytes. Results that shape the design:

| Key | flags 1 | flags 5 | flags 9 | Verdict |
|---|---|---|---|---|
| Enter | `\r` | `\r` | `ESC[13;1u` | ok |
| Ctrl+Enter / Shift+Enter / Alt+Enter | `ESC[13;5u` / `;2u` / `;3u` | same | same | ok |
| Escape | `\x1b` | `\x1b` | `ESC[27;1u` | quirk: spec wants `ESC[27u` with flag 1 |
| Tab / Shift+Tab | `\t` / `ESC[9;2u` | same | `ESC[9;1u` / `ESC[9;2u` | ok |
| Backspace / Ctrl+Backspace | `0x7f` / `ESC[127;5u` | same | `ESC[127;1u` / `;5u` | ok |
| Delete (plain) | `0x08` | `0x08` | `ESC[3;1~` | **bug**: plain Delete returns Ctrl+H |
| Ctrl+Delete | `ESC[3;5~` | same | same | ok |
| a / Shift+A | `a` / `A` | `a` / `ESC[97:65;2u` | `a` / `A` | quirk: flag 4 turns Shift+A into CSI u; spec keeps text |
| Alt+a / Ctrl+c / Ctrl+Space | `ESC[97;3u` / `ESC[99;5u` / `ESC[32;5u` | same | same | ok |
| Ctrl+Shift+A | `ESC[97;6u` | `ESC[97:65;6u` | `ESC[97;6u` | ok |
| Alt+é | `ESC[233;3u` | same | same | ok |
| Up / Home / F1 | `ESC[1;1A` / `ESC[1;1H` / `ESC[11;1~` | same | same | works, but legacy xterm forms are better known |
| F13 | `ESC[57376;1u` | same | same | ok |
| Numpad1 (NumLock on, phys code set) / NumpadEnter | text `1` / `\r` | same | `ESC[57400;129u` / `ESC[57414;1u` | ok, needs `phys_code` and the NumLock led |
| é (plain) | `é` | `é` | `ESC[233;1u` | acceptable |

## Decisions

### D1. Depend on `wezterm-input-types`, do not vendor or rewrite

Add `wezterm-input-types = { git = "https://github.com/wezterm/wezterm.git", tag = "20240203-110809-5046fc22", default-features = false }` beside the existing `termwiz` and `wezterm-term` entries (`src-tauri/Cargo.toml:84-86`). Same repo, same tag, so no second checkout; new crates in `Cargo.lock` are small leaf crates.

Alternatives considered:
- Vendor the function with attribution. Rejected: the function depends on `KeyEvent`, `Modifiers`, `PhysKeyCode`, `KeyCode::to_phys`, `us_layout_unshift` and `ctrl_mapping`, about 400 lines of the crate; a partial copy rots and carries the same quirks.
- Write Nergal's own encoder from the kitty spec (~150 lines). Rejected for now: it would fix the three quirks in place, but it re-implements the keypad table, F13+ codes, alternate-key logic and unit tests that upstream has. The wrapper (D3) fixes the quirks with less code. Revisit if more quirks show up; the wrapper's `encode` function is the seam to swap.
- Patch the `wezterm-term` fork. Rejected: no fork exists.

Cross-platform: `KeyEvent` and `RawKeyEvent` have `#[cfg(windows)]` fields (`win32_uni_char`, `scan_code`). Every struct literal in Nergal must set them under `#[cfg(windows)]` with a stub value, or the `windows-check` CI gate fails. The crate itself compiles on all three targets.

### D2. Route by need: kitty only where it adds information

Calling the encoder for every key would change keys that already work and would hit the quirks (plain Delete). The wrapper routes:

| Key | Route |
|---|---|
| Escape, flag 1 set | kitty, `ESC[27u` (wrapper-made) |
| Enter, Tab, Backspace with Shift, Ctrl, Alt or Super | kitty encoder |
| Text key with Ctrl, Alt or Super | kitty encoder |
| F13 to F24 | kitty encoder |
| Flag 8: Enter, Tab, Backspace, Escape, text, keypad | kitty encoder |
| Everything else, including Shift-only text, arrows, Home, End, Insert, Delete, Page keys, F1 to F12, plain keys | legacy termwiz |
| Event code `IME` | plain text |

Modified arrows, Home, End, F1 to F12, Insert, Delete and Page keys keep the termwiz xterm form (`CSI 1;5A`, `CSI 15;5~`). It carries the same information as the kitty form and every kitty-aware parser reads it.

Alternative: route everything through the encoder when flags are non-zero (what wezterm-gui does). Rejected: it sends plain Delete as `0x08` and Shift+A as `CSI 97:65;2u` with flags 5, both of which would break Claude Code and Codex typing.

### D3. The wrapper fixes the quirks, with Red tests

`terminal/kitty_keys.rs` owns the routing and three corrections: plain Delete is never sent to the encoder (D2 routes it to termwiz, so `ESC[3~`); Escape with flag 1 becomes `ESC[27u`; Shift-only text is sent as text even with flag 4. If a future upstream tag fixes them, the wrapper tests still pass and the special cases can go.

### D4. Reading the flags

`TerminalSession::kitty_flags()` returns `u16` bits from `self.terminal.get_keyboard_encoding()`: `Kitty(flags)` gives `flags.bits()`, any other encoding gives 0. A `KeyboardEncoding::Win32` or `CsiU` is not a kitty state. The kill switch keeps the config off, so the stack stays empty and the flags read 0: one mechanism, no second flag check.

Kill switch: `NERGAL_DISABLE_KITTY_KEYBOARD=1`, read when a `NergalTerminalConfig` is built, through a pure `kitty_keyboard_enabled(value: Option<&str>) -> bool` like `KittySwitches::from_values` (`terminal/kitty_gate.rs:236`). It is separate from `NERGAL_DISABLE_KITTY` (graphics) because the two protocols fail independently.

### D5. Hack precedence: kitty wins whenever flags are non-zero

`pty.rs` `terminal_input_for_agent` reads the flags first (a short session lock, released before any write; the writer lock is never taken under the session lock because writers block in `write_all` while the reader thread needs the session lock). Then:
- flags 0: the three hacks apply as today (Claude Code Ctrl+Enter override, Shift+Enter LF, Ctrl+Backspace to Ctrl+W in `map_event`);
- flags non-zero: no hack; the key goes to `session.key_down`, which routes per D2.

Why drop the hacks under kitty: the program asked for kitty keys, so Ctrl+Backspace as `ESC[127;5u` is what it expects and an LF for Shift+Enter would be a different key than the one it registered. Claude Code and Codex parse the kitty forms (probe: both push flags 5).

Alternative: keep the Claude Code Ctrl+Enter override under kitty too. Rejected: it writes the modifyOtherKeys form, which Claude Code also accepts, but then the override and the kitty encoder would disagree on one chord for no reason. If the walk shows Claude Code mishandling `ESC[13;2u` for Shift+Enter, the fallback is a one-line restriction of the LF hack to Claude Code sessions; record it in `handoff/evidence.md`.

### D6. Flag 2 and 8 limits

The frontend sends key down only (`terminalService.ts` has a `keydown` listener and no `keyup`; `TerminalKeyEvent` has no event type). wezterm-term's reply to `CSI ? u` reports whatever the stack holds, and Nergal cannot rewrite it, so an app that pushes flag 2 believes release events exist. The encoder with flag 2 emits no `:1` suffix for presses, so presses stay valid. Release events never arrive. This is documented as a known limit (spec "The first kitty keyboard version reports key presses only"). A follow-up can add a keyup path in `terminalService.ts` and a `kind` field in `TerminalKeyEvent`. Modifier-only keys are dropped twice already: `isModifierOrDead` in the frontend and `map_event` in the backend; they stay dropped.

Lock bits: the encoder adds the Caps Lock (64) and Num Lock (128) bits whenever the `leds` field has them. Sending them for every chord would turn Ctrl+Enter into `ESC[13;133u` on a typical keyboard, which strict parsers may not match. Nergal leaves `leds` empty, except for keypad digits where NumLock decides whether the key is a digit or a navigation key. The frontend sends `numLock` (from `getModifierState("NumLock")`) in `TerminalKeyEvent`, optional and ignored by the legacy path.

### D7. Shared writer for the kitty branch

`Session::key_down` today lets `terminal.key_down` write through the writer wezterm-term owns (wezterm-term wraps it in its own threaded writer, so encoder bytes reach the underlying writer asynchronously; `pty_cc_send_now_tests.rs` documents this). The kitty branch needs to write to the same underlying writer, which in production is the `PtyWriteQueue` writer. `TerminalSession` wraps the writer it receives in a small `Arc<Mutex<Box<dyn Write + Send>>>` adapter, gives wezterm-term one handle and keeps another. The mutex serialises the two paths; they are not ordered against each other, which is fine because a key and a terminal reply never depend on each other. Tests that pass a captured writer see both paths.

Alternative: return bytes from `key_down` and let `pty.rs` write them to `instance.writer` as the hack path does. Rejected: it splits one encoder's output across two writers (the queue and the raw writer) and makes the Red tests depend on `PtyManager`.

## Key path

```mermaid
flowchart TD
    FE["terminalService keydown: TerminalKeyEvent (code, key, text, mods, numLock)"] --> TI["terminal_input"]
    TI --> TIA["terminal_input_for_agent"]
    TIA --> FL{"kitty flags of the active screen != 0?"}
    FL -- "no (0)" --> H1{"hack applies?"}
    H1 -- "Shift+Enter" --> LF["write 0x0a"]
    H1 -- "Claude Code Ctrl+Enter" --> CC["write ESC[27;5;13~"]
    H1 -- "none" --> MAP["map_event (Ctrl+Backspace to Ctrl+W) then termwiz key_down"]
    FL -- "yes" --> RT{"route (D2)"}
    RT -- "IME text, Shift-only text, plain keys, arrows, F1-F12, Delete" --> MAP2["map_event without the Ctrl+W remap, then termwiz key_down"]
    RT -- "Escape with flag 1" --> ESC["write ESC[27u"]
    RT -- "Enter/Tab/Backspace with modifiers, Ctrl/Alt/Super text, F13+, flag 8 keys" --> ENC["wezterm-input-types encode_kitty"]
    ENC --> W["session writer: ordered with wezterm replies"]
    ESC --> W
    MAP --> W
    MAP2 --> W
    LF --> PW["instance writer (existing direct path)"]
    CC --> PW
```

## Red-test matrix

Rust tests in `src-tauri/src/terminal/kitty_keys_tests.rs` and `session_kitty_keys_tests.rs` feed `TerminalKeyEvent`s to a `TerminalSession` whose writer is captured, after writing the push sequence that sets the context. Rows marked (CC) also pass `claude_code = true` to `terminal_input_for_agent` in `src-tauri/src/pty_kitty_keys_tests.rs`. Context names: **shell** = flags 0 (plain shell, or Claude Code and Codex before they push); **cc/codex** = flags 5 (`ESC[>5u`); **nvim/helix** = flags 1 (`ESC[>1u`; neovim and helix ask for disambiguate only); **all-keys** = flags 9 (`ESC[>9u`, kitty-style editors and games).

| # | Key | shell (flags 0) | nvim/helix (flags 1) | cc/codex (flags 5) | all-keys (flags 9) |
|---|---|---|---|---|---|
| 1 | Enter | `\r` | `\r` | `\r` | `ESC[13;1u` |
| 2 | Shift+Enter | `\n` | `ESC[13;2u` | `ESC[13;2u` | `ESC[13;2u` |
| 3 | Ctrl+Enter | `\r` (CC: `ESC[27;5;13~`) | `ESC[13;5u` | `ESC[13;5u` | `ESC[13;5u` |
| 4 | Alt+Enter | `ESC \r` | `ESC[13;3u` | `ESC[13;3u` | `ESC[13;3u` |
| 5 | Escape | `ESC` | `ESC[27u` | `ESC[27u` | `ESC[27;1u` |
| 6 | Tab | `\t` | `\t` | `\t` | `ESC[9;1u` |
| 7 | Shift+Tab | `ESC[Z` | `ESC[9;2u` | `ESC[9;2u` | `ESC[9;2u` |
| 8 | Backspace | `0x7f` | `0x7f` | `0x7f` | `ESC[127;1u` |
| 9 | Ctrl+Backspace | `0x17` | `ESC[127;5u` | `ESC[127;5u` | `ESC[127;5u` |
| 10 | Delete | `ESC[3~` | `ESC[3~` | `ESC[3~` | `ESC[3;1~` |
| 11 | Ctrl+Delete | `ESC[3;5~` | `ESC[3;5~` | `ESC[3;5~` | `ESC[3;5~` |
| 12 | a | `a` | `a` | `a` | `a` |
| 13 | Shift+a | `A` | `A` | `A` | `A` |
| 14 | Alt+a | `ESC a` | `ESC[97;3u` | `ESC[97;3u` | `ESC[97;3u` |
| 15 | Ctrl+c | `0x03` | `ESC[99;5u` | `ESC[99;5u` | `ESC[99;5u` |
| 16 | Ctrl+Shift+a | `0x01` | `ESC[97;6u` | `ESC[97:65;6u` | `ESC[97;6u` |
| 17 | Ctrl+Space | `0x00` | `ESC[32;5u` | `ESC[32;5u` | `ESC[32;5u` |
| 18 | Space | ` ` | ` ` | ` ` | `ESC[32;1u` |
| 19 | é (typed) | `é` | `é` | `é` | `ESC[233;1u` |
| 20 | Alt+é | `ESC é` | `ESC[233;3u` | `ESC[233;3u` | `ESC[233;3u` |
| 21 | IME text `é` (code `IME`) | `é` | `é` | `é` | `é` |
| 22 | Up | `ESC[A` | `ESC[A` | `ESC[A` | `ESC[A` |
| 23 | Ctrl+Up | `ESC[1;5A` | `ESC[1;5A` | `ESC[1;5A` | `ESC[1;5A` |
| 24 | Home, End, PageUp, Insert | legacy | legacy | legacy | legacy |
| 25 | F1 | `ESC O P` | `ESC O P` | `ESC O P` | `ESC O P` |
| 26 | Ctrl+F5 | `ESC[15;5~` | `ESC[15;5~` | `ESC[15;5~` | `ESC[15;5~` |
| 27 | F13 | `ESC[25~`-family legacy (assert equals today's bytes) | `ESC[57376;1u` | `ESC[57376;1u` | `ESC[57376;1u` |
| 28 | Numpad1, NumLock on | `1` | `1` | `1` | `ESC[57400;129u` |
| 29 | NumpadEnter | `\r` | `\r` | `\r` | `ESC[57414;1u` |
| 30 | Shift or Ctrl pressed alone | nothing | nothing | nothing | nothing |

The shell column is the regression guard: each byte string is asserted equal to what the current code writes (the builder first records the baseline with the unchanged code in the same test file, then flips the expectations for the other columns).

Stack and switch tests (`session_kitty_keys_tests.rs`): query at start `ESC[?0u`; push, query, pop, query; alt screen isolation; `ESC[=1;1u` set then query; `ESC c` clears; push beyond 128 entries does not panic; `NERGAL_DISABLE_KITTY_KEYBOARD=1` via the pure `kitty_keyboard_enabled` gives silence and legacy keys for every row of the shell column after `ESC[>5u`.

## Risks

| Risk | Mitigation |
|---|---|
| A TUI crashes or is killed without popping flags; the shell then receives `ESC[99;5u` for Ctrl+C and cannot interrupt. | `reset` (RIS) clears the stack (spec scenario). The kill switch restores the old behavior. Not mitigated automatically because fish 4 legitimately holds flags at the prompt. |
| Claude Code mishandles `ESC[13;2u` for Shift+Enter. | Fallback in D5; the walk checks Shift+Enter, Ctrl+Enter and newline insertion in a real Claude Code session. |
| Codex input changes because its push is no longer ignored. | The Red matrix covers flags 5; the walk checks Codex typing, Enter, Shift+Enter, Esc and Ctrl+C. |
| Alt+key in nvim and helix now arrives as `CSI u`. | Both enable flag 1 only when they support it; the walk checks it if either is installed (neither was available on the dev host). |
| `KeyEvent` literal breaks the Windows build. | `#[cfg(windows)]` fields in the single constructor; the `windows-check` CI gate verifies. |
| IME composition under flag 8. | Route table sends code `IME` as text. |
| Flag 2 apps wait for releases that never arrive. | Spec limit; apps that need releases are out of scope for the first version. |

## Out of scope

Key release and repeat events, modifier-only keys, Caps Lock and Num Lock bits for ordinary keys, flag 16 beyond what the encoder does, hyper and meta modifiers, reporting the keyboard layout's alternate keys beyond the US-layout guess the encoder makes, a user setting.
