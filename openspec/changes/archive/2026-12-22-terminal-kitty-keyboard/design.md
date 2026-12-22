# Design: terminal-kitty-keyboard

Linear: FRI-683. Tier L, ceremony deep, risk medium.

## Context

`NergalTerminalConfig` returns `enable_kitty_keyboard() == false` and `enable_csi_u_key_encoding() == false` (`src-tauri/src/terminal/config.rs:79-85`). The doc comment gives the reason: termwiz never encodes kitty keys, so answering `CSI ? u` made apps skip modifyOtherKeys and Ctrl+Enter stayed `\r`. FRI-503 recorded that kitty comes back only with a real encoder.

The encoder exists: `KeyEvent::encode_kitty(flags)` in the wezterm checkout `wezterm-input-types/src/lib.rs:1638`, used by `wezterm-gui/src/termwindow/keyevent.rs:200-208` after reading `pane.get_keyboard_encoding()`. wezterm-term tracks the stack and exposes the current value through `TerminalState::get_keyboard_encoding()` (`term/src/terminalstate/mod.rs:2752`, `pub`, returns `KeyboardEncoding`; `Kitty(flags)` is the kitty case). `Terminal` derefs to `TerminalState`, so `session.terminal().get_keyboard_encoding()` works with no patch.

Stack operations in wezterm-term (`term/src/terminalstate/performer.rs:507-558`): push `CSI > f u`, pop `CSI < n u`, set `CSI = f ; m u`, query `CSI ? u` answered as `CSI ? <bits> u`. The stack lives on each `Screen` (`screen.rs:38`), so main and alternate screen are separate. `Screen::full_reset` clears it (`screen.rs:89`), reached from `ESC c` (`performer.rs:702`). Push, set and query are guarded by `config.enable_kitty_keyboard()`; pop (`PopKittyState`, `performer.rs:541-545`) is not, which is harmless because the stack stays empty while the config is off. Turning the config on is the only switch needed.

## Empirical probes (scratchpad PTY scripts, not in the repo)

A `pty.fork()` script ran each program with `TERM=xterm-256color`, no `TERM_PROGRAM`, answered DA1, DA2, XTVERSION and DECRQM 2026 like Nergal does, and logged the escape sequences the program wrote. Only the reply to `CSI ? u` changed between runs.

| Program | `CSI ? u` unanswered (today) | `CSI ? u` answered `CSI ? 0 u` |
|---|---|---|
| Claude Code 2.1.341 (`claude --model haiku`) | writes `CSI ? u`; no `CSI > n u`, no `CSI > 4;2 m` | writes `CSI ? u`, then `CSI > 4;2 m` (modifyOtherKeys 2) and `CSI > 5 u` (flags 1+4); writes `CSI < u` first at startup and again on exit |
| Codex 0.175.0 (`codex`) | writes `CSI ? u`, `CSI > 4;0 m`, `CSI > 5 u` | identical: Codex pushes flags 5 whether or not the query is answered |

Consequences:
1. Claude Code and Codex both ask for flags 5: disambiguate (1) and alternate keys (4). Neither asks for flag 2 (event types) or 8 (all keys). The first version does not need key release events for them.
2. Today wezterm-term ignores Codex's push because the config is off. Turning the config on changes Codex's key input too. Codex handles kitty `CSI u` natively (crossterm), so Ctrl+Enter, Shift+Enter and Alt+Enter become distinct for it.
3. Claude Code only enables its kitty and modifyOtherKeys modes when the query is answered. After this change it will push flags 5, and the Ctrl+Enter override and Shift+Enter line feed stop firing for it (they apply only at flags 0). Claude Code accepts both forms, so there is no regression. The builder verifies Claude Code behaviour in a real session (see tasks 7.x).
4. Claude Code also writes `CSI > 4;2 m` (modifyOtherKeys 2) next to `CSI > 5 u`. wezterm-term then keeps `modify_other_keys = Some(2)` and termwiz encodes Shift+Space as `ESC[27;2;32~`, Shift+É as `ESC[27;2;201~` and every Ctrl+letter as `ESC[27;5;<c>~` (`termwiz/src/input.rs:300-302`). D2 bypasses termwiz for text while kitty keys are active.
   Measured on 2.1.341 in a trusted folder (`pty.fork`, `CSI ? u` answered `CSI ? 0 u`, then `/exit` and Enter): startup writes `CSI < u`, `CSI > 5 u`, `CSI > 4;2 m`; exit writes `CSI < u`, `CSI > 4 m` twice and `CSI < u` once more, i.e. Claude Code does reset both modes. Opening the external editor (Ctrl+G) also writes `CSI > 4 m` twice before handing over the terminal, so nano and vim see no modifyOtherKeys. The editor run did not capture the push, so the re-enable after the editor closes is not measured. A crash (`kill -9`) or another program can still leave the level set, and RIS does not clear it (`performer.rs:662-705`; only DECSTR does, `terminalstate/mod.rs:1263`), so D8 makes the invariant independent of the agent.
