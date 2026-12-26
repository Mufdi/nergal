---
type: review
feature: workspace-delete-keeps-work
reviewer: adversarial
reviewed_at: 2026-12-26T00:00:00Z
verdict: FAIL
---

# Review — workspace-delete-keeps-work

## Diff scope

- Everything since `fbe329e8`, committed and uncommitted, plus the untracked files: 24 tracked files (+1579 / -311) and 9 untracked files.
- Method: reading, plus plain git 2.34.1 in temporary repositories (removed afterwards). Cargo, vitest and the app were not run. `handoff/evidence.md` was not read.

## Pass 1 — Bugs

- [Important] `src-tauri/src/worktree/loss.rs:29` — A worktree that is paused in a rebase with an autostash is reported as `Safe`, so its uncommitted changes are destroyed with no warning in the dialog and no keep at the recheck. This breaks "Deleting a workspace loses only the work the user accepted". Git keeps an autostash as a bare SHA in `<worktree git dir>/rebase-merge/autostash`, not in a ref, and `worktree remove --force` deletes that directory. Reproduced: branch `nergal/a` has 2 pushed commits and `f` is modified; `git rebase -i --autostash HEAD~2` stops at an `edit` of the first commit. The exact status and rev-list commands of `check` then both print nothing. After `git worktree remove --force`, the commit with the modified `f` is unreachable, `git stash list` is empty and nothing tells the user its SHA. A user with `rebase.autoStash=true` reaches this without typing the flag. The same probe inside a submodule also reads as safe (`loss.rs:92-96`). → Treat a `rebase-merge/autostash` or `rebase-apply/autostash` file in the git directory as uncommitted changes, in the worktree and in each submodule. Git's `MERGE_AUTOSTASH` holds the same kind of work for a merge; that case was not probed. plan-covered: no
- [Important] `src-tauri/src/worktree/loss.rs:26` — The check returns only the first risk it finds, and the dialog then names one kind of loss while the accept covers the whole worktree. The user accepts one loss and suffers another that the dialog never named. Input 1: the worktree of `docs` has a detached head with 1 commit on no branch and an untracked `scratch.txt` (reproduced: both git checks report something). The dialog lists `docs` only under "Uncommitted changes will be lost", the user accepts losing a scratch file, and the commit goes too. Input 2: submodule `lib` has an unpublished commit and `f` is modified in the worktree itself. The submodule check runs first, so the dialog lists `docs` only under "Work in submodules will be lost". Plan D6 says a submodule without a remote always reads as at risk, so for those repositories the dialog never mentions ordinary uncommitted changes. The plan puts the status before the submodules (execution step 1); the code inverts that order, but either order hides something. The agent dialog has the same gap (`src-tauri/src/ctl/precheck.rs:609-619`). → Return every reason that holds for a worktree, and list the worktree under each one; `at_risk` can carry one entry per reason, with the accepted ids deduplicated. plan-covered: no
- [Nit] `src/stores/pendingDeletes.ts:384` — When the delete of `W1` is rejected while `W2` is still in its Undo window, the reload from the database puts `W2` back in the sidebar. Its timer still runs, and the success path never removes the row, so `W2` stays listed after it was deleted. The reload is older than this change, but a rejection is now a normal result, for example two free-mode deletes where `W1` has a dirty worktree. → Leave out the ids in `pending` when the reloaded list is applied.
- [Nit] `src-tauri/src/commands/workspace_delete.rs:182` — This `Err` arm cannot run, because reclaim failures are filtered at line 151 and `notices_after_removal` returns `Err` only for those. If it did run, it would report the session as kept while `outcomes` still says "not kept", so its row would be deleted. → Decide "kept" in one place.
- [Nit] `src-tauri/src/commands/workspace_delete.rs:353` — The preview judges each branch while all branches exist, but the delete drops them one after another. With stacked sessions, where `nergal/a` has the merge target `nergal/b` and the session of `b` comes first, `nergal/b` is deleted first. The rule for `nergal/a` then fails on the missing ref and keeps it with "it has commits only on this machine", even when the dialog listed it for deletion and it is on the remote. Nothing is lost. → Decide all branches before deleting any, or accept it as a known mismatch.
- [Nit] `src-tauri/src/worktree/loss.rs:59` — A second worktree nested inside a session worktree, in a folder that git ignores, is invisible to the check and is deleted with its uncommitted files. Reproduced with `.worktrees/n/.worktrees/inner/work.txt` and `.worktrees/` ignored. The non-goal about ignored files covers the letter of this, but its example is `.env`, not another checkout with work. → Compare `git worktree list` with the folder, or name the case in the non-goal.

