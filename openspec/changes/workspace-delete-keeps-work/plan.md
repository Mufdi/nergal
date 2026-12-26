# Plan: workspace-delete-keeps-work

## Decisions

**D1. Accepted loss travels as a list of session ids.** The preview names the worktrees at risk, the confirmation turns exactly those ids into the accepted list, and the backend checks again and compares.
- Lost: a boolean "force". It would also accept work that appeared after the dialog.
- Lost: a fingerprint of the changes. An agent that writes one more line in a worktree the user already gave up would block the delete.

**D2. The recheck runs per worktree, right before its removal, and keeps only that one.** It reuses the partial path that exists for a failed reclaim.
- Lost: refuse the whole delete when any worktree changed. It needs a second pass anyway, because the state can change between that pass and the removals.

**D3. Partial failure stays a rejected command, and the error carries the notices.** The error becomes a serializable struct `{ message, notices }`, with a `From<String>` for the plain failures.
- Lost: an `Ok` with a "kept" notice. The living spec of `worktree-removal` and the locked frontend tests expect a rejection.

**D4. The preview shares the decision of the drop, it does not copy it.** The decision part of `drop_branch` moves to one function that takes the "is it in use" check as a parameter. The delete passes today's check. The preview passes one that ignores the worktrees of this workspace, because they will be gone.
- The function takes the repository, the branch, the policy and the "in use" check, and returns the commit or a `KeptReason`. A new reason to keep a branch is one more arm there, and the preview follows it.
- The preview matches worktrees by path. It resolves both sides with the nearest existing ancestor and appends the missing rest. A literal compare fails on a symlinked repository, and `canonicalize` alone fails on a deleted folder.
- Lost: calling `drop_branch` in a dry-run mode. Every branch is checked out in its own worktree at that moment, so all of them would read as in use.
- The preview ignores a rebase in progress. It can then list a branch that ends up kept. A branch pushed after the dialog can be deleted without being listed; its commits are on the remote and its SHA is recorded.

**D5. A failed or slow preview still opens the dialog, with no accepted loss, in the window and for agents.** Blocking the delete would leave a workspace on a broken disk undeletable. Free mode skips the preview, because it cannot accept anything.

**D6. A submodule folder is safe only when it is empty or missing, or when git reads its own repository and the check there reports nothing.** Everything else is at risk, also a check that fails. The rule applies at every depth.
- The check walks the submodule entries of the index (mode `160000`) and repeats itself inside each one. It does not use `git submodule foreach`.
- Lost: `git submodule --quiet foreach --recursive`. It prints nothing for a clean submodule, but it skips an uninitialized folder that holds files. A second walk would have to find those at every depth. It also fails without `.gitmodules`.
- Lost: only `--ignore-submodules=none` on the worktree. It misses unpublished commits, files in an uninitialized folder, and untracked files that the submodule's own settings hide.
- Cost: a submodule without a remote, or with a pinned commit on no remote branch, always reads as at risk. That asks for one more confirmation and loses nothing.

**D6b. The check returns every reason, not the first one (review round 1).** The dialog names what the user loses, so a hidden second reason breaks the accept. `at_risk` has one entry per session and reason; the accepted ids carry each session once. The status of the worktree itself leaves submodule work to the submodule reason.

**D6c. Two kinds of work live outside the folder's own status (review round 1, reproduced with git 2.34.1).** An autostash is a bare id in the git directory of the worktree (`rebase-merge/autostash`, `rebase-apply/autostash`, `MERGE_AUTOSTASH`), and the removal deletes it. A worktree nested in an ignored folder of the session, where Claude Code puts isolated worktrees, goes with the folder, and the outer status prints nothing. The check reads the first, and runs on each listed worktree inside the folder for the second. The nested branch stays: only its folder goes.

**D6d. An empty answer from git is trusted only after git proves where it looked (security review round 1, reproduced).** The top level must be the worktree folder and the common directory must be the one of the workspace's repository; a `status` that prints on stderr counts as unreadable, because git only warns about a folder it cannot open.

**D7. The late dialog reuses `confirmDelayMs` (700 ms), and `ConfirmHost` ignores repeated keydowns.**
- Lost: opening the dialog at once and filling it later. The confirm queue holds static options, so it needs a new kind of dialog.

