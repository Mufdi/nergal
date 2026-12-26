# Plan: pr-branch-session

## Decisions

**D1. A new command takes the PR number: `open_pr_branch_session(workspace_id, pr_number)` with `active_session_id`, returning `{ session, created }`.** The backend reads head branch, head commit, fork flag and state from `gh pr view`.
- Lost: passing `headRefName` from the window. The viewer data has no fork flag, and it can be stale.
- Lost: widening `open_branch_session`. It and its ctl command accept only `nergal/*` (`src-tauri/src/ctl/commands/git_files/mod.rs:52`).

**D2. Where the branch is checked out comes from git, not from the sessions table.** The recorded branch goes stale when the agent switches branches (`src-tauri/src/commands/git.rs:172-176`).

**D3. Branches outside `nergal/` are marked in git config, `branch.<name>.nergalKeep=true`.** The guard is one arm inside `droppable_tip`, the decision that the drop and the delete preview share, plus one check in `delete_branch`. `git branch -m` carries the key.
- Lost: a column in `sessions`. It needs a migration and a parameter at each delete path.
- Lost: "never delete outside `nergal/`". A renamed session branch would change behavior today (`src-tauri/src/commands/git.rs:369-383`).

**D4. Other worktree folders are `.worktrees/nergal/pr-<number>`.** The Docker reclaim accepts only one folder level under `.worktrees/nergal/` (`src-tauri/src/worktree/reclaim.rs:86-90`). Branch text in the path would need escaping and can collide.

**D5. The full view closes before the switch.** Today's session opening then applies unchanged, shortcuts included.
- Lost: keeping the view open and guarding each focus path. Several shortcuts set the terminal zone directly.

```mermaid
flowchart TD
  V[gh pr view, 30 s] --> F{Fork or invalid name?}
  F -->|yes| X[Explain, nothing written]
  F -->|no| W{Resolve: mid-operation, then locate}
  W -->|usable session| S[Return it]
  W -->|blocked| X
  W -->|free| N[Fetch, 60 s, no repo lock]
  N -->|fails| X
  N --> L[Repo lock: resolve again, then checks]
  L -->|any fails| X
  L --> Wr[Mark, branch, dead registration, worktree, session]
  Wr -->|a step fails| U[Undo this request's writes]
```

## Verified codebase facts

Backend:
- `open_branch_session_core` rejects non-`nergal/` names, needs an existing local branch, holds the repo lock and runs as Claude Code (`src-tauri/src/commands/branches.rs:248-319`).
- `finish_branch_session` refuses a recorded rival owner, writes the row, and removes the worktree on failure (`src-tauri/src/commands/branches.rs:209-246`).
- Lock order: DB guard is dropped before `branch_repo_lock`; the DB may be taken under it (`src-tauri/src/commands/branches.rs:68-74`).
- The command wrapper registers the agent and extends the plan watcher after the core (`src-tauri/src/commands/branches.rs:421-445`). Both steps apply only when `created`.
- `add_worktree_for_branch` builds the path and `nergal/<slug>`, passes the short name, and checks that HEAD is attached (`src-tauri/src/worktree/local_branches.rs:333-366`).
- `worktree_entries` lists the main checkout first, with each branch (`src-tauri/src/worktree/local_branches.rs:229-262`). A repo-root session has no `worktree_path`.
- `branch_usage` also reports a rebase or bisect as in use (`src-tauri/src/worktree/local_branches.rs:280-302`). `clear_missing_worktrees` drops registrations of deleted folders (`src-tauri/src/worktree/local_branches.rs:304-329`).
- `validate_ref` mirrors `git check-ref-format`, including a leading `-` (`src-tauri/src/ctl/commands/refs.rs:12-41`).
- `GhBin::with_deadline` bounds a `gh` call (`src-tauri/src/worktree.rs:226`). `run_limited_with` kills a process group after a limit and is `pub(super)` in `worktree::reclaim` (`src-tauri/src/worktree/reclaim.rs:364-371`). `GhBin` has a non-Linux fallback without a limit (`src-tauri/src/worktree.rs:301-309`).
- `push` sends `origin <branch>` (`push`, `src-tauri/src/worktree.rs:1624` before this change), so `origin` is the remote of this flow.
- `droppable_tip` applies `RequireSafe` at one place, and `drop_branch` and `workspace_delete::preview` share it (`src-tauri/src/worktree.rs:795-820`, before this change). `delete_local_branch` uses `Unconditional` on `nergal/*` only.
- `delete_branch` runs `git branch -D` (`src-tauri/src/worktree.rs:575-588`, before this change). Only the merge cleanup calls it (`src-tauri/src/commands/workspaces_sessions.rs:1006`). Workspace delete goes through `notices_after_removal` and `drop_session_branch` (`src-tauri/src/commands/workspace_delete.rs`).
- `kept_message` maps each `KeptReason` (`src-tauri/src/commands/workspaces_sessions.rs:541`).
- Every Tauri command needs a coverage row (`src-tauri/src/ctl/coverage.rs:411` is the sibling).
- `git worktree add` with a failing `post-checkout` hook exits 1 and leaves the folder and the registration. A `config.lock` file makes `git config` fail. `merge-base --is-ancestor` with an unknown commit exits 128. Probed with git 2.34 on 2026-12-26.
- `delete_branch_if_at` deletes a ref only at the given commit (`src-tauri/src/worktree.rs:758`).
- `get_session_git_info` falls back to the recorded branch when the read fails, also for a deleted folder (`src-tauri/src/commands/git.rs:172-176`).

