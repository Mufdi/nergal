## UI brief

Scope: add-feature on an existing design system (docs/design.md read: 3.7 tooltips, 3.10 status dots). Style follows the app: a 11px legend on the pane border using the existing `SessionIndicator` (xs) and primary/muted tokens, no new colors, no new motion beyond the 200ms color transition. Tooltip: delay-0 render-prop span trigger (3.7), `z-[70]` positioner to clear the fullscreen container. UX laws in play: consistent styling (same dot and name as the TopBar tab), feedback under 400ms (instant tooltip). Primitive map: name = Tooltip + render-prop span; no new controls. Platform guidance skipped (no non-trivial web capability).

## Build

Files: src/lib/paneLabel.ts, src/components/terminal/paneFrameClass.ts (paneShowsAccent, paneFrameDrawn, pt-4), src/components/terminal/TerminalPane.tsx (wrapper + label), src/components/ui/tooltip.tsx (positionerClassName), src/styles/globals.css (unlayered glow rule), docs/design.md (3.10 pane legend), tasks.md.

Gates:
- `pnpm --dir <wt> exec tsc --noEmit`: exit 0, no output.
- `pnpm --dir <wt> test`: Test Files 126 passed (126), Tests 1354 passed (1354).
- Locked tests unchanged: hashes of paneLabel.test.ts and paneFrameClass.test.ts match handoff/.red-tests.
- Rust untouched: task 4.1 not run (left open).
- Comment audit: no comments added in code; no machine paths in added lines.

Deviation: the inner terminal host div bodies keep their old indentation inside the new frame div (not reformatted, to keep the diff small).

## Orchestrator gates (2026-12-02)

work-gates.sh 1836a7be: 5 SKIP, 6a/6b/6c/6d PASS, 2 Red locks PASS (2 files). Orchestrator re-indented the host block inside the new frame div (Builder deviation removed); tsc clean after it.

## Review fixes
- Glow top rule scoped to [data-pane-label][data-accent]; tooltip opens only when truncated (onOpenChange cancel on scrollWidth <= clientWidth); paneLabel text "" when hidden; session guard removed (dot only with session); tooltip.tsx indentation fixed.
- pnpm exec tsc --noEmit: clean
- pnpm test: 126 files, 1354 tests passed

## Review fixes (adversarial walk-fix review)

Gates run in the batch worktree after the fixes:
- tsc --noEmit: clean
- pnpm test: Test Files 143 passed (143), Tests 1543 passed (1543)
- cargo clippy --all-targets -- -D warnings: Finished, no warnings from code (one pre-existing manifest warning, unused dependency pulldown-cmark)
- cargo test: test result ok. 2210 passed; 0 failed; 5 ignored (plus 3 single-test binaries ok)
- rustfmt --check on touched .rs files: clean
- lock check over every .red-tests of session-name-at-launch, pane-session-label, codex-plan-tasks: no mismatch
