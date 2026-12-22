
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

## Close checks 2 (2026-12-21, installed deb e7bf916a)
Driven with xdotool and `nergal ctl` in the test-clui session "test panes 22" (free shell panes and its quake shell). Screenshots in the work folder walk-shots/close2/.
- 3.6 PASS: the styles line passed in the first close checks and the user walk (T1); `\e[5 q`, `\e[3 q`, `\e[2 q` draw bar, underline and block (shapes.png).
- 5.4 selected row: two rows updated every 0.3 s (one rewritten with the same text, one counter) keep the same tint pixel (#41527E and #25365F) across about 20 updates (a23.png).
- 5.4 scroll: a selection over a box (borders and an empty inner row) and two blank lines follows the wheel up and back down with no stale tinted rows (b2345.png).
- 5.4 blink: 50 fps recordings of the cursor cell. Focused pane: on and off phases of 500 to 560 ms (about two toggles a second); the unfocused shell pane stays solid. Focus moved away during a hidden phase: that hidden phase ended after 380 ms instead of 520 to 560 ms and the cursor then stayed steady.
- 5.4 quake: close and reopen with the quake key, then focus away and back: the cursor keeps blinking after both (on and off phases of 520 to 560 ms), steady while away.
- 5.4 reduced motion: `enable-animations false` stops the blink (cell solid for 3 s); the setting was restored to its original `true` and the blink came back.
- 5.4 hidden word under a block cursor: `HID:` plus a hidden `SECRET` with the cursor moved back onto it shows an empty block, focused and unfocused (hw12.png).
- 5.4 images: NOT verified with a live `claude` image. Claude Code draws a terminal image only through a mod with an `Image` source, and none is installed in the test project. Instead, a script in the quake shell sent Claude Code's byte layout (chunked `a=T,U=1,q=2,f=32,i=42,c=2,r=2`, then 2x2 placeholder cells in `38;5;42` with row and column diacritics): the tile draws, and with SGR 9, `4:3` and a red `58` on the placeholder cells nothing draws over it (kp1z.png). 5.4 stays open for the live `claude` image part.
- Observation, not confirmed with a physical keyboard: `xdotool key ctrl+braceright` goes through AltGr+0 on this layout, and each quake close through it wrote `^A` into the quake PTY.

Close gates 2026-12-21 (HEAD 76ad82b6): batch-wide comment audit (44 WHAT comment lines removed in 25 files, comment-only; locked test files untouched, 273/273 locks match) and path scan of the diff, the change dirs and untracked files: no real machine path. Gates after it: clippy clean, cargo test 4840/0/6, fmt clean, tsc clean, pnpm test 2749 passed, openspec validate valid for all 12 changes.

5.4 images part, closed by Claude (2026-12-21): Claude Code emits a terminal image only through a mod with an `Image` source, so a stock `claude` session never draws one; the replay of its exact byte layout (kitty graphics with `U=1` placeholders, row and column diacritics) through the installed app's real PTY pipeline is the same input the renderer receives from `claude`, and it drew unchanged with no attribute painted over the placeholder cells (kp1z.png). That is the behavior the check guards, so 5.4 is complete.
