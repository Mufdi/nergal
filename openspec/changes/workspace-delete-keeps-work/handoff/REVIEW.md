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
---
type: review
feature: workspace-delete-keeps-work
reviewer: security
reviewed_at: 2026-12-26T11:10:04Z
verdict: FAIL
---

# Review — workspace-delete-keeps-work

## Diff scope

- Everything since `fbe329e8`, committed and uncommitted, plus the untracked files.
- Method: reading, plus plain git 2.34.1 in temporary repositories (removed afterwards). Those runs used the exact status and rev-list commands of `check`. Cargo, vitest and the app were not run, so the step from "git reports nothing" to "Nergal removes it" is read from the code. `handoff/evidence.md` was not read.

## Pass 1 — Bugs

- None beyond the security findings below.

## Pass 2 — Security

- [Important] `src-tauri/src/worktree/loss.rs:53` — `run` ignores stderr, so a folder that git cannot open reads as "no changes". Boundary: files written by another OS user (a container running as root) or by an agent are destroyed without the user's accept, also in free mode. Input: a clean worktree with an untracked folder `data/` that the user cannot read, for example a database folder of a container with mode 0700 and owner root. Result, reproduced with a folder in mode 000: `git status` prints `warning: could not open directory 'data/': Permission denied` on stderr only, prints 0 bytes on stdout and exits 0, and the rev-list is empty, so the check says `Safe`. `git worktree remove --force` then fails, and the removal goes on by itself: `unblock_own` opens the user's own folders (`src-tauri/src/worktree/reclaim.rs:151`), Docker takes over the root-owned ones, and `remove_dir` deletes the files. The spec counts a worktree whose state git cannot read as at risk. → In `has_changes`, treat any stderr output of a successful `status` as unreadable. The same function covers submodules. plan-covered: no
- [Important] `src-tauri/src/worktree/loss.rs:22` — The check never proves that the git directory it asks belongs to the workspace's repository. `worktree_pending_delete` accepts any `.git` folder. Boundary: an agent that may write the `.git` entry of its worktree turns unaccepted work into `Safe`, and free mode then deletes it with no dialog. Input: in the worktree of `docs`, `.git` is replaced by `git init`, and 2 commits are made on `main` of that new repository. Result, reproduced: status and rev-list print nothing, because `--branches` includes the local `main`, which lives inside the folder about to be deleted. `git worktree remove --force` refuses (`is not a .git file`), but the fallback `remove_dir` in `src-tauri/src/worktree/reclaim.rs` deletes the folder with its only copy of the commits. No branch notice or restore record names them. → Pass the repository path to `worktree_risk` and require that `rev-parse --git-common-dir` resolves to the same folder in the worktree and in the repository. Anything else is `Unreadable`. plan-covered: no
- [Important] `src-tauri/src/worktree/loss.rs:60` — A git setting can point the check at another folder. Boundary: an agent that may write git config hides the work in a worktree, its own or that of another session. This breaks "No git setting of the user, the repository or a submodule SHALL hide such a change from the check". Input: `extensions.worktreeConfig=true` and `core.worktree=<a folder with the same tracked files>` in the `config.worktree` of the worktree `c`, which has an edited `f` and an untracked `new.txt`. Result, reproduced: status prints nothing and exits 0, the rev-list is empty, and `git worktree remove --force` exits 0 and deletes both changes. Submodules are protected, because `loss.rs:87-91` compares `--show-toplevel` with the folder; the worktree itself has no such check. → Run the same `--show-toplevel` comparison on the worktree, and return `Unreadable` when it differs. plan-covered: no
- [Nit] `src-tauri/src/worktree/loss.rs:60` — `core.ignoreStat=true` in the repository config also hides changes. Boundary: as in the previous finding. Git then marks each file it writes as `assume-unchanged`. Reproduced: after a commit of `g`, a new edit of `g` gives an empty status, and `ls-files -v` shows `h g`. The non-goal covers files that the user marked, not a setting that marks them. → Report lowercase tags of `ls-files -v` as at risk, or name the setting in the non-goal.
- [Nit] `src-tauri/src/commands/workspaces_sessions.rs:602` — The restore command holds the branch name without shell quotes. Boundary: agent-chosen text reaches the user's shell, outside the agent's sandbox, if the user pastes it. Input: the agent runs `git.rename-branch` with `nergal/x;touch${IFS}pwn`. That command never asks (`src-tauri/src/ctl/commands/git_files/rows.rs:147-154`), and both `validate_ref` and git accept the name. Result: the "Branch deleted" toast tells the user to run `git branch nergal/x;touch${IFS}pwn <sha>`, which runs `touch`. The line is older than this change, which now also shows it after a workspace delete. → Quote the name when it holds anything outside `[A-Za-z0-9._/-]`.
- [Nit] `src-tauri/src/ctl/precheck.rs:617` — The session name can push the folder out of the agent dialog. Boundary: the caller shapes the text of its own consent dialog. Input: an agent renames its own session, which does not ask, to a name of 200 characters. `detail` cuts the whole value `name (folder)` at 200, so the user sees only the text the agent chose and never the folder. The loss label itself still shows. → Cut the name before the folder is added, or put the folder first.