5. The probe could not confirm that Claude Code emits OSC 9;4 (`terminal-alerts-progress` D8). It does not matter here.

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

Add `wezterm-input-types = { git = "https://github.com/wezterm/wezterm.git", tag = "20240203-110809-5046fc22", default-features = false }` beside the existing `termwiz` and `wezterm-term` entries (`src-tauri/Cargo.toml:84-86`). Same repo, same tag, so no second checkout. The crate is already in `Cargo.lock` as a dependency of termwiz (`termwiz/Cargo.toml:48`) and `termwiz::input::Modifiers` is a re-export of its type, so the lock gains no crate and there is no second `bitflags` major to reconcile; the builder confirms with `cargo tree -i wezterm-input-types`.

Alternatives considered:
- Vendor the function with attribution. Rejected: the function depends on `KeyEvent`, `Modifiers`, `PhysKeyCode`, `KeyCode::to_phys`, `us_layout_unshift` and `ctrl_mapping`, about 400 lines of the crate; a partial copy rots and carries the same quirks.
- Write Nergal's own encoder from the kitty spec (~150 lines). Rejected for now: it would fix the three quirks in place, but it re-implements the keypad table, F13+ codes, alternate-key logic and unit tests that upstream has. The wrapper (D3) fixes the quirks with less code. Revisit if more quirks show up; the wrapper's `encode` function is the seam to swap.
- Patch the `wezterm-term` fork. Rejected: no fork exists.

Cross-platform: `KeyEvent` and `RawKeyEvent` have `#[cfg(windows)]` fields (`win32_uni_char`, `scan_code`). Every struct literal in Nergal must set them under `#[cfg(windows)]` with a stub value, or the `windows-check` CI gate fails. The crate itself compiles on all three targets.

### D2. Route by need: kitty only where it adds information

Kitty keys are active when `flags & 0b1001 != 0` (bit 1 disambiguate or bit 8 report all keys; `kitty_keys_active`). Flags that hold neither (2, 4, 16 alone) behave as flags 0 for every key and for the hacks (D5): the encoder adds nothing for them and Claude Code or Codex never push them without bit 1.

Calling the encoder for every key would change keys that already work and would hit its quirks (plain Delete, flag 4 on Shift+A). The wrapper walks this list in order and takes the first match:

| # | Key | Route |
|---|---|---|
| 1 | Lone modifier | nothing (dropped by `map_event`) |
| 2 | Code `IME`; or text with no Ctrl/Alt/Super that is Shift-only, or any such text when flag 8 is not set | text: direct UTF-8 write, termwiz and modifyOtherKeys never consulted |
| 3 | Unshifted text with no Ctrl/Alt/Super, flag 8 set, not `IME` | kitty encoder (ASCII letters stay text unless flag 4 is also set, then `ESC[97;1u`; space and non-ASCII escape) |
| 4 | Escape with no modifier, flag 1 set, flag 8 not set | wrapper bytes `ESC[27u` |
| 5 | Escape with a modifier, or any Escape under flag 8 | kitty encoder |
| 6 | Enter, Tab, Backspace with Shift, Ctrl, Alt or Super | kitty encoder (NumpadEnter is Enter unless flag 8, see below) |
| 7 | Unmodified Enter, Tab, Backspace, flag 8 not set | direct bytes `\r`, `\t`, `0x7f` |
| 8 | Unmodified Enter, Tab, Backspace under flag 8 | kitty encoder |
| 9 | Text with Ctrl, Alt or Super; F13 to F24 | kitty encoder |
| 10 | Keypad keys, flag 8 set, typed key a single digit or a keypad operator | kitty encoder with `phys_code` and the Num Lock led for digits |
| 11 | Keypad keys, flag 8 set, typed key a navigation name (`End`, `Home`, `PageDown`, ...) | legacy termwiz, through the `map_event` keypad fix of D9 |
| 12 | Everything else: arrows, Home, End, Insert, Delete, Page keys, F1 to F12, with or without modifiers | legacy termwiz (Delete stays `ESC[3~` even under flag 8) |

