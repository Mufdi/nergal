## Red

Files:
- src/stores/linearIssueTab.test.ts (openLinearIssueTabAction, LINEAR_ACTION_LABELS.openAsTab)
- src/stores/linearTabVerb.test.ts (resolveLinearTabVerb)

Stubs added so tsc passes: `openLinearIssueTabAction` (no-op) and `openAsTab` label in src/stores/linear.ts, `resolveLinearTabVerb` (returns null) in src/stores/linearTabVerb.ts.

Failing (12, all by assertion), pre-existing tests all pass:
- linearIssueTab: opens a linear-issue tab with id/type/data; reopening reactivates; several issues coexist; label identifier+title; label title alone; label "Issue"; no session shows a toast
- linearTabVerb: T on a panel row; panel row wins over detail; panel with no row falls back to detail; inside the detail converts; inside the modal falls back to selected row

pnpm test tail:

     Test Files  2 failed | 64 passed (66)
          Tests  12 failed | 786 passed (798)

## Green

Implemented: `openLinearIssueTabAction` (store), `resolveLinearTabVerb`, `LinearIssueTab` rendered from `RightPanel.tsx`, `data-linear-nav-root` on the placeholder and tab branches of `LinearIssueBody`, "Open as tab (T)" toolbar action and `KeyT` handling in `LinearTaskDetail`, docs/patterns.md section 1.5 and 13.

- `npx tsc --noEmit`: clean (no output).
- `pnpm test`: Test Files 66 passed (66), Tests 798 passed (798); the 12 Red tests pass.
- Red locks: both `.red-tests` hashes unchanged (work-gates gate 2 PASS).
- work-gates: 6a, 6b, 6c, 6d PASS; 5 SKIP.
- `openspec validate linear-issue-tab`: valid.
- Comment audit: only WHY comments remain (suppress-flag ordering, panel-zone focus, resolver dual-zone rationale, nav-root focus on zone return).
- Deviation: `convertToTab` is a `useCallback` (deps `openIssueTab`, `activeSessionId`, `setFocusZone`, `setIssueId`) shared by the key listener and the toolbar, so the effect depends on a stable callback instead of declaring it inline. No eslint-disable added.
- Manual walk tasks 2.1 and 5.5.x remain open.

## Review fixes

| Finding | Change | Test or walk step |
|---|---|---|
| A1 modal Ctrl+arrows step both histories | `LinearTaskDetail.tsx` listener ignores targets inside `[data-focus-zone='panel']` | walk 6.5.8 |
| A2 controller steals focus on mount | `autoFocus` option in `useLinearIssueController` (default true), tab passes `false`; picker-close refocus kept | walk 6.5.9 |
| A3 focus left on the card for an already-active tab | tab focus effect also depends on `tabOpenedSignalAtom`; `RightPanel.tsx` focuses the card only when focus is not already inside the panel | walk 6.5.10 |
| A4 label "Issue" for stale sub-issues | `openLinearIssueTabAction(issueId, snapshot?)`, modal passes `c.issue`; mirror wins | `src/stores/linearIssueTabLabel.test.ts` (3 tests), walk 6.5.12 |
| F1/A5 unstable `stepHistory` | `useCallback` in the controller over `setIssueIdRef` | covered by tsc and walk 6.5.5 |
| F2 row action | `RowAction` "Open as tab (T)" in `LinearPanel.tsx`; spec scenario, design Revision 3, implementation, tasks updated | walk 6.5.11 |
| F3 `C` binding | verified: modal key and toolbar `handleCloseOut` require only an active session, tab matches; no code change | none |
| F4 verbs listener | state in a `live` ref, listener installed once per tab | covered by tsc, walk 6.5.5 |
| F8 docs | `docs/patterns.md` §1.5 line wrapped under 100 columns, §13 sentence split | none |

Verify tails:
- `npx tsc --noEmit`: clean (no output).
- `pnpm test`: Test Files 67 passed (67), Tests 801 passed (801).
- `openspec validate linear-issue-tab`: Change 'linear-issue-tab' is valid.
- work-gates: 5 SKIP; 6a, 6b, 6c, 6d PASS; 2 Red locks PASS (2 locked files unchanged).
- Comment audit: the 6 added comments are WHY only (focus-signal ordering, history ownership, picker-close restore, snapshot fallback).

Walk findings (T from the list, tab width):
- `LinearTaskDetail.tsx` verb listener accepts targets in the linear zone or in the panel zone when a list row is selected; passes real `inLinearZone`/`inPanelZone` to `resolveLinearTabVerb`. Verbs typed inside an issue tab find no selected row (list unmounted) and stay inert.
- `LinearTaskView.tsx` tab branch drops the card border/background/padding so properties align with the ClickUp tab column.
- `src/nodeFs.d.ts` types `node:fs` for the locked source-pinning test (no @types/node in the project).
- `npx tsc --noEmit`: clean. `pnpm test`: 68 files, 803 tests passed. Locked test hash 2e35192425d53e690e1c4ff13ba8ec7f694adea9 unchanged.
- FRI-605 linearVerbZone: `pnpm vitest run src/stores/linearVerbZone.test.ts src/stores/linearTabVerb.test.ts` -> 2 files, 27 tests passed; `pnpm test` -> 68 files, 809 tests passed; `npx tsc --noEmit` -> clean. Locked hash f9de779bfbb2a3314d2cec03dfb6a233c5dcadd3 unchanged.

## Walk record (2026-12-01)

The user walked the reduced review table (walk 1 on the 2026-11-30 integration build, walk 2 on the follow-up builds) and approved it. The manual steps the reduced table left out (edge cases and obvious checks) were closed on the user's explicit decision of 2026-12-01 that the automated tests cover them; they were not walked.