### Security side of the findings already in review-723-adversarial.md

- The autostash finding has one: an agent can leave a rebase with an autostash in its worktree, and free mode then deletes that work as `Safe`.
- The single-reason finding has one: it breaks the consent in the agent dialog. An untracked scratch file makes the dialog say `Uncommitted changes`, and Allow then also accepts commits on no branch that no line named.

### Boundaries checked without a finding

- **Accepted list:** the caller cannot supply it. The backend builds it from the pin (`src-tauri/src/ctl/commands/workspace.rs:135`) and passes the pin only after an Allow (`src-tauri/src/ctl/mod.rs:765`). Free mode, a failed check, a timeout and a malformed list all give 0 accepted sessions. A session the dialog did not list is checked again.
- **Tauri command without the dialog:** the global Tauri object is off and the capability file covers only the `main` webview. The ctl path goes through the confirmation or accepts no loss.
- **HTML:** the workspace name, session names, folders and branches pass through `escapeHtml` in both dialogs. The agent dialog also spells out unsafe characters.
- **Symlinks:** with the worktree folder replaced by a symlink to another worktree, `git worktree remove` refuses. The fallback `remove_dir_all` removes only the link, according to its documentation; that last step was not run.
- **Record file:** git refuses control characters in branch names, so a branch cannot forge a line. A failed write keeps the branch.
- **Programs started by the check:** the status turns the file system monitor off. The new calls add no way to run a program that the existing status calls do not already have.

### Insecure-defaults gate

FAIL. The defaults of the accept path are safe: a missing, late or malformed answer means no accepted loss. The risk check itself fails open in the 3 Important findings, where a warning, a foreign git directory or a redirected work tree ends in `Safe`. No hardcoded secret, credential or permissive access default was added.

## Pass 3 — Compliance (vs specs/**, plan.md, project conventions)

- "Deleting a workspace loses only the work the user accepted" is not met, because of the 3 Important findings. Full compliance was not reviewed here; see the adversarial review.

## Harness entropy check

- Not reviewed in this pass.

## Verdict

FAIL — The path from the dialog to the accepted list is sound, and no caller can skip it. The check behind it trusts any successful, empty answer from git, and 3 reproduced inputs give that answer while work exists. The fixes stay in `loss.rs`: read stderr of the status, and prove the top level and the common git directory before trusting any other answer.

# Round 2: verify run of the fixes
## Diff scope

- The uncommitted diff of the worktree plus its untracked files: 19 tracked files (+442 / -129) and 5 untracked files.
- Method: reading; real git 2.34.1 in throwaway repositories under the session scratchpad, driven by a Python copy of the commands and the logic of `loss.rs` (not the Rust itself); `vitest run workspaceDelete pendingDeletes` (11 files, 36 tests passed). Cargo and the app were not run.

## Pass 1 — Bugs

- [Nit] `src-tauri/src/worktree/loss.rs:203` — A submodule with no content is skipped, but its git directory stays in the worktree and goes with it. Input: commit inside `lib`, commit the new pointer in the worktree, run `git submodule deinit lib`. Reproduced: the check reports the submodule before the deinit and nothing after it, while `worktrees/docs/modules/lib` still holds the only copy of the commit. This predates the round 1 fixes and is outside the spec wording ("is not empty"), so it is a narrow path to loss that no requirement covers. → Also run the unpublished-commit check on each git directory under `<git dir>/modules`.
- [Nit] `src-tauri/src/worktree/loss.rs:64` — The risk set is shared between the session worktree and its nested worktrees, so submodule work found in one makes the later `status` calls use `--ignore-submodules=all`. Input: an untracked file in `lib` of the session worktree, and a staged submodule pointer change in a nested worktree. Reproduced: only "Submodule" is reported; "Uncommitted" is missing. The worktree still counts as at risk. → Decide the flag from a set local to each `check_worktree` call, then merge.
- [Nit] `src-tauri/src/worktree/loss.rs:43` — Any registered worktree of the repository that cannot be resolved for a reason other than "not found" marks every session of the repository as "Could not check", wherever that path is. Input: a stale entry whose parent folder was replaced by a file (reproduced, `Not a directory`); a permission error behaves the same by reading. → Report it only when the listed path starts with the session folder.
- [Nit] `src-tauri/src/worktree/loss.rs:211` — A clean clone of a submodule reads as "Work in a submodule" when upstream has a tag on a commit that is on no branch, because `--all` includes tags. Reproduced. The spec wording allows it, and the user can accept it. → Name it in the non-goals, or compare `HEAD`, branches and stash instead of `--all`.
- [Nit] `src/stores/pendingDeletes.ts:141` — The filter knows only workspaces still in their Undo window, and `finalize` removes the entry before the backend call ends. Input: delete `W1` and then `W2`; `W1` is rejected while the delete of `W2` is still running. The reload lists `W2` again, and its success path never removes it. Read from the code, not run. Nothing is lost. → Keep the ids of in-flight workspace deletes and filter them too.

