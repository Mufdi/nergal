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
