# Evidence

## Baseline

FRI-639 merged branch, 2026-12-01: vitest 1164 green, tsc clean, build green, clippy clean, cargo test 2055 green.

## Red

Test files (no existing test file edited; the cases live in new files):

| Task | File | Tests | Red | Green |
|---|---|---|---|---|
| 1.1, 5.1 | `src/lib/sessionOpenIntent.test.ts` | 17 | 10 | 7 |
| 2.1, 4.1, 6.1, 7.1 | `src/stores/sessionPlacement.test.ts` | 10 | 8 | 2 |

Full run: 1191 tests, 18 failed (all assertions on missing behavior against neutral stubs), 1173 passed. `tsc --noEmit` clean.
The 9 green new tests pass against the stubs by construction (neutral values equal the expected ones: plain placement, fullscreen owner, no-op move on a session in no pane or on the only pane).
Walk-only: menu focus order, DOM wiring, modal keys, TopBar trigger (tasks 9.3 to 9.6, 9.8).
