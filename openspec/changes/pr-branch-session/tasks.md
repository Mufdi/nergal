## 1. Fetch and worktree

- [x] 1.1 Test (Red): "A branch that exists only on the remote is fetched", "A branch outside the Nergal prefix gets a numbered folder"
- [x] 1.2 Add the worktree function with a folder name (plan step 1)
- [x] 1.3 Add `remote_branch.rs` with the bounded fetch and branch creation with upstream (plan step 2)
- [x] 1.4 Add `pr_branch.rs` with `open_pr_branch_session`, register it and add its coverage row (plan step 4)

## 2. Existing local branch

- [x] 2.1 Test (Red): "A local branch behind the remote is fast-forwarded", "A local branch ahead of the remote is kept", "A diverged local branch is refused"
- [x] 2.2 Add fast-forward, keep and refuse; set a missing upstream

## 3. Checks before the first write

- [x] 3.1 Test (Red): "A branch in a rebase is refused", "An occupied folder is refused"
- [x] 3.2 Run the pre-write checks under the repository lock (plan step 4)

## 4. Undo

- [x] 4.1 Test (Red): "A branch that cannot be marked to be kept is not opened", "A failure after the first change is undone"
- [x] 4.2 Write the mark first and undo with expected old values; name what an undo leaves (plan step 4)

## 5. Pull request data

- [x] 5.1 Test (Red): "A pull request from a fork is refused", "A hostile branch name never reaches git", "A branch of another repository is refused"
- [x] 5.2 Read `headRefName`, `headRefOid`, `isCrossRepository` and `state`; refuse forks and invalid names; check the head commit after the fetch

## 6. Network failures

- [x] 6.1 Test (Red): "A read of the pull request that does not answer is stopped", "A merged pull request whose branch is gone is refused", "A fetch that does not answer is stopped"
- [x] 6.2 Add the `gh` and fetch messages, with 30 s and 60 s limits

## 7. Checked-out branch

- [x] 7.1 Test (Red): "The session that has the branch checked out is opened", "A session on the main checkout is opened", "A checkout with no session is explained"
- [x] 7.2 Add the locate function and run it before the fetch and again under the lock (plan step 4)

## 8. Deleted and locked folders

- [x] 8.1 Test (Red): "A locked worktree without its folder still counts", "A deleted worktree with no session is replaced", "A session whose folder is gone is named"
- [x] 8.2 Skip unlocked registrations without folder, clear them before the add, and refuse for a session without folder

## 9. Owners and concurrency

- [x] 9.1 Test (Red): "A session that left its branch is named", "Two open requests make one session"
- [x] 9.2 Add the recorded-owner message and the lock per repository and branch

## 10. Kept branches

- [x] 10.1 Test (Red): "Deleting the session keeps the branch", "Cleanup after a merge keeps the branch", "Deleting the workspace keeps the branch"
- [x] 10.2 Add the guard (plan step 3); make the branch step of workspace delete testable, or use the core of FRI-723 if it merged

## 11. Button

- [x] 11.1 Test (Red): "The button shows when no session has the branch", "The button is absent when a session has the branch", "The active session wins among several on the branch"
- [x] 11.2 Add "Open session on branch" and the owner order in `PrViewer.tsx`

## 12. Gone folder in the window

- [x] 12.1 Test (Red): "A session whose folder is gone does not own the branch"
- [x] 12.2 Report branch `unknown` for a missing worktree folder and re-read the owner's git info in the viewer

## 13. Activation

- [x] 13.1 Test (Red): "Apply with Agent is enabled when the open ends", "An existing session with a hidden panel shows the pull request"
- [x] 13.2 Write the PR, chip and panel state, activate by `created`, call `openPanel("git", { focus: false })` and refresh git info (plan step 5)

## 14. Busy and error states

- [x] 14.1 Test (Red): "A second click does nothing while the first runs", "A failed open shows the reason"
- [x] 14.2 Add the busy atom keyed by workspace and PR and the toast "Could not open session"

## 15. Full view

- [x] 15.1 Test (Red): "An open from the full view closes it and shows the pull request", "A failed open keeps the full view", "A draft typed while the open runs stays"
- [x] 15.2 Move the draft to an atom keyed by workspace and PR, and close the full view before the session changes (plan step 5)

## 16. Rebase in a deleted worktree

- [x] 16.1 Test (Red): "A deleted worktree in a rebase does not block", "A session deleted in a rebase is named"
- [x] 16.2 Count the rebase or bisect state only of a worktree that counts, and clear the dead registration before the add (plan step 4)

## 17. Draft result during an open

- [x] 17.1 Test (Red): "Saving or cancelling a draft during the open keeps its result"
- [x] 17.2 Keep the Esc and Ctrl+Enter handlers on the draft atom

## 18. Keys with an open draft

- [x] 18.1 Test (Red): "The viewer keys work with an unfocused draft", "The file picker works with an open draft", "Annotate keeps the text of a draft"
- [x] 18.2 Remove the early return on an open draft and change `a` (plan step 5)

## 19. Merge key and draft controls

- [x] 19.1 Test (Red): "M does nothing while a draft is open", "Space on the Save button saves the draft"
- [x] 19.2 Block `M` while a draft is open and leave keys inside the draft editor to its controls (plan step 5)

## 20. Launch files (after the security review)

- [x] 20.1 Test (Red): "A branch with agent configuration asks before any write", "A relative hooks folder of the branch asks and runs nothing", "An accepted commit opens and a newer one asks again", "A branch that changes no launch file opens without asking", "Declining the launch files opens nothing and frees the button"
- [x] 20.2 Compare the fetched branch before the writes, and ask in the viewer (plan step 4)

## 21. Verification

- [x] 21.1 `cd src-tauri && cargo clippy -- -D warnings && GIT_CONFIG_GLOBAL=/dev/null cargo test && rtk proxy cargo fmt --check`
- [x] 21.2 `npx tsc --noEmit` and `pnpm vitest run`
- [x] 21.3 Walk: with a PR whose branch has no worktree, click the button. The session opens, the PR stays visible and "Apply with Agent" is enabled.
- [x] 21.4 Walk: hide the panel of an existing session on a PR branch, restart, and click the button from another session. The same session opens with its panel on that PR, and no second worktree is created. (A file tab that stays is covered by the test of its scenario: Nergal does not restore file tabs after a restart.)
- [x] 21.6 Walk: open a PR that changes `.claude/settings.json`. The dialog names the file; Cancel leaves no worktree.
- [x] 21.5 Walk: click the button in the full view and type a draft while it opens. The full view closes, the right panel shows the PR with that draft, and typing reaches the terminal of the new session.

## 22. Owner not opened since the app started (after the last walk)

- [x] 22.1 Test (Red): "The button is absent when the owner was not opened since the app started"
- [x] 22.2 Read the branch of every session of the workspace that has none when a pull request opens
- [x] 22.3 Walk: restart, select another session and open the PR of an owned branch. No button and no `O` hint