"Text" is a single printable character from `text` or `key`; control characters are not text, matching `map_event`.

NumpadEnter: `phys_code_for` yields keypad codes only when flag 8 is set. Without flag 8 NumpadEnter maps to Enter with no `phys_code`, so Ctrl/Shift+NumpadEnter encode as `ESC[13;5u`/`;2u`, the parity `claude_code_key_override` keeps today (`claude_code_key_override`). With flag 8 it is `ESC[57414;1u` and `ESC[57414;5u`, which is what a report-all-keys app asked for.

Escape precedence: flag 8 beats the Escape wrapper. The wrapper exists only because the encoder returns `\x1b` for plain Escape with flag 1; under flag 8 the encoder already returns `ESC[27;1u`.

Why direct bytes for rows 2 and 7: they bypass termwiz, so modifyOtherKeys 2 (which Claude Code pushes next to flags 5) cannot rewrite Shift+Space or Shift+É into `ESC[27;2;...~`, and they share the ordered writer of D7.

Alternative: route everything through the encoder while flags are non-zero (what wezterm-gui does). Rejected: plain Delete would go out as `0x08` and Shift+A as `CSI 97:65;2u` with flags 5, breaking typing in Claude Code and Codex.

### D3. The wrapper fixes the quirks, with Red tests

`terminal/kitty_keyboard.rs` (named apart from the `kitty_keys: KittyKeyReader` field of `TerminalSession`, which reads kitty graphics ids) owns the routing and three corrections: plain Delete never reaches the encoder (row 12); Escape with flag 1 and no modifier becomes `ESC[27u` (row 4); Shift-only text is text even with flag 4 (row 2). If a future upstream tag fixes them, the wrapper tests still pass and the special cases can go.

### D4. Reading the flags and the kill switch

`TerminalSession::kitty_flags()` returns `u16` bits from `self.terminal.get_keyboard_encoding()`: `Kitty(flags)` gives `flags.bits()`, any other encoding gives 0. `kitty_keys_active(flags)` is the single predicate used by `key_down` and by `pty.rs`. The kill switch keeps the config off, so the stack stays empty and the flags read 0: one mechanism, no second check.

Kill switch: `NERGAL_DISABLE_KITTY_KEYBOARD=1`, through a pure `kitty_keyboard_enabled(value: Option<&str>) -> bool` like `KittySwitches::from_values` (`terminal/kitty_gate.rs:236`). It is separate from `NERGAL_DISABLE_KITTY` (graphics) because the protocols fail independently. Default for tests: `NergalTerminalConfig::new()` and `with_colors` both set `kitty_keyboard = true` without reading the environment, so `cargo test` does not depend on the runner's environment. Only production, `build_terminal_session` (`build_terminal_session` in `pty.rs`), applies `.with_kitty_keyboard(kitty_keyboard_enabled(std::env::var("NERGAL_DISABLE_KITTY_KEYBOARD").ok().as_deref()))`. The switch affects sessions created after the app starts with the variable set.

### D5. Hack precedence: kitty wins whenever kitty keys are active

`terminal_input_for_agent` keeps its order: `session_ptys` lookup, `cc_override` and `kind` (still `Submit` for Claude Code Ctrl+Enter whatever the flags), `note_input`, then `instances`, so the documented order `session_ptys -> instances` holds. After taking `instances` it locks the session once. With that single guard it reads `kitty_flags()`:
- kitty keys not active and a hack applies (`shift_enter` or `cc_override`): drop the guard, then write the direct bytes through `instance.writer` as today (the writer lock is never taken under the session lock);
- otherwise: call `key_down` on the same guard, which routes per D2 and reads the same flags, so the decision and the encoding cannot disagree (no TOCTOU). The reader thread needs the session lock to advance, and `key_sink` writes into the non-blocking `PtyWriteQueue`, so holding the guard across `key_down` does not stall it; the legacy path already did this.