## Pass 2 — Security

- No finding. The restore command is built in one place only (`workspaces_sessions.rs:611-617`), and that place quotes.

## Pass 3 — Compliance

- "A safe answer only after git proved where it looked": the status, rev-parse, rev-list, ls-files and worktree-list calls of the preview, of agent control and of the removal all go through `worktree_risks(worktree, repo)`; a failed call adds `Unreadable` at each one. Only `status` reads stderr, which is what ruling 8 asks. The one path found where work exists and nothing is asked is the deinitialised submodule above.
- False alarms, all read as safe in the reproduction: clean worktree, clean nested worktree in an ignored folder, clean submodule, submodule not initialised, repository behind a symlink, `.worktrees` behind a symlink, repository that is a linked worktree, separate git directory, repository that is a submodule checkout, sparse checkout, folder already deleted.
- A clean nested worktree in a folder that git does NOT ignore reads as "Uncommitted changes" (`?? sub/`). That is what `git status` says and what the "untracked files" bullet of the spec asks, and it did so before these fixes.
- A `post-index-change` hook that prints makes the worktree "Could not check" (reproduced). This follows ruling 8.

## State of the round 1 findings

| Finding | State | Evidence |
|---|---|---|
| ADV1-1 autostash | HOLDS | `loss.rs:75-83`, `:170-184`, submodules `:215`; merge autostash reproduced as at risk |
| ADV1-2 every reason | HOLDS | `loss.rs:13`, `:31`; `workspace_delete.rs:337-344`; `precheck.rs:617-623`; `workspaceDeleteConfirm.ts:111`; submodule-only work is listed once (see the nit on nested worktrees) |
| ADV1-3 Undo window on reload | HOLDS | `pendingDeletes.ts:141-148`, `:275`, `:357-373`, `:397`; reload and Undo tested; two deletes at once, see the in-flight nit |
| ADV1-4 one place for "kept" | HOLDS | `workspace_delete.rs:132`, `:164-172` |
| ADV1-5 stacked sessions | HOLDS (accepted by ruling) | no change needed |
| ADV1-6 nested worktree | HOLDS | `loss.rs:23`, `:36-53` |
| ADV1-7 failed-check sentence | HOLDS | `workspaceDeleteConfirm.ts:67-69` |
| SEC1-1 stderr of status | HOLDS | `loss.rs:143-145`, `:164-167`, submodules `:219`; mode 000 folder reproduced |
| SEC1-2 other repository | HOLDS | `loss.rs:58`, `:109-118`; new repository inside the worktree reproduced |
| SEC1-3 other folder | HOLDS | `loss.rs:111-114`; `core.worktree` redirect reproduced |
| SEC1-4 `core.ignoreStat` | HOLDS (accepted by ruling) | named in `proposal.md` non-goals |
| SEC1-5 quoted branch | HOLDS | `workspaces_sessions.rs:563-573`, `:615` |
| SEC1-6 folder visible | HOLDS | `common.rs:68-75`, `precheck.rs:617-621`; a folder name longer than the line itself would still be cut |

## Harness entropy check

- Speculative abstractions: none. WHAT-comments: none. New deps: none. The doc comment "One toast per kind..." of `reportWorkspaceNotices` now sits above `withoutPendingWorkspaces` (`pendingDeletes.ts:139`); move it back.

## Verdict

PASS_WITH_NOTES (PASS) — All 13 findings hold. No path through the fixes was found that answers "safe" after a failed, warned or redirected `status`, and no false alarm blocks the ordinary clean cases. Five nits remain; the first one is a real but narrow loss that predates these fixes and is worth a fix or a written non-goal.
