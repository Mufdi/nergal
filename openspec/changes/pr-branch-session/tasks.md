## 1. Fetch and worktree

- [ ] 1.1 Test (Red): "A branch that exists only on the remote is fetched", "A branch outside the Nergal prefix gets a numbered folder"
- [ ] 1.2 Add the worktree function with a folder name (plan step 1)
- [ ] 1.3 Add `remote_branch.rs` with the bounded fetch and branch creation with upstream (plan step 2)
- [ ] 1.4 Add `pr_branch.rs` with `open_pr_branch_session`, register it and add its coverage row (plan step 4)

## 2. Existing local branch

- [ ] 2.1 Test (Red): "A local branch behind the remote is fast-forwarded", "A local branch ahead of the remote is kept", "A diverged local branch is refused"
- [ ] 2.2 Add fast-forward, keep and refuse; set a missing upstream

## 3. Checks before the first write

- [ ] 3.1 Test (Red): "A branch in a rebase is refused", "An occupied folder is refused"
- [ ] 3.2 Run the pre-write checks under the repository lock (plan step 4)

## 4. Undo

- [ ] 4.1 Test (Red): "A branch that cannot be marked to be kept is not opened", "A failure after the first change is undone"
- [ ] 4.2 Write the mark first and undo with expected old values; name what an undo leaves (plan step 4)

## 5. Pull request data

- [ ] 5.1 Test (Red): "A pull request from a fork is refused", "A hostile branch name never reaches git", "A branch of another repository is refused"
- [ ] 5.2 Read `headRefName`, `headRefOid`, `isCrossRepository` and `state`; refuse forks and invalid names; check the head commit after the fetch

## 6. Network failures

- [ ] 6.1 Test (Red): "A read of the pull request that does not answer is stopped", "A merged pull request whose branch is gone is refused", "A fetch that does not answer is stopped"
- [ ] 6.2 Add the `gh` and fetch messages, with 30 s and 60 s limits

## 7. Checked-out branch

- [ ] 7.1 Test (Red): "The session that has the branch checked out is opened", "A session on the main checkout is opened", "A checkout with no session is explained"
- [ ] 7.2 Add the locate function and run it before the fetch and again under the lock (plan step 4)

## 8. Deleted and locked folders

- [ ] 8.1 Test (Red): "A locked worktree without its folder still counts", "A deleted worktree with no session is replaced", "A session whose folder is gone is named"
- [ ] 8.2 Skip unlocked registrations without folder, clear them before the add, and refuse for a session without folder

## 9. Owners and concurrency

- [ ] 9.1 Test (Red): "A session that left its branch is named", "Two open requests make one session"
- [ ] 9.2 Add the recorded-owner message and the lock per repository and branch

## 10. Kept branches

- [ ] 10.1 Test (Red): "Deleting the session keeps the branch", "Cleanup after a merge keeps the branch", "Deleting the workspace keeps the branch"
- [ ] 10.2 Add the guard (plan step 3); make the branch step of workspace delete testable, or use the core of FRI-723 if it merged

## 11. Button

- [ ] 11.1 Test (Red): "The button shows when no session has the branch", "The button is absent when a session has the branch", "The active session wins among several on the branch"
- [ ] 11.2 Add "Open session on branch" and the owner order in `PrViewer.tsx`

## 12. Gone folder in the window

- [ ] 12.1 Test (Red): "A session whose folder is gone does not own the branch"
- [ ] 12.2 Report branch `unknown` for a missing worktree folder and re-read the owner's git info in the viewer

## 13. Activation

- [ ] 13.1 Test (Red): "Apply with Agent is enabled when the open ends", "An existing session with a hidden panel shows the pull request"
- [ ] 13.2 Write the PR, chip and panel state, activate by `created`, call `openPanel("git", { focus: false })` and refresh git info (plan step 5)

## 14. Busy and error states

- [ ] 14.1 Test (Red): "A second click does nothing while the first runs", "A failed open shows the reason"
- [ ] 14.2 Add the busy atom keyed by workspace and PR and the toast "Could not open session"

## 15. Full view

- [ ] 15.1 Test (Red): "An open from the full view closes it and shows the pull request", "A failed open keeps the full view", "A draft typed while the open runs stays"
- [ ] 15.2 Move the draft to an atom keyed by workspace and PR, and close the full view before the session changes (plan step 5)

## 16. Rebase in a deleted worktree

- [ ] 16.1 Test (Red): "A deleted worktree in a rebase does not block", "A session deleted in a rebase is named"
- [ ] 16.2 Count the rebase or bisect state only of a worktree that counts, and clear the dead registration before the add (plan step 4)

## 17. Draft result during an open

- [ ] 17.1 Test (Red): "Saving or cancelling a draft during the open keeps its result"
- [ ] 17.2 Keep the Esc and Ctrl+Enter handlers on the draft atom

## 18. Keys with an open draft

- [ ] 18.1 Test (Red): "The viewer keys work with an unfocused draft", "The file picker works with an open draft", "Annotate keeps the text of a draft"
- [ ] 18.2 Remove the early return on an open draft and change `a` (plan step 5)

## 19. Merge key and draft controls

- [ ] 19.1 Test (Red): "M does nothing while a draft is open", "Space on the Save button saves the draft"
- [ ] 19.2 Block `M` while a draft is open and leave keys inside the draft editor to its controls (plan step 5)

## 20. Verification

- [ ] 20.1 `cd src-tauri && cargo clippy -- -D warnings && GIT_CONFIG_GLOBAL=/dev/null cargo test && rtk proxy cargo fmt --check`
- [ ] 20.2 `npx tsc --noEmit` and `pnpm vitest run`
- [ ] 20.3 Walk: with a PR whose branch has no worktree, click the button. The session opens, the PR stays visible and "Apply with Agent" is enabled.
- [ ] 20.4 Walk: open a file tab in an existing idle session on a PR branch, hide its panel, restart, and click the button from another session. The panel opens on that PR and the tab is still there.
- [ ] 20.5 Walk: click the button in the full view and type a draft while it opens. The full view closes, the right panel shows the PR with that draft, and typing reaches the terminal of the new session.