Why drop the hacks under kitty: the program asked for kitty keys, so Ctrl+Backspace as `ESC[127;5u` is what it expects and an LF for Shift+Enter would be a different key than the one it registered. Alternative: keep the Claude Code Ctrl+Enter override under kitty. Rejected: the override and the encoder would disagree on one chord for no reason. If the walk shows Claude Code mishandling `ESC[13;2u` for Shift+Enter, the fallback is a one-line restriction of the LF hack to Claude Code sessions; record it in `handoff/evidence.md`.

### D6. Flag 2 and 8 limits, lock bits

The frontend sends key down only (`terminalService.ts` has a `keydown` listener and no `keyup`; `TerminalKeyEvent` has no event type). wezterm-term's reply to `CSI ? u` reports whatever the stack holds, so an app that pushes flag 2 believes release events exist. The encoder with flag 2 emits no `:1` suffix for presses, so presses stay valid; releases never arrive. Documented as a known limit. A follow-up can add a keyup path and a `kind` field. Modifier-only keys are dropped twice already: `isModifierOrDead` in the frontend and `map_event` in the backend.

Lock bits: the encoder adds the Caps Lock (64) and Num Lock (128) bits when `leds` has them. Sending them for every chord would turn Ctrl+Enter into `ESC[13;133u`. Nergal leaves `leds` empty, except Num Lock for keypad digits under flag 8, where it decides between digit and navigation key. Nergal derives that from the typed key: `key == "1"` (a single digit) means on and `key == "End"` (a navigation name) means off. This is more reliable on WebKitGTK than `getModifierState("NumLock")` and needs no frontend or `TerminalKeyEvent` change. Caps Lock is never set (the backend never receives it).

### D7. Shared writer sink and key ordering

`TerminalSession` wraps the writer it receives in `SharedSink(Arc<Mutex<Box<dyn Write + Send>>>)`, gives `Terminal::new` one clone and keeps another (`key_sink`). While kitty keys are active, `key_down` writes text, plain Enter/Tab/Backspace and every kitty-encoded key through `key_sink`, synchronously and under one mutex, so that set reaches the PTY in the order pressed. Terminal replies (DA, cursor reports) still travel through wezterm-term's threaded writer and may interleave with keys; no key depends on a reply.

Residual: arrows, Home, End, Insert, Delete, Page keys and F1 to F12 go through `terminal.key_down`, whose writer is a thread hop (`terminalstate/mod.rs:448-509`). A named key pressed within the same few milliseconds as a `key_sink` key can overtake it or trail it. Accepted: typed text is always in the ordered set, a human cannot press two keys inside one thread hop, and key auto-repeat of an arrow is one key kind. The Red test asserts only the ordered set (`h`, `i`, Shift+Enter, `x`). Making the named keys ordered too would need Nergal to track `application_cursor_keys` and `modify_other_keys`, which wezterm-term does not expose; rejected for now. The precedent bug (`pty.rs:170-171`) was reply-versus-reply, not key-versus-key. Tests that pass a captured writer see both paths.

Alternative: return bytes from `key_down` and let `pty.rs` write them to `instance.writer` as the hack path does. Rejected: it splits one encoder's output across two writers and makes the Red tests depend on `PtyManager`.

### D8. The kitty lifetime owns modifyOtherKeys (invariant `shell_after_agent`)

Invariant: after the agent exits, the shell prompt receives legacy keys: Ctrl+C is `0x03`, Ctrl+R is `0x12`, Ctrl+Backspace erases a word (`0x17`). Claude Code already resets (see Empirical probes), but the guarantee must not depend on the agent.

Rule, decided per parsed action, never per read chunk. `TerminalSession` already parses each read into a `Vec<Action>` (`self.parser.parse_as_vec`, `advance_bytes`). Every place that hands actions to `self.terminal.perform_actions` in `session.rs` (`perform_with_sixel_rows`, both of its calls, and the `apply_items` path) goes through one helper `perform_tracked(actions)`. The helper splits the batch around boundary actions: `Action::CSI(CSI::Keyboard(Keyboard::PushKittyState { .. } | Keyboard::PopKittyState(_) | Keyboard::SetKittyState { .. }))` and `Action::Esc(Esc::Code(EscCode::FullReset))`. Actions before a boundary run as one `perform_actions` call; the boundary runs alone: read `kitty_keys_active(self.kitty_flags())` before and after it, and when it went active to not active, run `self.terminal.perform_actions(vec![Action::CSI(CSI::Mode(Mode::XtermKeyMode { resource: XtermKeyModifierResource::OtherKeys, value: None }))])` before the next action. That is exactly what `CSI > 4 m` parses to (`termwiz/src/escape/csi.rs:2043-2053`) and it sets `modify_other_keys = None` (`terminalstate/mod.rs:1944-1952`). It writes nothing to the PTY, produces no reply and is not the disallowed `Terminal::advance_bytes` (`src-tauri/clippy.toml`, `docs/architecture.md:68`), so no `#[allow]` is needed. Batches without a boundary action take the existing single `perform_actions` call: no extra cost in the common case. Both exits of `advance_bytes` (the plain-batch early return and the `apply_items` path) reach `perform_tracked` because it replaces the inner calls, not the exits.