Frontend:
- The owner is the first session whose git info branch equals the head (`src/components/git/PrViewer.tsx:281-291`). The map holds only sessions that were already read, so the backend check also covers false "no owner" cases.
- "Apply with Agent" shows only with annotations and is disabled unless the owner is active (`src/components/git/PrViewer.tsx:1183`).
- `refreshGitInfoAtom` fills the git info of one session (`src/stores/git.ts:61`).
- `branch_mid_operation` reads the rebase state of every worktree folder under `.git/worktrees`, also of deleted ones (`src-tauri/src/worktree.rs:682-696`).
- A worktree deleted mid rebase is listed as detached and prunable, so `clear_missing_worktrees` (it matches by branch) leaves it, and `git worktree add` then fails with `already checked out`. `git worktree remove --force` on that path exits 0 and the add succeeds. Probed with git 2.34 on 2026-12-26.
- The key listener returns early while annotating (`src/components/git/PrViewer.tsx:643`), and also for a focused field (`src/components/git/PrViewer.tsx:646-650`). `prViewerKeyAction` maps `Escape` only with the picker open (`src/lib/prViewerKeys.ts:25-35`).
- The full view renders its own `PrViewer`. Saved annotations, the selected file and the selected PR live in atoms (`src/stores/git.ts:288-314`), but the full view can open a PR that was never selected (`src/components/git/chips/PrsChip.tsx:107-111`). The draft is component state: `annotating`, `annotationDraft` and the hunk `activeHunk` (`src/components/git/PrViewer.tsx:209-213`, `src/components/git/PrViewer.tsx:1022-1027`).
- `closeAll` closes the conflicts view or the other full views (`src/components/zen/ZenMode.tsx:36-39`).
- `RightPanel` shows an active tab before the panel view (`src/components/layout/RightPanel.tsx:191`, `src/components/layout/RightPanel.tsx:254`). `openPanel` activates the tab of that type or clears the active tab, without closing tabs (`src/stores/shortcuts.ts:186-203`).
- The preset effect honours a saved collapse value of the target session on a switch (`src/components/layout/Workspace.tsx:223-247`). With 2 or more panes it does not run, and the panel is shared, so it is already open.
- `addAndActivateSessionAtom` marks the session fresh (`src/stores/sessionActivation.ts:10-28`): use it only when `created`.
- `useOpenSession` resumes an idle session and focuses the terminal (`src/components/layout/useSidebarController.ts:44-68`).
- The right panel view and collapse state are per session (`src/stores/rightPanel.ts:95`). The selected PR is per workspace and survives the switch.
- The viewer also renders in the full view (`src/components/zen/ZenMode.tsx:176`).

## Execution order

1. `src-tauri/src/worktree/local_branches.rs`: `add_worktree_for_branch` delegates to a new function that takes folder name and branch.
   - Risk: changing the Branches list flow. Mitigation: same signature, existing tests stay.
