
## Build

Commands run in the worktree (tails of real output):

- `cargo clippy --all-targets -- -D warnings` (src-tauri): `Finished dev profile`; only the pre-existing manifest warning `unused dependency pulldown-cmark`, no code warnings.
- `cargo test` (src-tauri): `test result: ok. 2480 passed; 0 failed; 5 ignored` (baseline 2471 plus the new Red tests), then 1, 1, 1 and 0 passed in the other binaries.
- `rtk proxy cargo fmt --check` (src-tauri): no output, exit 0.
- `pnpm exec tsc --noEmit`: `TypeScript: No errors found`.
- `pnpm test`: `Test Files 175 passed (175)`, `Tests 1826 passed (1826)` (baseline 172 files / 1790 tests).

Deviations from the plan:
- Rust: placeholder cells guard every decoration with an `is_placeholder` flag, and `underline` is also false there (as in D2).
- `cursorPlan` returns `drawGlyph: false` for underline and bar shapes (only a block draws the inverted glyph).
- `reconcileBlink` is called from `showTerminal`'s two tails (existing-entry rAF and the spawn tail), which cover `showInPane`, `showShellInPane` and `showShell`, plus `sendFocus`, `focusCanvas`, `hideEntry` (so `hideAll` too), `setRegionVisible`, the end of `applyUpdate` and the window `focus`/`blur` listeners; no per-function calls were added to the three wrappers.
- `paintOverlays` currently holds only the selection overlay; `paintSelection` is no longer imported by `terminalService.ts`.

## Gates (orchestrator, base 91db0cf7)
- work-gates.sh: 5 Deps SKIP, 6a PASS, 6b PASS, 6c PASS (gitleaks clean), 6d PASS, 2 Red locks PASS (5 files). B5 security REQUIRED by path match on terminal/session.rs (terminal session, not auth): covered by one security review over the whole FRI-678 batch diff (links opener, OSC 52, path resolver are the real boundaries).
- Builder ran: clippy clean, cargo test 2480 passed / 5 ignored, fmt clean, tsc clean, vitest 175 files / 1826 tests passed.
