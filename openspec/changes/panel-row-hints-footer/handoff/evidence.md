# Evidence — panel-row-hints-footer (FRI-673)

- iprev opus R1: 13 findings (2 high) applied before Red (handoff/iprev-r1-review.md).
- Red (sonnet test-writer): panelRowClasses.test.ts, panelHints.test.ts; after review: panelHintsReview.test.ts (guard on panel sources via `?raw`, vault `O`, vault toggle key, aria label).
- Builder (sonnet): `pnpm test` 154 files / 1629 tests passed; `npx tsc --noEmit` clean after the test-writer replaced node:fs with `?raw` imports.
- Review (frontend, sonnet): 2 Important (VaultIssueRow kept the keyboard-cursor variant; vault rows answer only T/O) + 9 nits; all fixed except nit 9 (initial `hidden` band, not a bug).
- work-gates.sh main panel-row-hints-footer: all PASS (Red locks 3/3 unchanged).
- Walk pending (tasks 3.3, 3.4).
