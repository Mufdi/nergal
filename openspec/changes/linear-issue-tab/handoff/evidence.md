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
