# Evidence: base-ui-toasts

## Baseline

Branch head before the change: tsc clean, vitest 2987/2987, cargo 5045 passed, 6 ignored.

## Red (2026-12-22)

- Test-writer core: 41 tests (region, facade, key guard, no-focus-ring, F6 pass-through, Codex notice). Proved satisfiable against a throwaway reference implementation, 41/41; breaking the settle step, the propagation stop, the mousedown prevention or the keyboard pause fails the matching tests.
- Test-writer undo: 13 new tests plus the migrated autosave tests.
- Builder M: 47 test files moved from the library mock to `src/test/fakeToast.ts`, no assertion removed.
- `src/test/fakeToast.ts` and `recordToast` in `src/stores/notifications.ts` were written by the orchestrator as the shared seam.
- Full suite: 81 failed, 2952 passed, all failures on missing behaviour. tsc exit 0.

## Contract the tests assume

- `Toaster` calls `setToasterReady(true)` from its own effect; a child effect runs before the provider subscribes and loses queued toasts.
- The toast root names its title and description through `aria-labelledby` and `aria-describedby`.
- Buttons are `<button>` inside `[data-toast-id]`; close has `aria-label="Close notification"`.
- Region side: a `left-*` or `right-*` class on `[data-toast-region]` or an ancestor.
- The guard reaches the terminal through `terminalService.hasActiveTerminal()` and `focusActive()`; the pass-through reads `hasToasts()` from the facade.
- `CountdownLabel` derives the spoken sentence once, at mount.

## Build (2026-12-22, commit 67f0918e)

| Check | Result |
|---|---|
| `tsc --noEmit` | exit 0 |
| `vitest run` | 347 files, 3033 passed, 0 failed |
| `vite build` | exit 0 |
| scenario-trace | 54/54 |
| 2. Red locks | PASS, 62 locked files |
| 5. Deps | WARN, manifest changed: only `sileo` and `motion` leave |
| 6a / 6b / 6c / 6d | PASS |
| B5 security reviewer | REQUIRED (critical) |

Deviation: the facade does not import the guard. The guard registers through `bindToastFocus`, which avoids an import cycle with the terminal and the stores.

To check in review and walk: the test harness turns off library animations, so the exit phase is not covered by tests (same id raised while the old toast is leaving, focus during the exit). The library's swipe to dismiss is on by default.

## Review round 1 (2026-12-22)

- Adversarial: FAIL, 3 Important and 5 nits. Fixed: Undo of a closed tab after its session is deleted, F6 during the exit animation, dismissal by a drag, the stale list after `Copy text`, F6 with the command palette open, two docs. The worktree request card over the toasts existed before and is out of scope (noted on FRI-715).
- Security: FAIL, 1 Important and 1 nit, gate 4 PASS. Fixed: one toast per pinned note and session, description height limit.
- Ruling: the first version of `pinnedNoteToasts.test.ts` expected note names with `.md`; the app always showed them without it, so the test was corrected and locked again.
- The F6 check does not use the shared overlay marker, because the quake terminal, the fullscreen terminal and floating panels carry it too.

## Verify round (2026-12-22)

- PASS, 5 nits. Fixed: the merge cleanup ends a pending close and destroys the terminal (before, the terminal of an open tab was never destroyed on that path); swipe comment; docs separator. Accepted: Undo of a delete keeps the terminal of a closed session alive (lossless by spec); a long description does not scroll by keyboard (the full text is in the history).
- Ruling: `gitCleanupPanes.test.ts` got a mock of the terminal service, because the cleanup now calls it. No assertion changed.

## Walk and frontend review (2026-12-22)

- Walk on an isolated profile: 44 PASS, 1 FAIL accepted, 3 BLOCKED (zen PR view, desktop notification, single instance and link: checked on the installed build), 3 N/A. The accepted one: a press on a toast under an open dialog lands on the dialog backdrop and closes the dialog. The layering is the same as before the change (plan, "Region rendered in place"); noted on FRI-715.
- Frontend review: FAIL, 3 Important and 3 nits. Fixed: contrast of the description and close button, keyboard scroll of a long description, `Error: ` for assistive technology, 24 px close target. Accepted: two color tokens of single themes.

## Re-check of the final build (2026-12-22, commit db8d79a9)

- PASS: contrast of the description 8.1:1 in v1-dark and about 7.8:1 in the light theme, keyboard scroll of a long description, one Undo after close and delete, F6 and focus return, start and quit.
- A second launch does not bring the first window to the front. Same result with the installed build from before this change (A/B with the same script): the window manager's focus-stealing prevention, already documented in the code. Not a regression.

## Check of the installed build (2026-12-22, same binary as the final build)

| Item | Result | Seen |
|---|---|---|
| Reduced motion (11.3), isolated profile | PASS | with GTK animations off the toast enters and leaves in one frame; control with animations on: about 10 frames in and 8 out |
| F6 in the zen PR view (11.4) | PASS | ring on the toast, F6 again gives the focus back, the view stays open |
| F6, Tab, Tab, then Enter or Space with the Linear panel active (11.4) | PASS | View ran, the panel did not act |
| Escape on a toast with the floating issue detail open (11.4) | PASS | the first Escape leaves the toast, the second closes the detail |
| Ship, rename branch, Linear send and Linear close out dialogs (11.7) | PASS | open, Escape closes without action, focus back |
| Linear duplicate picker (11.7) | PASS | rendered in a temporary test, because opening it in the app needs a real state change: Escape closes without a call and returns the focus, arrow and Enter pick the candidate |
| Desktop notification, isolated profile | PASS | terminal notification from the quake shell reached the desktop bus |
| `nergal://` link and single instance | PASS | the running window received the link and showed its toast; one process |