```mermaid
flowchart TD
  A[X button, D key] --> P[Preview: worktrees at risk, branches to delete]
  C[ctl workspace.delete] -->|asks| P
  P --> Q{Dialog, 700 ms lock}
  P -->|fails or 10 s| Q0[Dialog: not checked] -->|confirm| E
  C -->|free mode| E[Accepted = none]
  Q -->|cancel| Z[Nothing happens]
  Q -->|confirm| F[Accepted = named sessions]
  E --> U[Undo window 7 s]
  F --> U
  U --> R{Per worktree: at risk now?}
  R -->|no, or accepted| D[Remove worktree, then branch rule]
  R -->|at risk, not accepted| K[Keep worktree, session, workspace]
```

## Verified codebase facts

Session delete (the rule to reuse):
- `delete_session` removes the worktree through `remove_worktree_reclaiming` and discards uncommitted changes with no check (`src-tauri/src/commands/workspaces_sessions.rs:883-908`). Its dialog does not mention them (`src/stores/pendingDeletes.ts:276-289`).
- The "snapshot" of `remove_worktree_snapshotting` is the list of registered worktrees for the Docker guard. It is not a copy of files (`src-tauri/src/worktree/reclaim.rs:633-642`).
- `notices_after_removal` turns the removal result into notices and applies the branch rule under the repository lock (`src-tauri/src/commands/workspaces_sessions.rs:728-770`). A failed removal that is not a reclaim failure gives `worktree_left` and keeps the branch.
- `drop_branch` decides, writes the record, checks "in use" again and deletes by compare-and-delete (`src-tauri/src/worktree.rs:793-831`). The unshared check is `branch_is_safe_to_drop` (`src-tauri/src/worktree.rs:699-709`): the merge target, or the root `HEAD` without one.
- The SHA goes to `deleted-branches.log` in the data directory (`src-tauri/src/commands/workspaces_sessions.rs:698-702`, `src-tauri/src/worktree.rs:731-756`).

Workspace delete today:
- It removes by force and runs `git branch -D` with the result ignored (`src-tauri/src/commands/workspaces_sessions.rs:492-531`). It does not read `merge_target` (`src-tauri/src/commands/workspaces_sessions.rs:425-431`).
- All removals run before any branch deletion. The order matters when two sessions touch the same branch.
- With something kept, `rows_to_delete_on_partial` drops the rows of the removed worktrees and keeps the repo-root sessions (`src-tauri/src/commands/workspaces_sessions.rs:399-405`). The command then returns an error string and loses the other messages (`src-tauri/src/commands/workspaces_sessions.rs:570-578`).
- The git work is on the blocking pool and outside the DB lock already. The Obsidian file writes before it run on the async worker (`src-tauri/src/commands/workspaces_sessions.rs:483-491`).
- `cleanup_merged_session_core` is the pattern for a testable core: shared DB, agents, `CleanupEffects`, all inside `spawn_blocking` (`src-tauri/src/commands/workspaces_sessions.rs:1074-1106`). Its fixture has a real repository, worktree and DB (`src-tauri/src/commands/cleanup_core_tests.rs:40-87`).

Git behavior, probed with real git on 2026-12-26:
- `git status` in a folder inside the repository that lost its `.git` answers for the parent repository, and prints nothing when `.worktrees/` is ignored. It reads as clean. `worktree_pending_delete` detects that state (`src-tauri/src/worktree.rs:833-853`).
- `is_worktree_dirty` runs plain `status --porcelain` (`src-tauri/src/worktree.rs:910-924`). With `status.showUntrackedFiles=no` it hides untracked files, and with `ignore = all` in `.gitmodules` it hides a modified submodule. `--untracked-files=normal --ignore-submodules=none` shows both. Other callers keep `is_worktree_dirty`.
- `rev-list -n 1 HEAD --not --branches --tags --remotes --` prints nothing for a head on a branch and prints the commit for a detached head with new commits.
- Those options do not reach inside a submodule that sets `status.showUntrackedFiles=no` itself. Running the status in the submodule does.
- A submodule of a linked worktree lives in that worktree's git directory. `worktree remove --force` exits 0 and deletes it: a commit made there was in no object store afterwards, with the superproject clean.
- `rev-list -n 1 --all --not --remotes --` inside the submodule prints that commit, and nothing in a fresh clone. `--all` also covers its stash.
- `git submodule foreach` prints `Entering 'lib'` for a clean submodule, and nothing with `--quiet`. It exits 128 for a gitlink without `.gitmodules`.
- `new.txt` in an uninitialized `lib`: the status with both overrides and the quiet `foreach` print nothing and exit 0. The same holds for `lib/deep` inside an initialized `lib`. Without the walk of D6 this case reads as safe.
- A `.git` file in `lib` that points to a missing folder: the status exits 128 with `fatal: not a git repository: lib/../nowhere/lib`. It also exits 128 for an empty `.git` folder, and for a broken `.git` in `lib/deep`.
- In a submodule folder without its own repository, `rev-parse --show-toplevel` exits 0 and prints the parent repository.
- The walk of D6 gave "safe" for: no submodules (23 ms), uninitialized and empty (29 ms), initialized, clean and published with a nested one (71 ms), and a published gitlink without `.gitmodules`. It gave "at risk" for the three cases above, a dirty nested submodule, and unpublished commits at either depth, also on a side branch.
- `git worktree list` prints resolved paths, also when the worktree was added through a symlink. A deleted folder stays listed with its branch until a prune.
- A file with `skip-worktree` shows no change in any status. The proposal leaves it out.
- `worktree remove --force` on a registered folder that is missing exits 0 and drops the registration.

