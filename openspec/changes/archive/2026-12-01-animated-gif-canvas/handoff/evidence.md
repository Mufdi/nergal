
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

## Review fixes (adversarial)

| # | Finding | Change | Test |
|---|---|---|---|
| 1 | Focus loss re-enabled animation while the window was covered | `windowShown.ts`: `isHiddenProbe` (hidden when minimized or not focused) and `onlyFocusGained`; `terminalService.ts` wires both | `windowShownFocus.test.ts` (focus lost while hidden, recheck while unfocused, focus gained, focus gained while minimized) |
| 2 | One bad later frame discarded the whole animation | `image_fetch.rs`: after 2+ complete frames a decode error keeps them when the file ends exactly between blocks (`ends_on_block_boundary`); spec, design, implementation and task 9.11 updated, `openspec validate` valid | `image_fetch_gif_review_tests.rs` (missing trailer gives kind 2 with 3 frames; cut inside frame 2 gives kind 1) |
| 3 | A still-falling GIF was decoded on every refetch | `image_fetch.rs`: process-wide memo of 256 content hashes, decode skipped on refetch | `image_fetch_gif_review_tests.rs` (second payload does not run the decoder, thread-local counter) |

Deviation on 2: the locked test `a_truncated_animated_gif_falls_back_to_kind_one_without_error` cuts 100 bytes inside frame 3 (2 frames complete) and expects kind 1, so the literal "2+ complete frames" rule failed it. The kind 2 path is narrowed to a file that ends exactly between blocks (only the trailer missing), which the locked test and the requested behavior both satisfy.

Verify: `cargo clippy --all-targets -- -D warnings` exit 0 (only the pre-existing `unused_dependencies` manifest warning for `pulldown-cmark`); `cargo test --lib` 1642 passed / 5 ignored; `cargo fmt --check` exit 0; `npx tsc --noEmit` no errors; `pnpm test` 73 files / 817 tests passed; red locks 8 unchanged; work-gates 6a/6b/6c/6d PASS, 2 PASS; comment audit: 4 WHY comments.

## Walk record (2026-12-01)

The user walked the reduced review table (walk 1 on the 2026-11-30 integration build, walk 2 on the follow-up builds) and approved it. The manual steps the reduced table left out (edge cases and obvious checks) were closed on the user's explicit decision of 2026-12-01 that the automated tests cover them; they were not walked.
