## Baseline

main a65b7e9c passed the full check (2057 Rust tests, 1018 vitest, clippy, tsc, rustfmt) on 2026-12-01.

## Red

Full vitest run with the Red tests and stubs: Test Files 10 failed | 91 passed (101); Tests 108 failed | 1051 passed (1159). The 1018 baseline tests all pass; every failure is an assertion in a new file. `npx tsc --noEmit` passes.

| File | Red | Green |
|---|---|---|
| src/lib/paneLayout.test.ts | 36 | 8 |
| src/stores/panes.test.ts | 22 | 3 |
| src/stores/sessionTabs.test.ts | 5 | 0 |
| src/stores/pendingDeletesPanes.test.ts | 4 | 0 |
| src/stores/gitCleanupPanes.test.ts | 3 | 1 |
| src/components/terminal/paneVisibility.test.ts | 2 | 3 |
| src/components/terminal/paneFrameClass.test.ts | 5 | 1 |
| src/stores/panesLayoutRule.test.ts | 7 | 5 |
| src/stores/leaderPanes.test.ts | 3 | 0 |
| src/stores/paneShortcuts.test.ts | 21 | 5 |

## UI brief

Scope: add-feature inside the existing Nergal design system (`docs/design.md`); no new visual language.

- Frame: each pane reuses today's wrapper classes (`rounded-lg border-2 bg-terminal-surface p-2 nergal-panel-focus`), so one pane renders as before. The halo (`border-primary`) shows only on the focused pane while the terminal zone has focus; the pulse setting applies per frame.
- TopBar marker: 2 px inset underline from the same inset-shadow family as the sidebar active marker (`--color-primary` focused, `--color-muted-foreground` other).
- Handles: the existing `ResizableHandle` (8 px). No new primitive, no new copy beyond the toast text fixed in the spec; no emoji, no animation added.
- Platform guidance (Tauri/WebKitGTK): keyboard stays on `event.code`; the new leader entries use arrow codes; focus uses `:focus` semantics already in place. Modern-web-guidance searches skipped: no new dialogs, popovers or forms.

## Build

- `pnpm vitest run`: Test Files 101 passed, Tests 1159 passed (all 10 locked files green; Red counts before: 108 failed).
- `npx tsc --noEmit`: no errors.
- `pnpm build`: built in 9.79s (chunk-size warning is pre-existing).
- `work-gates.sh main session-panes`: 6a PASS, 6b PASS, 6c PASS, 6d PASS, 2 Red locks PASS (10 files unchanged), 5 SKIP.
- Comment audit: added comments are WHY-only (invariants of the write rule, collapse carry, focus resolution at call time, pending-key assignment).
- Rust untouched; cargo gates not rerun.
- `openspec validate session-panes`: valid; 3 length warnings on spec requirements inherited from the approved plan.

## Review fixes

- `pnpm vitest run`: Test Files 105 passed, Tests 1164 passed (14 locked files unchanged).
- `npx tsc --noEmit`: no errors.
- `pnpm build`: built in 8.24s (chunk-size warning is pre-existing).
- `work-gates.sh main session-panes`: 6a PASS, 6b PASS, 6c PASS, 6d PASS, 2 Red locks PASS (14 files unchanged), 5 SKIP.
- Comment audit: the added comments state a WHY (`restorePanes` reopen rule); the `FocusZone` quake note moved with its type.
- `cargo clippy --all-targets -- -D warnings`: Finished, no errors (one pre-existing manifest warning about `pulldown-cmark`).
- `cargo test`: 2055 passed; 0 failed; 5 ignored.
- `openspec validate session-panes`: valid; length warnings on spec requirements inherited from the approved plan.

## Rulings

- 2026-12-02 test-writer (walk 1, W3): locked test `panesToastCopy.test.ts` extended with two copy cases (the no-room description names hiding the right panel when it is open); the original `states the minimum from MIN_PANE_COLS` case is unchanged; sha refreshed in `.red-tests`.
- 2026-12-02 test-writer (walk 2): user decision, the open right panel must not reduce how many panes can open. Capacity is computed from the width the pane row would have with the panel closed (row + panel + handle). Locked test `panesToastCopy.test.ts` reverted to the original single description `Close a pane or widen the window.` for both panel states (the walk-1 hide-the-panel advice no longer adds room); sha refreshed in `.red-tests`.

## Walk 1 Red

Stubs (signature only, current behavior) added so the tests fail on assertions: `src/lib/equalPaneLayout.ts` (naive `setLayout`, as `TerminalManager.tsx:42-45` does today), `src/components/terminal/paneFullscreen.ts`, `src/lib/rightPanelWidth.ts`. `npx tsc --noEmit` clean.

W1 reproduces the walk crash through a fake group that validates like `react-resizable-panels` 4.11 (`U()` throws on a key-count mismatch):

```
AssertionError: expected [Function] to not throw an error but 'Error: Invalid 1 panel layout: 50%, 5…' was thrown
Error: Invalid 1 panel layout: 33.333333333333336%, 33.333333333333336%, 33.333333333333336%
```

Failing: `equalPaneLayout.test.ts` 7, `paneFullscreen.test.ts` 3, `rightPanelWidth.test.ts` 6, `panesToastCopy.test.ts` 1 ("also offers hiding the right panel when it is open"). Not component-rendered: vitest here has no jsdom, so W2 and W1 are tested through pure helpers.


## Walk 1 Build

W1 `equalPaneLayout.ts` applies only when the registered panel set matches (never throws), retried from the Group layout callbacks in `TerminalManager.tsx`. W2 `paneFullscreen.ts` drives `data-pane-fullscreen` on each panel (hidden panels stay mounted, `display: none`; `fit` already skips zero-size hosts) and refits all panes when the modes change. W3 `rightPanelWidth.ts` feeds `PRESET_SIZES`, `Workspace.tsx` and the no-room toast.

```
pnpm test: 123 files, 1316 tests passed
npx tsc --noEmit: clean
pnpm build: built
cargo clippy -- -D warnings: exit 0
cargo test: 2065 passed, 5 ignored
work-gates session-panes: 6a PASS, 6b PASS, 6c PASS, 6d PASS, 2. Red locks PASS (17 locked files unchanged)
```

## Walk 2 Red

Stub (signature only, ignores the panel) added: `paneCapacity` in `src/lib/paneLayout.ts`. Tests: `src/lib/paneCapacity.test.ts` (5, 2 failing), `src/stores/panesToastCopy.test.ts` (1 failing).

```
FAIL src/lib/paneCapacity.test.ts > paneCapacity > counts the open right panel and its handle as pane room
AssertionError: expected 2 to be 3 // Object.is equality
FAIL src/lib/paneCapacity.test.ts > paneCapacity > gives the same capacity with the panel open or closed for the same window
AssertionError: expected 2 to be 4 // Object.is equality
FAIL src/stores/panesToastCopy.test.ts > no-room toast > uses the same copy when the right panel is open
-   "description": "Each pane needs at least 72 columns. Close a pane or widen the window.",
+   "description": "Each pane needs at least 72 columns. Close a pane, hide the right panel, or widen the window.",
```

## Walk 2 Build

- `pnpm test`: 124 files, 1321 tests passed
- `npx tsc --noEmit`: clean
- `pnpm build`: built in 8.81s
- `openspec validate session-panes`: valid (only pre-existing long-requirement warnings)
- work-gates: 5 SKIP, 6a/6b/6c/6d PASS, 2 Red locks PASS (18 locked files unchanged)
