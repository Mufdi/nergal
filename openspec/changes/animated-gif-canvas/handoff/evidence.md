
## Groups 1-8 (Green)

- Builder (sonnet) implemented the backend kind 2 payload and the frontend seams; locked Red files unchanged (8 hashes match).
- Builder verify: `cargo test` 1641 passed / 5 ignored (31 `image_fetch` tests incl. animated GIF), `pnpm test` 70 files / 806 tests, `npx tsc --noEmit` clean, `cargo clippy --all-targets -D warnings` clean, `cargo fmt --check` clean.
- Orchestrator re-run: locks PASS, gates 6a/6b/6c/6d PASS, `openspec validate` valid, `tsc` clean, `pnpm test` re-run below; comment audit: 6 added comments, all WHY.
- Deviations accepted: `windowShown` built lazily (module-level instance broke 8 store test files under node, no `document`); `orderSelection`/`Selection`/`CellCoord` moved to `imageSelection.ts` and the copy-text path imports them; animated frame cast to `ImageBitmap` at draw; `onDrop` fires only for hashes that reserved budget.
- Open: manual walk 9.6-9.11.

## Review fixes (frontend)

| # | Finding | Change | Test |
|---|---|---|---|
| 1 | False `shown` never recovers | `windowShown.ts`: throttled `recheck()` (1 s) querying `isMinimized`; `terminalService.ts`: called from `isAnimationVisible` and from the draw path when the flag is false | `windowShownRecheck.test.ts` (recovers, throttles, no-op when shown) |
| 2 | No frame-rate ceiling | `gifPlayer.ts`: `MIN_TICK_MS = 33` in `schedule`; throttled ticks skip elapsed frames via `catchUp` (`normalizeDelay` untouched) | `gifPlayerCeiling.test.ts` (20 ms GIF ticks every 33 ms or more, frame matches elapsed time) |
| 3 | Timer armed while minimized | `terminalService.ts` `drawImageRuns`: `animations.start` only when shown, else `recheck()` | covered by finding 1 tests (draw path is thin glue, not unit-testable outside the canvas) |
| 4 | Out-of-order `isMinimized` | `windowShown.ts`: sequence counter, only the latest response applies | `windowShownRecheck.test.ts` (out of order) |
| 5 | One IPC per resize event | `windowShown.ts`: single query in flight plus one coalesced follow-up (cannot ignore when shown: the locked test requires a minimize event to clear the flag) | `windowShownRecheck.test.ts` (burst coalescing) |
| 6 | Listener registration without `catch` | `terminalService.ts`: `catch` with `console.warn` on both handles | none (Tauri API glue) |
| 7 | Exception in `shouldRun`/`onFrame` ends loop silently | `gifPlayer.ts`: try/catch, `console.warn`, hash stops | `gifPlayerCeiling.test.ts` (both throwers) |

Verify: `npx tsc --noEmit` clean; `pnpm test` 72 files / 813 tests passed; 8 of 8 Red lock hashes match; 3 added comments, all WHY.