Frontend:
- The grace window is 5 s plus 2 s (`src/stores/pendingDeletes.ts:24-27`). At its end the terminals are destroyed first, then the backend command runs (`src/stores/pendingDeletes.ts:340-354`). `destroy` does not wait for the kill (`src/components/terminal/terminalService.ts:929`).
- On rejection it reloads the workspaces and shows 1 error toast (`src/stores/pendingDeletes.ts:355-384`). Quitting runs the same function early (`src/stores/pendingDeletes.ts:96-108`), so a kept workspace is there at the next launch.
- `handleDeleteWorkspace` is the only user path (`src/components/layout/Sidebar.tsx:658-678`). The bare `D` key clicks its button (`src/components/layout/Sidebar.tsx:157-166`). The "Remove workspace?" of Settings is about a Linear key (`src/components/settings/SettingsPanel.tsx:1155-1163`) and is out of scope.
- `enterConfirms: false` already gives the wanted keys and the `ctrl+enter` chip (`src/lib/confirm.ts:59-66`, `src/components/ui/ConfirmHost.tsx:100-113`). The body scrolls at half the window height.
- A toast without an action counts against a limit of 3, and the oldest one goes first (`src/stores/toast.ts:23`, `src/stores/toast.ts:116-120`). There are 3 notice kinds (`src/stores/pendingDeletes.ts:116`), so a partial delete could raise 4.
- `confirmDelayMs` locks the button and the keyboard (`src/lib/confirm.ts:24-26`, `src/lib/confirm.ts:40-47`). `ConfirmHost` does not look at key repeat (`src/components/ui/ConfirmHost.tsx:100-113`), so an Enter held from the terminal confirms when the lock ends.
- The `D` listener ignores keys typed in a text field (`src/components/layout/Sidebar.tsx:140`). The terminal takes its keys in a `<textarea>` (`src/components/terminal/terminalService.ts:700`), so a `d` typed there is text for the agent. Elsewhere the listener stays active while a dialog is open (`src/components/layout/Sidebar.tsx:136-157`), and `confirm` queues a second dialog (`src/lib/confirm.ts:85-86`).
- The `D` listener is on `window` in the capture phase (`src/components/layout/Sidebar.tsx:167`). Those of Stashes and Branches are on `window` in the bubble phase (`src/components/git/chips/StashesChip.tsx:236`, `src/components/git/chips/BranchesChip.tsx:254`). Stopping the key in the capture phase keeps it from both, whichever registered first. Checked in happy-dom with the bubble listener registered first.
- `stopPropagation` does not stop other capture listeners on `window`. The worktree gate has one, and its `d` denies a request (`src/components/worktree/WorktreeGate.tsx:371-377`). `stopImmediatePropagation` stops it, because the sidebar registers first: the workspace mounts before the gate (`src/App.tsx:326`), and the gate registers again on each change.
- `leader d` toggles the annotations drawer (`src/stores/shortcuts.ts:806`). The dispatcher resolves it on `window` in the capture phase (`src/hooks/useKeyboardShortcuts.ts:76-135`, `:384`) and registers after the sidebar, which is its child. Consuming the `D` there would break the chord. Today both run: the drawer and the delete dialog.
- Stashes acts when the zone is `panel` (`src/lib/gitChipKeys.ts:10`) and does not look at `repeat`: the first `D` arms, the second within 3 s drops (`src/components/git/chips/StashesChip.tsx:210-221`).
- Today a hovered row without a button lets `D` through (`src/components/layout/Sidebar.tsx:162`). That is the only repo-root session of a workspace (`src/lib/sessionDelete.ts:3-6`), and every icon of the collapsed sidebar, whose buttons are in the tooltip and not in the row (`src/components/layout/Sidebar.tsx:501-538`).
- An open confirm dialog lets letters through to `window`: `ConfirmHost` handles only Enter (`src/components/ui/ConfirmHost.tsx:100-106`), and Base UI stops only arrows, Home and End in it. The zone stays `panel`, so a held `D` would drop a stash behind the dialog.
- happy-dom never matches `:hover`. The tests stub the query of the hovered row.

