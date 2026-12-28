## 1. Label and hint

- [ ] 1.1 Test (Red): "Rows without a session carry a label", "The label waits for the session branches", "A failed branch read does not hide the label", "A session that joins while the list shows is read", "A cached owner with a deleted folder loses the branch", "The list reads the branches again after the viewer", "A failed second read keeps the known branch"
- [ ] 1.2 Extract the ownership rule of `src/components/git/PrViewer.tsx` (the computation of `owningSessionId`, `src/components/git/PrViewer.tsx:335-343`) into one ownership function that both use. Move the list out of `PrsChip` into a child component that renders only while the list shows; its hook subscribes to the sessions of the workspace, reads each session id once per mount (a set of ids already read, never an effect that depends on `gitInfoMapAtom`), and knows which reads are still running. The viewer keeps its effects
- [ ] 1.3 `src/components/git/chips/PrsChip.tsx`: the label on the row and the hint in the footer

## 2. Key

- [ ] 2.1 Test (Red): "O in the PR list opens a session", "O in the PR list asks before launch files", "O in the PR list does nothing on an owned branch", "Held or modified O in the PR list", "A successful open from the list shows the pull request", "A failed open from the list keeps the list", "Keys of the list wait behind a dialog"
- [ ] 2.2 Extract `openSessionOnBranch`, `confirmLaunchFiles` and `showPullRequestIn` from `src/components/git/PrViewer.tsx` into a shared hook, with the same busy guard (`prOpenBusyMapAtom`)
- [ ] 2.3 `src/components/git/chips/PrsChip.tsx`: `KeyO` in the list listener, by `event.code`. The listener gets the three guards of the viewer listener (`src/components/git/PrViewer.tsx:780` and `:788`): open dialog, `defaultPrevented`, pending leader
- [ ] 2.4 `docs/patterns.md`: the list key in the two places that name the viewer key (`docs/patterns.md:123` and `:469`). `docs/shortcuts.md` does not list the keys of the PR viewer, so it does not change

## 3. Verification

- [ ] 3.1 `npx tsc --noEmit`, `npx vitest run`, `pnpm build`
- [ ] 3.2 Walk: label, hint and key in the list of a workspace with pull requests, and `O` inside the viewer still works
