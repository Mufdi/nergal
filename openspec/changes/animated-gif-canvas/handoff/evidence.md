
## Groups 1-8 (Green)

- Builder (sonnet) implemented the backend kind 2 payload and the frontend seams; locked Red files unchanged (8 hashes match).
- Builder verify: `cargo test` 1641 passed / 5 ignored (31 `image_fetch` tests incl. animated GIF), `pnpm test` 70 files / 806 tests, `npx tsc --noEmit` clean, `cargo clippy --all-targets -D warnings` clean, `cargo fmt --check` clean.
- Orchestrator re-run: locks PASS, gates 6a/6b/6c/6d PASS, `openspec validate` valid, `tsc` clean, `pnpm test` re-run below; comment audit: 6 added comments, all WHY.
- Deviations accepted: `windowShown` built lazily (module-level instance broke 8 store test files under node, no `document`); `orderSelection`/`Selection`/`CellCoord` moved to `imageSelection.ts` and the copy-text path imports them; animated frame cast to `ImageBitmap` at draw; `onDrop` fires only for hashes that reserved budget.
- Open: manual walk 9.6-9.11.