Properties:
- Deterministic: the cut points depend only on the parsed action stream, so any split of the same bytes into reads gives the same result. Fish popping and vim setting `CSI > 4;2 m` right after, in one read or two, leaves vim's level set (the clear runs after the pop and before the set). A program that pushes, sets the level, pops and exits within one read is cleared at the pop.
- Screen switches are not kitty-flag boundary actions, so entering or leaving the alternate screen never clears the modifyOtherKeys level. They do empty the alternate screen's kitty stack (`perform_alt_screen_toggle`: a `PopKittyState(128)` on the alternate screen before leaving it and right after entering it), because wezterm clears a stack only on RIS and a program that dies in the alternate screen would otherwise hand its flags to the next program that enters it; the main screen's stack is untouched, consistent with kitty's per-screen stacks. `ESC c` is a boundary because it clears the flags but not the level; a pop on the alternate stack counts like any pop, reading the flags of the current screen.
- A push of flags that hold neither bit 1 nor bit 8 (for example push 5, set the level, push 2) takes the active flags to not active just as a pop does, so a push is a boundary too; a push that keeps the flags active (push 5, push 9) never clears the level.
- A program using modifyOtherKeys alone (vim) never makes the flags active, so it is untouched.
- A program killed or suspended without popping keeps flags and level until it resumes or `reset`, exactly as without this rule (see Risks, Ctrl+Z).
- Test trap removed: because the decision is per action, a test may write `ESC[>4;2m ESC[>5u ESC[<u` in one `advance_bytes` call.
Alternative considered: inject on agent process exit (the PTY lifecycle is tracked in `pty.rs`); rejected because the shell under the agent outlives it and other programs (nvim) can leak the same way, so the terminal-state rule is simpler and local to one file.

### D9. Keypad navigation keys with Num Lock off

With Num Lock off the frontend sends code `Numpad1` with key `End` and no `text` (`isPrintable("End")` is false). `map_event` has no case for `Numpad*` codes, so the `_` branch takes the first char of `key` and writes `E`; Numpad8 writes `A` and NumpadDecimal `D` today. This change fixes it in `map_event` (`input.rs`): a `Numpad*` code whose `key` is `Home`, `End`, `ArrowUp`, `ArrowDown`, `ArrowLeft`, `ArrowRight`, `PageUp`, `PageDown`, `Insert` or `Delete` maps to the corresponding `KeyCode`; `Clear` (Numpad5) returns `None`. This changes the S0 column from the "today's bytes" garbage to the correct keys; it is a bug fix recorded here on purpose. The row 29 expectation `ESC[F` therefore holds in every column.

## Key path

```mermaid
flowchart TD
    FE["terminalService keydown: TerminalKeyEvent (code, key, text, mods)"] --> TI["terminal_input"]
    TI --> TIA["terminal_input_for_agent: note_input, then instances lock"]
    TIA --> FL{"kitty keys active? (flags & 9 != 0)"}
    FL -- "no" --> H1{"hack applies?"}
    H1 -- "Shift+Enter" --> LF["write 0x0a via instance writer"]
    H1 -- "Claude Code Ctrl+Enter" --> CC["write ESC[27;5;13~ via instance writer"]
    H1 -- "none" --> MAP["map_event (Ctrl+Backspace to Ctrl+W), termwiz key_down, modifyOtherKeys applies"]
    FL -- "yes" --> RT{"route (D2)"}
    RT -- "text, IME, Shift-only text, plain Enter/Tab/Backspace" --> DIR["direct bytes"]
    RT -- "Escape no mods, flag 1" --> ESC["ESC[27u"]
    RT -- "modified Enter/Tab/Backspace/Escape, Ctrl/Alt/Super text, F13+, flag 8 keys" --> ENC["encode_kitty"]
    RT -- "arrows, Home/End, Insert, Delete, Page, F1-F12" --> MAP2["map_event without the Ctrl+W remap, termwiz key_down (not ordered with key_sink)"]
    DIR --> W["key_sink: ordered among these writes"]
    ESC --> W
    ENC --> W
```

