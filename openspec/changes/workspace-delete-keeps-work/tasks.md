## 1. Branches follow the session rule

- [x] 1.1 Test (Red): "Workspace delete keeps a branch with local-only commits", "Workspace delete records the branch it deletes", "Workspace delete uses the merge target of each session"
- [x] 1.2 Move workspace delete to a testable core that returns the notices of session delete, and apply the session branch rule after all removals (plan step 3)
- [x] 1.3 Test (Red): "Workspace delete with a worktree folder deleted by hand"
- [x] 1.4 Treat a missing worktree folder as removed
- [x] 1.5 Test (Red): "A database error still reports the deleted branches" (a trigger that refuses the row deletion)
- [x] 1.6 Return an error that carries the notices, for every failure after the first removal

## 2. Only accepted work is lost

- [x] 2.1 Test (Red): "Accepted uncommitted changes go with the worktree", "Changes made after the dialog keep the worktree"
- [x] 2.2 Test (Red): "Commits on no branch keep an unaccepted worktree", "A half-deleted worktree does not count as clean"
- [x] 2.3 Test (Red): "Git settings do not hide changes", "Unpublished submodule commits keep the worktree" (also as unit cases: untracked files hidden by the submodule's own settings, and changes in a gitlink without `.gitmodules`)
- [x] 2.4 Test (Red): "Files in an unreadable submodule folder keep the worktree", "Empty and published submodules are not at risk" (also as unit cases: a broken `.git` in a nested submodule, and unpublished commits only in a nested one)
- [x] 2.5 Add the risk check of one worktree, with the walk through its submodules (plan D6 and step 1)
- [x] 2.6 Check each worktree just before its removal, and keep it with its session, branch and workspace when it is at risk and not accepted
- [x] 2.7 Test (Red): "A session created during the deletion is kept"
- [x] 2.8 Read the session list again before deleting the rows, and keep the workspace when it holds a new session

## 3. Notices reach the user

- [x] 3.1 Test (Red): "Many branch notices make two toasts", "Branch notices survive a partial delete", "A partial delete shows every notice" (the last one with the real toast store)
- [x] 3.2 Group the notices by kind, read them from the result and from the rejection, put the folders left on disk into the error of a partial delete, and raise that error last
- [x] 3.3 Send the accepted session ids with the delete command, an empty list by default

## 4. The dialog names the loss

- [x] 4.1 Test (Red): "The dialog names worktrees and branches" (the preview result in Rust with a real repository, and the dialog text in the frontend)
- [x] 4.2 Test (Red): "The dialog lists a branch behind a symlinked repository path", "The dialog lists a branch whose folder is gone"
- [x] 4.3 Extract the branch decision so the preview and the delete share it (plan step 2)
- [x] 4.4 Add the preview command, with its registration and its coverage row
- [x] 4.5 Test (Red): "Names in the workspace dialog are literal text", "The check of the worktrees fails", "Asking twice shows one dialog"
- [x] 4.6 Test (Red): "Each kind of loss has its own title"
- [x] 4.7 Test (Red): "The sidebar shows the check"
- [x] 4.8 Add the confirmation with its 10 s limit and its guard until the answer, and call it from the sidebar button that the `D` key also clicks
- [x] 4.9 Show the running check in the workspace row
- [x] 4.10 Test (Red): "D during the check stays out of the Git panel", "A held D stays out of the Git panel", "D over a row that cannot be deleted does nothing" (with the real Stashes chip and the real dialog; count the `git_stash_drop` calls)
- [x] 4.11 Test (Red): "D over a row does not deny a worktree request", "The leader chord works over a row", "D in the terminal is text" (the last one passes today and guards the text-field rule)
- [x] 4.12 Consume `D` whenever the mouse is over a row, and click the button only when it exists and the key does not repeat; leave the key alone while a leader chord is pending (plan step 8)
- [x] 4.13 Stop letter keys at the confirmation dialog, and record the `D` rule in `docs/patterns.md`

## 5. Enter

- [x] 5.1 Test (Red): "Enter does not delete a workspace with uncommitted changes", "Enter confirms when no work would be lost", "Typing in the terminal does not confirm a late dialog" (through the mounted dialog, not only the options)
- [x] 5.2 Turn plain Enter off when the dialog lists a worktree at risk or the check failed
- [x] 5.3 Lock the dialog for its first 700 ms, and ignore an Enter that repeats

## 6. Agent control

- [x] 6.1 Test (Red): "The agent dialog names the work that would be lost", "Allow accepts only the worktrees the dialog named", "Free mode accepts no loss"
- [x] 6.2 Test (Red): "The agent dialog opens when the check fails"
- [x] 6.3 Show the preview in the `workspace.delete` dialog, and pass the accepted ids to the window only after an Allow
- [x] 6.4 Limit the check to 10 s, open the dialog when it fails, and skip it in free mode
- [x] 6.5 Update the summary of `workspace.delete` in the command registry

## 7. Review round 1

- [x] 7.1 Test (Red): "Changes saved by a paused rebase keep the worktree", "Work in a worktree inside the session folder keeps it"
- [x] 7.2 Test (Red): "A worktree with two kinds of loss is listed under both", "Submodule work alone is listed once"
- [x] 7.6 Test (Red): "A folder that git cannot open keeps the worktree", "A repository created inside the worktree keeps it", "A setting that points git at another folder keeps the worktree", "The restore command quotes an unusual branch name", "The agent dialog always shows the folder"
- [x] 7.7 Trust git only after it proves its folder and repository (D6d); quote the branch in the restore command; keep the folder visible in the agent dialog
- [x] 7.3 Return every reason from the check, with the saved changes and the nested worktrees (D6b, D6c)
- [x] 7.4 List each reason in both dialogs, and keep each accepted session once
- [x] 7.5 Leave out workspaces in their Undo window when the list reloads after a rejected delete, and the sentence about removed worktrees when the check failed

## 8. Verification

- [x] 8.1 In `src-tauri`: `cargo clippy --all-targets -- -D warnings`, `GIT_CONFIG_GLOBAL=/dev/null cargo test`, `cargo fmt --check`
- [x] 8.2 `npx tsc --noEmit`, `pnpm test`, `pnpm build`
- [x] 8.3 Compare the blob of every file listed in any `openspec/changes/**/handoff/.red-tests` (archive included) with its blob on `main`: no difference. A needed edit first gets a ruling and new hashes in every change that lists the file
- [ ] 8.4 Walk with an isolated profile and a throwaway repository, never on real workspaces: with the focus in the sidebar, press `D` on a workspace with one worktree with changes, one pushed branch and one local-only branch; read the row while it checks and then the dialog; press Enter, then Ctrl+Enter; check the toasts, the branches and the restore record. Then, with a stash selected in the Git panel, hold `D` with the mouse over a workspace row, and check that the stash is still there
- [ ] 8.5 In the same walk: confirm on clean worktrees, create a file in one of them before the Undo window ends, and check that its session and the workspace come back with the file
