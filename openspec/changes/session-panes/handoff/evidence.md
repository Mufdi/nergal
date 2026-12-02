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
