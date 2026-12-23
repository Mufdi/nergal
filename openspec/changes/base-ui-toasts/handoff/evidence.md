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
