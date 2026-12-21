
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

## Review fixes
- Important (cursor thickness): new `src/components/terminal/cursorPlanSizes.test.ts` (18 x 40, 8 x 20, 4 x 6). Red before the fix: 2 failed (18 x 40 and 4 x 6; 8 x 20 passed by coincidence). `cursorPlan` now uses `max(1, floor(cellHeight / 8))` for the underline and `max(1, floor(cellWidth / 6))` for the bar; green after.
- Nit 3: the blink predicate moved to a pure `blinkAllowed` in `cursorBlink.ts` (same four conditions, `blinkShouldRun` delegates to it); `blinkAllowed.test.ts` has one case per condition, so deleting any clause fails its row.
- Nit 2: dead `paintSelection` and its test removed from `imageSelection.ts`/`imageSelection.test.ts`; the `selectionVisible` comment now names `paintSelectionRows`; `selectionRowExtent` is the only extent calculation left.
- Nit 4: the curly stroke in `paintRow` is wrapped in `ctx.save()`, a clip to the cell rect, `ctx.restore()`.
- Nit 5: `src-tauri/src/terminal/types.rs` doc comment no longer promises bitflags (D1 chose separate fields).
- Nit 1: tasks 1.1, 1.4, 2.1, 2.3, 2.5, 2.7 marked `[x]` after confirming the tests exist (session.rs, differ.rs, session_placeholder_tests.rs, textDecorations/cursorBlink/repaintRows/entryLifecycle tests).
- Verification: tsc clean; vitest src/components/terminal 194 files / 2021 tests passed.

## Revision 1: glyph cache clip (FRI-710, 2026-12-21)
- User ruling in the walk of 2026-12-21: the dot or hook under some letters is a regression of the batch; mechanism in design Revision 1.
- 4.1 Red: `src/components/terminal/fontAtlasRasterize.test.ts` ("Normal glyph stays in its slot", "Scaled and wide glyphs stay in their slots"), recording 2D context; both fail by assertion before the fix (the normal and the wide `fillText` ran with no clip). New file because `fontAtlas.test.ts` is locked by terminal-links. Locked here.
- 4.2 Green: `FontAtlas.rasterize` wraps every path in one save, rect, clip and restore around the slot box. Checks: tsc clean; vitest 314 files / 2749 tests passed (before the file move; 4 fontAtlas tests pass after it); `cargo clippy --all-targets -D warnings` clean (only the known `pulldown-cmark` unused-dependency notice); `cargo test` 4837 passed / 0 failed / 6 ignored; `rtk proxy cargo fmt --check` clean.
- 4.3 PASS on the installed deb of e7bf916a (2026-12-21 18:35): the old instance was stuck and was killed at the user's request; restarted from `/usr/bin/nergal`. Zoomed crops of the restored sessions: Claude Code dim lines ("Called nergal 4 times", "Called nergal 3 times, ran 1 shell command") and the Codex pane (`sesión`, `completó`, `neón`, `Verifiqué`, `volvió`, `borró`, `diálogos`) show no dot or hook under any letter.
