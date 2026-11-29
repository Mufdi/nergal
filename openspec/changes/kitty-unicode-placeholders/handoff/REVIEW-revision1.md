# Review: kitty-unicode-placeholders, Revision 1 (FRI-624)

Diff `d1f14c9..a6090af`. Date: 2026-11-28. Read-only review.

## Scope and method

- Read the full diff: `kitty_gate.rs`, `pty.rs`, `pty_claude_images_tests.rs`, design D10, the spec requirement, implementation.md "Revision 1", tasks.md.
- Sliced the Claude Code 2.1.332 binary at every offset the design cites.
- Read `portable-pty 0.9.0` `cmdbuilder.rs` for `env`, `env_remove`, `get_env` and the spawn path.
- Ran `cargo test --lib pty_claude_images`: 15 pass.

## Verified without findings

- **CC `337940938`.** `Xyo` accepts `kitty(<v>)` from 0.28.0, `kitty`, `ghostty`. `M(e)` returns `settled: true` on `forced` before tmux, screen and bg checks.
- **CC `337946164`.** `imageFiles` settles to yes when the variable is set, before the tmux check.
- **CC `352817961`.** The graphics probe runs only while `kittyGraphics` is `pending`. A forced reading sends no probe.
- **CC `353447328`.** `Y(F && C)` reads `imageFiles` only when `Hbn(source)` is true.
- **CC `329195424`.** The variable sits in the user-facing display list next to `CLAUDE_CODE_NO_FLICKER`.
- **`env_remove` sticks.** The unix spawn calls `env_clear` and then applies the map (`cmdbuilder.rs:528-530`).
- **Every PTY.** `spawn_pty` holds the only non-test `CommandBuilder`. Session terminals, quake shells and resume all pass through it.
- **Same rules.** `from_values` reproduces the old `== "1"` and `== "0"` checks. Non-UTF-8 values still read as unset.
- **No regressions.** XTVERSION is unchanged. No new PTY reply. No file access. `NERGAL_SESSION_ID` routing is unchanged. No new OS seam.

## Findings

### 1. nit: two comments give the wrong reason for the answer-off case

- Where: `src-tauri/src/terminal/kitty_gate.rs:224-225`, `src-tauri/src/pty.rs:811-812`.
- Defect: both comments say the gate would drop what Claude Code sends. That holds only for `NERGAL_DISABLE_KITTY=1`.
- With `NERGAL_KITTY_QUERY=0`, the gate still draws `U=1` images. `answer_queries` gates replies only (`kitty_gate.rs:430`).
- Scenario: a reader trusts the comment and drops `answer_queries` from `forces_claude_images`. The `NERGAL_KITTY_QUERY=0` opt-out then stops working.
- Fix: state the real reason. `NERGAL_KITTY_QUERY=0` is the user's opt-out, so Claude Code must keep `kittyGraphics=no` (D10).

### 2. nit: the holder tests cannot catch a skip-if-present implementation

- Where: `src-tauri/src/pty_claude_images_tests.rs:24`, `:101-104`.
- Defect: the holder builder seeds the variable with `1`. The on-case then proves nothing about overwriting.
- Scenario: `if cmd.get_env(VAR).is_none() { cmd.env(VAR, "1") }` passes all 15 tests.
- With that code, an inherited empty value stays. Claude Code reads it as falsy (`forced: s.CLAUDE_CODE_FORCE_TERMINAL_IMAGES`, CC `337939709`). `kittyGraphics` stays `no`.
- Fix: seed the holder with an empty string or `0`. Assert the result is `1` in the on-case.

### 3. nit: no test covers the call in `spawn_pty`

- Where: `src-tauri/src/pty.rs:866`.
- Defect: the spec scenarios say "when Nergal builds the command for a PTY". The tests exercise only the helper.
- Scenario: a later edit deletes line 866. All tests stay green. Only walk step 5.3 notices.
- Fix: extract the env lines of `spawn_pty` into one helper. Test it for `agent_session` true and false.

### 4. nit: the risk list covers tmux and screen only

- Where: `openspec/changes/kitty-unicode-placeholders/design.md:202`.
- Defect: the variable reaches every descendant of a Nergal PTY, also ones that render elsewhere.
- Scenario: a user runs zellij in Nergal. Claude Code checks only `TMUX` and `STY`, so it sends kitty images. Zellij drops them. Boxes stay blank instead of alt text.
- Other cases: a tmux server started in Nergal and attached from another terminal. A GUI app like `code .` whose terminals inherit the variable.
- Fix: widen the accepted risk to "any multiplexer or terminal started from a Nergal PTY". No code change.

### 5. nit: the gate and the PTY read the switches twice

- Where: `src-tauri/src/pty.rs:866`, `src-tauri/src/terminal/session.rs:222`.
- Defect: `spawn_pty` and `KittyGate::default` each call `from_env`. D10 says "once per spawn", which is inaccurate.
- No failure today. Nothing sets `NERGAL_*` at runtime (only `PATH`, `lib.rs:346`).
- Scenario: a future caller uses `TerminalSession::set_kitty_query_answers(false)` (`session.rs:232`) at runtime. The PTY keeps the variable. The two disagree.
- Fix: compute `KittySwitches` once in `spawn_pty` and pass it to the gate. Or correct the D10 sentence.

## Summary

No important findings. Five nits: two comment errors, two test gaps, one documentation gap, one structural hardening.

VERDICT: PASS
