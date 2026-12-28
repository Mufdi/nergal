## 1. Label and hint

- [x] 1.1 Test (Red): "Rows without a session carry a label", "The label waits for the session branches", "A failed branch read does not hide the label", "A session that joins while the list shows is read", "A cached owner with a deleted folder loses the branch", "The list reads the branches again after the viewer", "The list reads the branches again after a workspace switch", "The cursor survives a visit to the viewer", "A failed second read keeps the known branch"
- [x] 1.2 Extract the ownership rule of `src/components/git/PrViewer.tsx` (the computation of `owningSessionId`, `src/components/git/PrViewer.tsx:335-343`) into one ownership function that both use. Move the list out of `PrsChip` into a child component that renders only while the list shows, with `workspaceId` as its key, because neither `GitPanel` nor `PrsChip` remounts on a workspace switch (`src/components/layout/RightPanel.tsx:574`, `src/components/git/GitPanel.tsx:526`). The `cursor` state stays in `PrsChip` (`src/components/git/chips/PrsChip.tsx:64`), so it survives the viewer and the `nergal:expand-zen-pr` fallback keeps working. The hook of the list subscribes to the sessions of the workspace, reads each session id once per mount (a set of ids already read, never an effect that depends on `gitInfoMapAtom`), and knows which reads are still running. The viewer keeps its effects
- [x] 1.3 `src/components/git/chips/PrsChip.tsx`: the label on the row and the hint in the footer

## 2. Key

- [x] 2.1 Test (Red): "O in the PR list opens a session", "O in the PR list asks before launch files", "O in the PR list does nothing on an owned branch", "Held or modified O in the PR list", "A successful open from the list shows the pull request", "A failed open from the list keeps the list", "Keys of the list wait behind a dialog"
- [x] 2.2 Extract `openSessionOnBranch`, `confirmLaunchFiles` and `showPullRequestIn` from `src/components/git/PrViewer.tsx` into a shared hook, with the same busy guard (`prOpenBusyMapAtom`)
- [x] 2.3 `src/components/git/chips/PrsChip.tsx`: `KeyO` in the list listener, by `event.code`. The listener gets the three guards of the viewer listener (`src/components/git/PrViewer.tsx:780` and `:788`): open dialog, `defaultPrevented`, pending leader
- [x] 2.4 `docs/patterns.md`: the list key in the two places that name the viewer key (`docs/patterns.md:123` and `:469`). `docs/shortcuts.md` does not list the keys of the PR viewer, so it does not change

## 3. Review fixes

- [x] 3.1 Test (Red): "The list reads the branches again after the full view", "Closing the tab of the owner keeps the ownership", "The cursor follows its pull request when the order changes"
- [x] 3.2 `src/components/git/chips/PrsChip.tsx`: the list unmounts while the full view of a pull request covers it, keeps the last branch it saw of each session, and the cursor is a pull request number
- [x] 3.3 `src/components/git/chips/PrsChip.tsx`: the hint `open session` shows only while the keys of the list act. `src-tauri/src/ctl/coverage.rs:441`: the reason names the PR list too

## 4. Verification

- [ ] 4.1 `npx tsc --noEmit`, `npx vitest run`, `pnpm build`
- [ ] 4.2 Walk: label, hint and key in the list of a workspace with pull requests, and `O` inside the viewer still works
