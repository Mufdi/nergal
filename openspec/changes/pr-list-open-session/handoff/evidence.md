# Evidence (Green step, FRI-794)

## Group 1: ownership, list component, label and hint (1.2, 1.3)

- `owningSession` in `src/components/git/prBranchSession.ts`, used by `src/components/git/PrViewer.tsx` and by `PrList`.
- `PrList` and `useSessionBranches` in `src/components/git/chips/PrsChip.tsx`, keyed by `workspaceId`; `cursor` stays in `PrsChip`.

## Group 2: key and shared open action (2.2, 2.3, 2.4)

- `usePrBranchOpen` in `src/components/git/prBranchSession.ts`; `confirmLaunchFiles` and `launchFilesBody` moved there unchanged, with no copy left in the viewer.
- `KeyO` in the list listener, with the dialog, `defaultPrevented` and pending leader guards.
- `docs/patterns.md`: the list key in both places.

## Commands (both groups)

`pnpm vitest run src/components/git`

```
 Test Files  7 passed (7)
      Tests  59 passed (59)
```

`pnpm vitest run && npx tsc --noEmit && echo TSC-OK && pnpm build` (rc=0)

```
 Test Files  435 passed (435)
      Tests  3482 passed (3482)
TSC-OK
✓ built in 3.35s
```

After the last edit (one comment in `PrsChip.tsx`), `npx tsc --noEmit` and `pnpm vitest run src/components/git` ran again: no type errors, 59 passed.

Locked test unchanged: `git hash-object src/components/git/prListOpenSession.test.tsx` matches `handoff/.red-tests` (`58481e05`).

## Deviations from the plan

- The ownership function and the open hook share one module, `prBranchSession.ts`. `openSessionOnBranch`, `setOpening` and `showPullRequestIn` now take `workspaceId` and `prNumber` as arguments instead of reading the viewer props.
- The list knows which reads finished (`settled`) instead of which are running, so a session without a known branch holds the labels back from the first frame, before its read starts.
- The empty state ("No PRs yet") stays in `PrsChip`: with no rows, the list component does not mount and reads no branch.
