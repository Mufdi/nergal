# Builder evidence (groups 1-7)

## Gates
- `pnpm exec tsc --noEmit`: No errors found.
- `pnpm test`: Test Files 130 passed (130), Tests 1413 passed (1413).
- Locked red tests (the 9 files in handoff/.red-tests), run alone: PASS (106) FAIL (0). No locked test file was edited (git diff HEAD lists none).
- Rust: no Rust file changed, so clippy/cargo test were not run (task 9.1 left open).
- Comment audit (`git diff -U0 HEAD -- src | grep -nE '^\+\s*(#|//|/\*|\*)'`): 3 WHY comments kept (remember(), isOpenShellPaneKey, open-shell-pane registry entry). Path audit over the diff: no matches.

## Deviations
- `src/stores/shellDisposal.ts` (new) holds `setShellDisposer`/`disposeShells`; `shellPanes.ts` re-exports them and owns the `shell:exited` listener. Reason: `panes.ts` importing `shellPanes.ts` (listener + shortcuts + terminalService) made 12 existing store tests fail (`listen` not in their tauri mock, shortcuts pulled in via the cycle). `TerminalManager` imports from `shellPanes`, so the listener loads in the app.
- `focusPaneBySessionAction` kept as an alias of `focusPaneByKeyAction` (panes.test.ts imports it).
- `remember()` only writes `lastSessionPaneId` when the layout holds a shell pane, so shell-less layouts stay identical to the pre-change model.
- Added `sessionPaneCountAtom` in workspace.ts for Workspace.tsx and git.ts.

## UI brief
- Surface: a center-area pane hosting a plain shell; it reuses the existing canvas terminal entry and `paneFrameClass` (focus ring, pulse, multi-pane frame), so no new visual tokens, colors or components.
- States: spawning (host empty until the PTY attaches), running, closed (pane removed). A spawn failure keeps the pane and shows the standard "Could not start the terminal" toast. The Session empty state and the "Waiting to resume" overlay are suppressed for shell panes.
- Keyboard: Alt+} opens (real Alt only), Alt+Left/Right walk through it, leader u / leader w / Ctrl+W (terminal zone only) close it. No focus trap added; refocus after close goes through `terminalService.focusActive()`.
- Out of scope here: pane label (group 8, FRI-643). Visual check lives in the open walk tasks 9.5-9.14.

## Orchestrator gates, groups 1-7 (2026-12-02)

work-gates.sh 1836a7be: 6a-6d PASS, Red locks PASS (9 files). Comment audit: 3 WHY comments kept. Group 8 (label) pending FRI-643 integration.

## Review fixes

- Important: `Ctrl+W` closing a focused shell pane is mode-independent. `shouldYieldToAgent` takes `closesShellPane`; the dispatcher sets it for `close-tab` with a shell pane focused in the terminal zone. New test file `src/lib/shellPaneCloseYield.test.ts` (2 tests), new spec scenario for ownership agent, rule stated in `docs/patterns.md` (§1.8 shell pane entry) and design D9.
- Nit: `panes.test.ts` is not in handoff/.red-tests, so it was migrated to `focusPaneByKeyAction` and the `focusPaneBySessionAction` alias was deleted.
- Nit: doc drift about `shellDisposal.ts` fixed in design D6, tasks 4.2/4.3a and proposal Impact.
- Nit: the `Alt+Shift+BracketRight` fallback is kept and documented in design Risks.
- Nit: the "Shell pane" row moved out of the layer table into `docs/patterns.md` §1.8 as a deliberate direct-Alt exception.
- Nit: walk step 9.15 added (close during spawn leaves no PTY).
- Gates: `tsc --noEmit` clean; `pnpm test` 131 files, 1415 tests passed; `openspec validate free-shell-pane` valid (2 pre-existing length warnings).

## Group 8 (shell label)

- `src/lib/paneLabelText.ts`: `paneLabelText(pane, sessionName)` returns `Shell` when `pane.shellId` is set, else the session name (null for an empty pane). `TerminalPane.tsx` passes it as `text` to `paneLabel`; frame and accent logic untouched.
- No dot on a shell pane: the dot renders under `{session && <SessionIndicator .../>}` and a shell pane has `sessionId` null, so `session` is null. Verified in code.
- `pnpm exec tsc --noEmit`: clean. `pnpm test`: 139 files, 1509 tests passed (locked `paneLabelText.test.ts` included, untouched).
- 8.2 marked done. 8.1 stays open (screenshot check in the walk).