2. `src-tauri/src/worktree/remote_branch.rs` (new): bounded fetch of `+refs/heads/<b>:refs/remotes/origin/<b>` with `--no-tags` and no prompts; then local sync.
   - "No branch on origin" is told apart by git's `couldn't find remote ref`; run with `LC_ALL=C`.
   - Create with `branch --no-track`, then set `branch.<b>.remote` and `.merge`; `--track` fails on single-branch clones.
   - Fast-forward with `update-ref <ref> <new> <old>` while the branch is free. Ancestry is `merge-base --is-ancestor`; any exit other than 0 or 1 is an error, except for the head-commit check, where every non-zero exit means "not on origin".
   - Non-Linux: plain `output()`, as `GhBin` does.
3. `src-tauri/src/worktree.rs`: `KeptReason` for a marked branch in the `RequireSafe` arm of `droppable_tip`, ahead of the unshared check; `delete_branch` returns an error for it. Message: `Branch <b> kept: Nergal did not create it`.
   - Risk: an unreadable config reads as unmarked. Mitigation: only git's exit 1 (key absent) means unmarked.
4. `src-tauri/src/commands/pr_branch.rs` (new): the core takes `&SharedDb`, a `&GhBin` with its deadline and the fetch limit, so tests stub `gh` and hang the fetch through `remote.origin.uploadpack`. The command is `async` with `blocking`. Register in `src-tauri/src/lib.rs`; coverage row `NotAgentFacing("PR viewer button")`.
   - One mutex per repository and branch spans the request, so 2 fetches of one ref never collide. Network never runs under `branch_repo_lock`.
   - `gh` errors read `Could not read PR #<n> from GitHub: <timed out after 30 seconds | first line of stderr>`.
   - **Resolve**, the one order, run before the fetch and again under the repo lock: first a branch mid rebase or bisect is refused, then locate. One condition serves both: a worktree counts when it is the main one, it is locked, or `path_is_gone` (`src-tauri/src/worktree/local_branches.rs:273-278`, made `pub(crate)`) is false, so any error other than `NotFound` means the folder exists. A checkout is a counting `worktree_entries` entry on the branch. The rebase check is a variant of `branch_mid_operation` that reads only counting worktrees; the existing function keeps its behavior. Sessions match it by canonical path, with the workspace `repo_path` for those without `worktree_path`; take the active one, else the newest `updated_at`.
     1. A matched session whose folder exists: return it.
     2. A session recorded on the branch whose folder is gone: the "folder is gone" error.
     3. A checkout without session: the "checked out in" error.
     4. A recorded session elsewhere: the "another branch" error.
   - **Checks** under the repo lock, after resolve: the target folder does not exist and no other branch is registered there (never a second name); `headRefOid` is a commit id and an ancestor of the fetched tip (unknown after the fetch fails this too); local and fetched tip have not diverged.
   - **Launch files**, after the refusals and before the writes: `launch_files` (`src-tauri/src/worktree/remote_branch.rs`) runs `diff-tree` from the merge base with the main checkout's `HEAD` over `.claude`, `.mcp.json` and a relative `core.hooksPath`. A hit returns the files and the commit; the viewer asks and calls again with that commit. Probed with git 2.34: `worktree add` runs `post-index-change` and `reference-transaction` of the branch when the hooks path is relative.
   - **Writes**, in order: the `nergalKeep` mark (non-`nergal/` only), branch create or fast-forward and missing upstream, clear the dead registrations of this branch, worktree add, `finish_branch_session`.
   - A dead registration of this branch is a non-counting entry that is on the branch or holds its rebase or bisect state. Clear each with `git worktree remove --force`; no global prune. The occupied-folder check ignores them. An unfinished rebase loses its detached head; the branch does not move, and the commits stay until `git gc`. Log that head.
   - **Undo**, newest first, only for writes of this request: `remove_worktree`; a created branch with `delete_branch_if_at`; a moved one with `update-ref <ref> <old> <new>`; unset the keys it set. A cleared dead registration is not restored. Failed undo steps are appended as `Could not undo: <items>.`
5. `src/components/git/PrViewer.tsx`, `src/stores/git.ts`, `src-tauri/src/commands/git.rs`: button; busy atom and draft atom (`{ hunkIndex, text }`), both keyed by workspace and PR; the draft replaces `annotating` and `annotationDraft`, and save and cancel act on its hunk; it renders only on that hunk; the early return on annotating goes, so the focused-field check decides; the listener also returns when the key target is inside the draft editor; `a` focuses the draft of the active hunk, or saves (text) or drops (empty) a draft of another hunk and starts a new one; owner order (active, then `updated_at`); re-read the owner's git info when the viewer shows; `get_session_git_info` reports `unknown` when the worktree folder does not exist.
   - Keys that the early return blocked, now with an unfocused draft: `j`/`k` and arrows move the active hunk, not the draft. `m` does nothing while the shown PR has an open draft (`canMerge` is false), so `git-panel-v2` keeps its guard. `Space` with the focus outside the editor collapses or expands the active hunk, and the draft keeps its text. `a` follows the rule above. `Escape` with the picker closed has no action here, so it cannot discard the draft. `Ctrl+arrows` change the file, and the draft waits on its hunk. The picker keys act on the picker only.
   - On success, in this order: if a full view covers (`isZenCovering`), close it as `closeAll` does; set the selected PR of the workspace, and for the target session chip `prs` and collapsed `false`; activate (`addAndActivateSessionAtom` when `created`, else `useOpenSession`); then `openPanel("git", { focus: false })` and `refreshGitInfoAtom`. The saved collapse value makes the preset effect expand the panel with no frame-order dependency.
   - `{ focus: false }`: the session-switch effect and `useOpenSession` already focus the terminal.
   - Risk: the status bar shows `unknown` for a deleted worktree. That is true, and only a missing folder changes.

## Builder coordination

- FRI-723 (`workspace-delete-keeps-work`) is built under this change. The `nergalKeep` arm sits in the shared decision, so the delete preview lists no kept branch.
- Rust steps 1 to 4 and frontend step 5 can run in parallel; step 5 also touches `commands/git.rs`.
- Known limits: a prompt applied before the new agent is ready lands in the shell, as for any session today. An already checked-out branch is matched by name, without the head-commit check, as the owner match does today.