## Red-test matrix

The matrix is split by layer so every expectation is reachable at the layer that produces it.

**Layer A, session** (`TerminalSession::key_down` and `advance_bytes`, captured writer, context set by writing the push sequence; tests in `session_kitty_keyboard_tests.rs` and pure `route`/`encode` tests in `kitty_keyboard_tests.rs`). Test hygiene: one session per cell (legacy routes reach the sink through the asynchronous ThreadedWriter, so late bytes of one cell would leak into the next), a drain that waits a short grace period after the last byte, and a fixed wait for every "writes nothing" assertion. It never sees the `pty.rs` hacks, so Shift+Enter is `\r` at flags 0 here (the existing `shift_enter_matches_plain_enter_by_default` asserts it). Contexts: **S0** flags 0; **F1** `ESC[>1u` (neovim, helix); **F5** `ESC[>5u` (Codex); **F9** `ESC[>9u` (kitty-style editors); **F13** `ESC[>13u` (flags 8+4+1) for rows 13, 14, 21 only (`a` is `ESC[97;1u`, Shift+a stays `A`, `é` is `ESC[233;1u`). Flags 2 alone behave as S0 (one extra assertion per hack-free row set: Ctrl+Enter `\r`, Ctrl+Backspace `0x17`).

| # | Key | S0 | F1 | F5 | F9 |
|---|---|---|---|---|---|
| 1 | Enter | `\r` | `\r` | `\r` | `ESC[13;1u` |
| 2 | Shift+Enter | `\r` | `ESC[13;2u` | `ESC[13;2u` | `ESC[13;2u` |
| 3 | Ctrl+Enter | `\r` | `ESC[13;5u` | `ESC[13;5u` | `ESC[13;5u` |
| 4 | Alt+Enter | `ESC \r` | `ESC[13;3u` | `ESC[13;3u` | `ESC[13;3u` |
| 5 | Escape | `ESC` | `ESC[27u` | `ESC[27u` | `ESC[27;1u` |
| 6 | Ctrl+Escape, Alt+Escape, Shift+Escape | today's bytes | `ESC[27;5u`, `ESC[27;3u`, `ESC[27;2u` | same | same |
| 7 | Tab | `\t` | `\t` | `\t` | `ESC[9;1u` |
| 8 | Shift+Tab | `ESC[Z` | `ESC[9;2u` | `ESC[9;2u` | `ESC[9;2u` |
| 9 | Backspace | `0x7f` | `0x7f` | `0x7f` | `ESC[127;1u` |
| 10 | Ctrl+Backspace | `0x17` | `ESC[127;5u` | `ESC[127;5u` | `ESC[127;5u` |
| 11 | Delete | `ESC[3~` | `ESC[3~` | `ESC[3~` | `ESC[3~` |
| 12 | Ctrl+Delete | `ESC[3;5~` | `ESC[3;5~` | `ESC[3;5~` | `ESC[3;5~` |
| 13 | a | `a` | `a` | `a` | `a` |
| 14 | Shift+a | `A` | `A` | `A` | `A` |
| 15 | Shift+Space | ` ` | ` ` | ` ` | ` ` |
| 16 | Alt+a | `ESC a` | `ESC[97;3u` | `ESC[97;3u` | `ESC[97;3u` |
| 17 | Ctrl+c | `0x03` | `ESC[99;5u` | `ESC[99;5u` | `ESC[99;5u` |
| 18 | Ctrl+Shift+a | `0x01` | `ESC[97;6u` | `ESC[97:65;6u` | `ESC[97;6u` |
| 19 | Ctrl+Space | `0x00` | `ESC[32;5u` | `ESC[32;5u` | `ESC[32;5u` |
| 20 | Space | ` ` | ` ` | ` ` | `ESC[32;1u` |
| 21 | é (typed) | `é` | `é` | `é` | `ESC[233;1u` |
| 22 | Alt+é | `ESC é` | `ESC[233;3u` | `ESC[233;3u` | `ESC[233;3u` |
| 23 | IME text `é` (code `IME`) | `é` | `é` | `é` | `é` |
| 24 | Up, Ctrl+Up | `ESC[A`, `ESC[1;5A` | same | same | same |
| 25 | Home, End, PageUp, Insert | legacy | legacy | legacy | legacy |
| 26 | F1, Ctrl+F5 | `ESC O P`, `ESC[15;5~` | same | same | same |
| 27 | F13 | today's bytes | `ESC[57376;1u` | same | same |
| 28 | Numpad1 (typed `1`) | `1` | `1` | `1` | `ESC[57400;129u` |
| 29 | Numpad1 (typed `End`), Numpad8 (typed `ArrowUp`) | `ESC[F`, `ESC[A` | same | same | same |
| 30 | NumpadEnter | `\r` | `\r` | `\r` | `ESC[57414;1u` |
| 31 | Ctrl+NumpadEnter, Shift+NumpadEnter | today's bytes | `ESC[13;5u`, `ESC[13;2u` | same | `ESC[57414;5u`, `ESC[57414;2u` |
| 32 | Shift or Ctrl pressed alone | nothing | nothing | nothing | nothing |