Agent control:
- `workspace.delete` ends in the same grace action through `ui.workspace-delete` (`src-tauri/src/ctl/commands/workspace.rs:121-133`, `src/lib/ctl/internalHandlers.ts:69-77`). Today its dialog shows name, session count and path (`src-tauri/src/ctl/precheck.rs:584-595`).
- A precheck hands data to the command through `pin`, and `dispatch` also gets `confirmed` (`src-tauri/src/ctl/mod.rs:645-658`). `workspace::delete` receives neither (`src-tauri/src/ctl/mod.rs:765`).
- The precheck also runs in free mode, and its error ends the call (`src-tauri/src/ctl/mod.rs:507-510`). The settings are read again after it, so free mode can be turned off in between and the dialog then shows.
- An MCP call has 120 s in total (`src-tauri/src/mcp/mod.rs:276`), and the read pool allows 60 s (`src-tauri/src/ctl/commands/blocking.rs:16`).
- `read_ctl` runs git work of a precheck on the read pool (`src-tauri/src/ctl/commands/git_files/util.rs:192-200`). `detail` escapes control characters and cuts at 200 (`src-tauri/src/ctl/commands/common.rs:60-66`).
- Every Tauri command needs a row in the coverage list (`src-tauri/src/ctl/coverage.rs:12`).

## Execution order

1. `src-tauri/src/worktree/loss.rs` (new, declared in `src-tauri/src/worktree.rs`): the risk check of one worktree. Results: safe, uncommitted changes, commits on no branch, work in a submodule, unreadable.
   - Order: folder missing means safe; `worktree_pending_delete` or any git failure means unreadable; then the status with the two overrides; then the rev-list; then the submodules (D6).
   - Submodules: read the entries with `ls-files -s -z`. For each folder with content, `rev-parse --show-toplevel` must be that folder, with both sides canonicalized. Then run the submodule rev-list and the status inside it, and go down.
   - A folder with content and no repository of its own is `submodule`, like changes and unpublished commits inside one. A git call or a folder read that fails is `unreadable`, at any depth.
   - Every status runs with `-c core.fsmonitor=false`, so a stale monitor cannot hide a change. The status inside a submodule uses the same options.
   - Risk: a wrong "safe" destroys work. Mitigation: only a successful, empty answer from every check gives safe. An I/O error other than "not found" on the folder is unreadable.
2. `src-tauri/src/worktree.rs`: extract the decision of `drop_branch` (D4), and add the "checked out outside these worktrees" check for the preview.
   - Risk: changing session delete. Mitigation: `drop_branch` keeps its signature and its second "in use" check, and `worktree_branch_tests.rs` stays untouched and green.
3. `src-tauri/src/commands/workspace_delete.rs` (new): the preview core, the delete core and the error struct. The commands `delete_workspace` and `workspace_delete_preview` are thin wrappers that use `spawn_blocking`.
   - The delete core gathers under the lock, drops it, writes the Obsidian notes, removes the worktrees, then calls `notices_after_removal` per removed session, then takes the lock again for the rows.
   - Split it in three functions: gather, remove, finish. A test can then create a session or break the database between them.
   - Finish reads the session ids again. An id that gather did not see goes to the kept list, which selects the partial path.
   - From the first removal on, every error carries the notices so far: the lock, the read and the row deletion.
   - It takes the record path as a parameter, so tests never write the real one.
   - It re-reads the sessions from the DB. A session the dialog did not list is not accepted, so its work stays.
   - A reclaim failure stays in the kept list with its message, as today. A kept session never reaches the branch rule.
   - Remove the old body and the `delete_branch` call. `delete_branch` itself stays for the merge cleanup.
   - Risk: a deadlock between the DB lock and the branch lock. Mitigation: the core never holds the DB lock while it calls git or takes the branch lock.
4. `src-tauri/src/lib.rs` and `src-tauri/src/ctl/coverage.rs`: register `workspace_delete_preview`, as not agent-facing: the `workspace.delete` dialog shows the same lines.
5. `src-tauri/src/ctl`: outside free mode, the precheck calls the preview core through `read_ctl` with a 10 s limit, adds one `detail` line per item and pins the ids at risk.
   - On a failure, on a timeout and in free mode it returns the `Worktrees: not checked…` line and an empty pin, never an error. In free mode the line only shows if the setting changed meanwhile.
   - The command gets the ids only when `confirmed` is true, else an empty list, and sends them as `accepted_loss_session_ids`.
   - `workspace::delete` receives the ids by `confirmed`, not by the presence of a pin. The scenario "Free mode accepts no loss" tests the payload.
   - Update the command summary in the registry: without a dialog, worktrees with uncommitted work are kept.
