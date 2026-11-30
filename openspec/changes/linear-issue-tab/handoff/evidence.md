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