Where a cell says "today's bytes" the builder first records the baseline from the unchanged code in the same test and then asserts it; the S0 column is the regression guard for the whole change.

**Layer A, modifyOtherKeys precedence and the `shell_after_agent` invariant.** Contexts: **MOK0** `ESC[>4;2m` alone (flags 0); **CC** `ESC[>4;2m` then `ESC[>5u` (what Claude Code writes); **POP** CC followed by `ESC[<u` and no `ESC[>4m` (the leak case: D8 clears the level); **EXIT** CC followed by `ESC[<u` and `ESC[>4m` (what Claude Code writes); **RIS** CC followed by `ESC c`.

| # | Key | MOK0 | CC | POP | EXIT | RIS |
|---|---|---|---|---|---|---|
| M1 | Shift+Space | `ESC[27;2;32~` | ` ` | ` ` | ` ` | ` ` |
| M2 | Shift+É | `ESC[27;2;201~` | `É` | `É` | `É` | `É` |
| M3 | Ctrl+Enter | `ESC[27;5;13~` | `ESC[13;5u` | `\r` | `\r` | `\r` |
| M4 | Ctrl+c | `ESC[27;5;99~` | `ESC[99;5u` | `0x03` | `0x03` | `0x03` |
| M5 | Ctrl+r, Ctrl+Backspace | `ESC[27;5;114~`, `ESC[27;5;119~` | `ESC[114;5u`, `ESC[127;5u` | `0x12`, `0x17` | `0x12`, `0x17` | `0x12`, `0x17` |
| M6 | a, Enter | `a`, `\r` | `a`, `\r` | `a`, `\r` | `a`, `\r` | `a`, `\r` |

Extra row M7: CC, then `ESC[?1049h` (alternate screen, empty stack), then Ctrl+Enter in a non-Claude-Code session gives `ESC[27;5;13~`: a screen switch is not a pop, so the level stays set.

Precedence rule: while kitty keys are active, modifyOtherKeys has no effect (text and plain keys are direct bytes, chords are kitty); when the flags go from active to 0 on the same screen, D8 clears the level locally (on a pop, set, push or full reset that ends the active flags), so POP, EXIT and RIS give legacy keys; a level set while kitty keys are not active applies as before (MOK0). Where a cell is a baseline the builder records it from the unchanged code first.

**Layer B, pty** (`terminal_input_for_agent`, `pty_kitty_keyboard_tests.rs`, hacks live here). Contexts: shell session, Claude Code session (`claude_code = true`), each at flags 0, 2 and 5.

| # | Key | shell, flags 0 | CC, flags 0 | CC, flags 2 | CC, flags 5 | shell, flags 5 |
|---|---|---|---|---|---|---|
| P1 | Shift+Enter | `\n` | `\n` | `\n` | `ESC[13;2u` | `ESC[13;2u` |
| P2 | Ctrl+Enter | `\r` | `ESC[27;5;13~` | `ESC[27;5;13~` | `ESC[13;5u` | `ESC[13;5u` |
| P3 | Ctrl+NumpadEnter | `\r` | `ESC[27;5;13~` | `ESC[27;5;13~` | `ESC[13;5u` | `ESC[13;5u` |
| P4 | Ctrl+Backspace | `0x17` | `0x17` | `0x17` | `ESC[127;5u` | `ESC[127;5u` |

