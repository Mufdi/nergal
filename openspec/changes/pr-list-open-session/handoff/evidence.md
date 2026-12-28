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

## Group 3: review fixes (3.1 to 3.3, fix round 1)

- ADV1-1: the list keeps the last branch it saw of each session, so a closed tab does not lose the owner.
- ADV1-2: the cursor is a pull request number, with the last row as fallback when that pull request leaves the list. `Enter`, `O` and `nergal:expand-zen-pr` use it.
- ADV1-3: the list does not render while the full view of a pull request is open, so closing it mounts the list again.
- ADV1-4: the hint `open session` shows only while the keys of the list act.
- ADV1-5: the reason in `src-tauri/src/ctl/coverage.rs` names the list key. No test pins that text. Cargo was not run.

`pnpm vitest run src/components/git`

```
 Test Files  8 passed (8)
      Tests  62 passed (62)
```

`pnpm vitest run`

```
 Test Files  436 passed (436)
      Tests  3485 passed (3485)
```

`npx tsc --noEmit`: no output, no type errors. Locked tests unchanged.

## Gates (work-gates.sh)

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | REQUIRED | risk_tier critical — run the security reviewer and gate 4 (insecure-defaults) |
| 2. Red locks | PASS | 2 locked file(s), 0 edited by a later change |

Walk (tasks 4.1, 4.2): seen in the GUI sandbox with three pull requests of a fake GitHub CLI.