6. `src/stores/pendingDeletes.ts`: the grace action takes the workspace and an optional accepted list, empty by default. It sends the list, reads notices from the result or the rejection, groups them by kind, and raises the error last.
   - On a rejection the `worktree_left` messages go into the error toast. That leaves at most 3 toasts. Test it with the real toast store, because `fakeToast` has no limit.
   - The rejection is an `Error` in the existing tests and an object from the backend. Accept both.
   - `src/lib/ctl/internalHandlers.ts` passes the ids on. A missing or malformed list is an empty list.
7. `src/stores/workspaceDeleteConfirm.ts` (new): preview with a 10 s limit, the body builder and the call to `confirm` with the 700 ms delay. An atom holds each workspace from the request until the answer, with its phase: checking or asking.
   - The atom is the guard against repeats. In the checking phase the row shows a spinner labelled "Checking worktrees" in place of the remove button, also without hover. A click on the spinner does nothing. After the answer it reads the workspace again from the store, and stops when it is gone.
   - Build the body in a function that escapes every name with `escapeHtml`. The scan in `confirmBodyEscaping.test.ts` does not read bodies built by a function, so the literal-text scenario is the guard. Drop the `sessionsLine` entry from its allowlist.
   - `src/components/layout/Sidebar.tsx` calls it and collapses the row only after a confirmation.
   - `src/components/ui/ConfirmHost.tsx` swallows an Enter with `repeat` set. This reaches every dialog, and none relies on a held key. It also stops a key with a one-character `key` and no modifier, in a bubble `onKeyDown` on the content. The capture phase would take Space from the buttons. Escape and Tab pass.
8. `src/components/layout/sidebarRowKeys.ts` (new): the `D` and `R` listener of `src/components/layout/Sidebar.tsx`, moved so that a test can mount it next to the real `StashesChip`.
   - The guards for text fields, menus and modifiers stay first and do not change. A new one returns while a leader chord is pending (`leaderPendingAtom`); the dispatcher then consumes the key.
   - Then, for `D` with a row under the mouse, consume the key before looking for a button: `preventDefault` and `stopImmediatePropagation`. Click the button only when it exists and the key does not repeat. No state of the row can then reopen the leak.
   - The row selected by keyboard in the sidebar zone keeps today's rule, and so does `R`. Consuming more there would take letters from an open dialog. A repeated `D` does nothing there either.
   - Risk: `D` over a row no longer works for the panel that has the focus. That is the requirement.
   - Fix the wrong comment about the terminal focus when it moves, and update `docs/patterns.md`.

Remaining risk: an agent process that outlives the kill can write between the recheck and the removal, a window of milliseconds. Session delete has the same window. Work already on disk at the recheck is safe.

The check does not find commits in three leftovers of the worktree's git directory: a submodule that was removed from the index, a submodule emptied with `git submodule deinit`, and a worktree folder that was deleted by hand while it had unpublished submodule commits or a detached head. All three need manual steps first, and session delete drops them too.

## Builder coordination

- Rust (steps 1 to 5) and frontend (steps 6 to 8) can run in parallel. The contract is:
  - `workspace_delete_preview(workspaceId)` returns `{ at_risk: [{ session_id, session_name, folder, reason }], branches: [string] }`. `reason` is `uncommitted`, `detached_commits`, `submodule` or `unreadable`.
  - `delete_workspace(workspaceId, acceptedLossSessionIds)` returns the notices of `delete_session`, or rejects with `{ message, notices }`.
  - `ui.workspace-delete` receives `{ workspace_id, accepted_loss_session_ids }`.
- New tests go in new files. Most existing test files here are listed in an archived `.red-tests`, and so are `src/test/autosaveWorld.ts` and the coverage tests. Task 8.3 checks all of them.
- FRI-762 (`pr-branch-session`) adds a reason to keep a branch that Nergal did not create. Its guard goes in the shared decision of D4, needs only the repository and the branch, and then covers session delete, workspace delete and the preview. This change does not build it. The merge cleanup still calls `delete_branch`, which FRI-762 guards apart. Whichever merges second rebases.
- Rust tests set `GIT_CONFIG_GLOBAL=/dev/null` and use a folder inside the test repository for the half-deleted worktree. Outside a repository git fails, and the test would pass for the wrong reason.