## Pass 2 — Security

- No finding. The names in the window dialog go through `escapeHtml` (`src/stores/workspaceDeleteConfirm.ts:59`) and those in the agent dialog go through `detail`. The accepted ids reach the window only when `confirmed` is true (`src-tauri/src/ctl/mod.rs:765`), so free mode, a failed check and a timeout all send an empty list.

## Pass 3 — Compliance (vs specs/**, plan.md, project conventions)

- [Nit] `src/stores/workspaceDeleteConfirm.ts:67` — When the check fails, the dialog says "3 sessions and their worktrees will be removed" and then "It will keep the ones with uncommitted work". The two sentences contradict each other. → Leave the first sentence out, or soften it, when `preview` is `null`.
- Requirements of the delta specs with no implementing code: none. Each requirement has a path:
  - [x] "Deleting a workspace treats each branch like a session delete" — `src-tauri/src/commands/workspace_delete.rs:170-184`, `src/stores/pendingDeletes.ts:138-146`
  - [.] "Deleting a workspace loses only the work the user accepted" — `src-tauri/src/commands/workspace_delete.rs:136-157` and `:213-220`; incomplete because of the autostash finding
  - [.] "The workspace delete dialog names what would be lost" — `src/stores/workspaceDeleteConfirm.ts:63-113`, `src/components/layout/Sidebar.tsx:785`; incomplete because of the single-reason finding
  - [x] "Enter does not confirm a workspace delete that loses work" — `src/stores/workspaceDeleteConfirm.ts:104-105`, `src/components/ui/ConfirmHost.tsx:115`
  - [x] "A D pressed over a sidebar row belongs to that row" — `src/components/layout/sidebarRowKeys.ts:26-36`, `src/components/ui/ConfirmHost.tsx:102`
  - [.] "An agent deletes only the work the user saw" — `src-tauri/src/ctl/precheck.rs:588-650`, `src/lib/ctl/internalHandlers.ts:75-80`; incomplete because of the single-reason finding
- Every named scenario has a test with a matching name, except "The dialog lists a branch behind a symlinked repository path" and "…whose folder is gone", which are tested only at the Rust preview. The test results were not checked here.
- `tasks.md` still has 6.1 and 7.1 to 7.5 open.

## Attacked without a finding

- A missing worktree folder, a half-deleted folder and a submodule folder replaced by a symlink do not lose files silently (the last one makes `git status` fail, which reads as unreadable).
- A worktree switched to another branch keeps that branch. Commits reachable only from a session branch stay, because that branch is dropped only when its tip is shared.
- A session created during the deletion, a database error after the removals, and a retry after either one behave as the spec says.
- The worktree gate does not see a `D` over a row, because the sidebar stays mounted and registers its listener first.

## Harness entropy check

- Speculative abstractions: the unreachable arm at `workspace_delete.rs:182` only. WHAT-comments: none that matter. New dependencies: none.

## Verdict

FAIL — The accept, recheck and partial paths hold up, and agent control accepts no loss without a dialog. Two gaps still break the main invariant. An autostash from a paused rebase is uncommitted work that the check calls safe, and a worktree with two kinds of loss is accepted on the strength of a dialog that names one of them. Both fixes are local to `loss.rs` and the shape of `at_risk`.