Kill switch at this layer (task 4.1): sessions built with `NergalTerminalConfig::new().with_kitty_keyboard(false)` through `with_config_and_pixels`, as `pty_cc_send_now_tests.rs` builds its session; after `ESC[>5u` a shell session gives `0x0d` for Ctrl+Enter and `0x0a` for Shift+Enter, and a Claude Code session gives `ESC[27;5;13~` for Ctrl+Enter. The env-to-config wiring is a pure `kitty_keyboard_enabled` plus a `build_terminal_session_with_config` variant, so no test touches the process environment.

Plus `InputKind::Submit` recorded for Claude Code Ctrl+Enter at flags 0 and 5, push 5 then pop then Ctrl+Backspace giving `0x17`, and the ordering test (`h`, `i`, Shift+Enter, `x` at F5 arrive in that order).

Stack and switch tests (`session_kitty_keyboard_tests.rs`): query at start `ESC[?0u`; push, query, pop, query; alt screen isolation; `ESC[=1;1u` set then query; `ESC c` clears; push beyond 128 entries does not panic; a session built with `with_kitty_keyboard(false)` is silent after `ESC[>5u` and `ESC[?u` (fixed wait), and every S0-column row holds after `ESC[>5u`; the pty-layer kill-switch expectations live in the Layer B tests above. `kitty_keyboard_enabled(None|Some("0")) == true`, `Some("1") == false`.

## Risks

| Risk | Mitigation |
|---|---|
| A TUI crashes or is killed without popping flags; the shell then receives `ESC[99;5u` for Ctrl+C and cannot interrupt. | `reset` (RIS) clears the stack (spec scenario). The kill switch restores the old behavior. Not mitigated automatically because fish 4 legitimately holds flags at the prompt. |
| An agent leaves modifyOtherKeys 2 on after it exits (Claude Code does not: it writes `CSI > 4 m`; a crash or another program might) and RIS does not clear it. | D8: the terminal clears the level on each push, pop, set or `ESC c` that takes the kitty flags from active to not active; Red rows M5 and the `shell_after_agent` scenarios; walk 7.7 confirms in a real shell after `/exit`. A program killed without popping keeps flags and level until `reset`. |
| Claude Code mishandles `ESC[13;2u` for Shift+Enter. | Fallback in D5; the walk checks Shift+Enter, Ctrl+Enter and newline insertion in a real Claude Code session, plus Shift+Tab (also sent through `sendSpecialKeyToActive`, now `ESC[9;2u`). |
| AltGr characters (`@ # [ ] { }` and `~` on a Spanish layout) arrive with `altKey` set in some WebKitGTK builds and would take the Kitty route (`ESC[64;3u`). | Not expected (today they leave as `ESC @`, no reports); the walk types them in Claude Code. |
| Ctrl+Z reaches Claude Code and Codex as `ESC[122;5u` under flags 5. If the agent suspends without popping, the job-control shell keeps flags 5 and Ctrl+C is `ESC[99;5u` until `fg`; D8 does not fire because the flags stay active. | Accepted (same family as a killed program, cured by `fg` or `reset`); the walk checks that Ctrl+Z suspends, Ctrl+C works in the shell and `fg` returns. |
| Codex input changes because its push is no longer ignored. | The matrix covers flags 5; the walk checks typing, Enter, Shift+Enter, Esc, Ctrl+C and Ctrl+T (alternate screen with its own stack at flags 0). |
| Alt+key in nvim and helix arrives as `CSI u`. | Both enable flag 1 only when they support it; neither was available on the dev host. |
| A named key (arrow, F-key) overtakes or trails a key pressed in the same few milliseconds (D7). | Accepted; bounded to the named-key set; text and Enter are ordered. |
| `KeyEvent` literal breaks the Windows build. | `#[cfg(windows)]` fields in the single constructor; the `windows-check` CI gate verifies. |
| IME composition under flag 8. | Row 2 sends code `IME` as text. |
| Flag 2 apps wait for releases that never arrive. | Spec limit; apps that need releases are out of scope. |

## Out of scope

Key release and repeat events, modifier-only keys, Caps Lock bit, Num Lock bit for anything but keypad digits under flag 8, flag 16 beyond what the encoder does, hyper and meta modifiers, alternate keys beyond the US-layout guess the encoder makes, ordering of named keys against text, a user setting.
