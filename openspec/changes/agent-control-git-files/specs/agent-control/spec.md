## ADDED Requirements

### Requirement: Session-scoped commands resolve their session

Every command that takes a `session_id` SHALL accept it as optional. When it is missing, the command SHALL use the caller's own session, and SHALL fail with `session_required` when the caller is external or its session cannot be resolved. A `session_id` that is not in the database SHALL fail with `unknown_session` before any subprocess starts. The result of every session-scoped command SHALL echo the `session_id` it used. The working directory of a session SHALL be its worktree path, or the workspace repo path when it has no worktree, as the Tauri commands resolve it today.

#### Scenario: Default to the caller's own session

- **GIVEN** an agent runs inside session `S1` with a worktree at `W1` holding one staged file
- **WHEN** it runs `nergal ctl git.status --json`
- **THEN** the result SHALL list that file under `staged` and SHALL hold `"session_id":"S1"`

#### Scenario: External caller without a session id

- **GIVEN** a terminal outside Nergal runs `nergal ctl git.status --json`
- **THEN** the error reason SHALL be `session_required`, and no `git` process SHALL start

#### Scenario: Unknown session

- **WHEN** a caller runs `nergal ctl git.status session_id=nope --json`
- **THEN** the error reason SHALL be `unknown_session`, and no `git` process SHALL start

#### Scenario: Act on another session

- **GIVEN** sessions `S1` (caller) and `S2` with worktrees `W1` and `W2`
- **WHEN** the caller runs `nergal ctl git.stage session_id=S2 path=a.txt`
- **THEN** `a.txt` SHALL be staged in `W2` and `W1` SHALL be unchanged

### Requirement: Git panel commands

The registry SHALL hold these git commands, each running the same git operation as the Tauri command it replaces: `git.status` (staged, unstaged, untracked), `git.info` (branch, dirty, ahead, lines added and removed), `git.changed-files`, `git.diff` (`file_path`), `git.stage` (`path` or `all: true`), `git.unstage` (`path` or `all: true`), `git.commit` (`message`, returns the commit hash), `git.rename-branch` (`new_name`), `git.commits` (`count`, 1 to 200), `git.commit-files` and `git.commit-diff` (a `scope` of `{session_id}` or `{workspace_id}` plus a commit `hash`), `git.branches` (`workspace_id`, branch names of the repository), `git.pull-target` (`target`), `git.push`, `git.pending-merge` and `git.complete-merge`. `git.stage` and `git.unstage` SHALL fail with `invalid_args` when both or neither of `path` and `all` are given. `git.push` and `git.complete-merge` SHALL be destructive. All other git commands in this requirement SHALL NOT be destructive. `git.status`, `git.info`, `git.changed-files`, `git.diff`, `git.commits`, `git.commit-files`, `git.commit-diff`, `git.branches` and `git.pending-merge` SHALL be read-only. A commit message that is empty after trimming SHALL fail with `invalid_args`. A failed git operation SHALL return `failed` with the git message.

#### Scenario: Stage and commit

- **GIVEN** agent control is on, session `S1` has an untracked file `a.txt`
- **WHEN** an agent runs `git.stage path=a.txt` and then `git.commit message="add a"`
- **THEN** the second result SHALL hold a 7 to 40 character `hash`, `git log -1 --format=%s` in the worktree SHALL print `add a`, and neither call SHALL raise a dialog

#### Scenario: Stage everything

- **GIVEN** the worktree has two modified files and one untracked file
- **WHEN** an agent runs `git.stage all=true`
- **THEN** `git.status` SHALL list all three under `staged` and none under `unstaged` or `untracked`

#### Scenario: Stage with both selectors

- **WHEN** an agent runs `git.stage path=a.txt all=true`
- **THEN** the error reason SHALL be `invalid_args` and nothing SHALL be staged

#### Scenario: Empty commit message

- **WHEN** an agent runs `git.commit message="   "`
- **THEN** the error reason SHALL be `invalid_args` and no commit SHALL be created

#### Scenario: Commit with nothing staged

- **GIVEN** nothing is staged
- **WHEN** an agent runs `git.commit message="x"`
- **THEN** the error reason SHALL be `failed`, the message SHALL hold the git output, and HEAD SHALL be unchanged

#### Scenario: Rename the branch keeps the session record

- **GIVEN** session `S1` has a worktree branch `nergal/old-1`
- **WHEN** an agent runs `git.rename-branch new_name=nergal/new-1`
- **THEN** `git.info` SHALL report the branch `nergal/new-1`, and the session record SHALL hold `nergal/new-1` as its worktree branch

#### Scenario: Push asks while free mode is off

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `git.push`
- **THEN** the confirmation dialog SHALL open with the command name `git.push`, and `git push` SHALL NOT run before the user answers Allow

#### Scenario: Push in free mode

- **GIVEN** agent control and free mode are on
- **WHEN** an agent runs `git.push`
- **THEN** `git push -u origin <branch>` SHALL run with no dialog, and the result SHALL hold `pushed` as `true` when new commits were sent and `false` when the remote was up to date

#### Scenario: Pull the target into the session

- **GIVEN** session `S1` is behind `main` by one commit
- **WHEN** an agent runs `git.pull-target target=main`
- **THEN** the result SHALL list the conflicted paths (empty here) and the worktree SHALL contain the `main` commit

#### Scenario: Complete a pending merge asks

- **GIVEN** a pending merge in the worktree and free mode off
- **WHEN** an agent runs `git.complete-merge`
- **THEN** the dialog SHALL open, and Allow SHALL create the merge commit and return its message

### Requirement: Stash commands

The registry SHALL hold `git.stash.list`, `git.stash.create` (`message`), `git.stash.apply` (`index`), `git.stash.pop` (`index`), `git.stash.drop` (`index`), `git.stash.show` (`index`) and `git.stash.branch` (`index`, `branch_name`). `index` SHALL be an integer of 0 or more. `git.stash.drop` SHALL be destructive. `git.stash.list` and `git.stash.show` SHALL be read-only. `git.stash.apply` and `git.stash.pop` SHALL return the same outcome as the panel (applied, or conflicted with the conflicted paths).

#### Scenario: Create, list, show

- **GIVEN** the worktree has one modified file `a.txt`
- **WHEN** an agent runs `git.stash.create message="wip"`, then `git.stash.list`, then `git.stash.show index=0`
- **THEN** the list SHALL hold one entry with the message `wip`, the show result SHALL name `a.txt`, and `git.status` SHALL list no changes

#### Scenario: Drop asks and keeps the stash on Deny

- **GIVEN** one stash exists and free mode is off
- **WHEN** an agent runs `git.stash.drop index=0` and the user answers Deny
- **THEN** the error reason SHALL be `confirmation_denied` and `git.stash.list` SHALL still hold the entry

#### Scenario: Drop after Allow

- **GIVEN** one stash exists and free mode is off
- **WHEN** an agent runs `git.stash.drop index=0` and the user answers Allow
- **THEN** `git.stash.list` SHALL be empty

#### Scenario: Pop with a conflict keeps the stash

- **GIVEN** a stash whose change conflicts with the working tree
- **WHEN** an agent runs `git.stash.pop index=0`
- **THEN** the result SHALL name the conflicted paths and `git.stash.list` SHALL still hold the entry

#### Scenario: Negative index

- **WHEN** an agent runs `git.stash.apply index=-1`
- **THEN** the error reason SHALL be `invalid_args`

### Requirement: Local branch commands

The registry SHALL hold `branch.list` (`workspace_id`, the Nergal branches with pending work, as the Branches chip shows them), `branch.commits` (`workspace_id`, `branch`), `branch.open-session` (`workspace_id`, `branch`, optional `placement` `focused` or `side`) and `branch.delete` (`workspace_id`, `branch`, `expected_sha`, all required). `branch.delete` SHALL be destructive and SHALL run the same guarded delete as the panel: the SHA check, the in-use checks, the restore record and the per-repository lock. `branch.open-session` SHALL create a session on the branch with a unique session id, SHALL be refused by the spawn guard of `agent-control` (worktree cap, free disk, rate) with the same reasons as `session.create-worktree`, SHALL need the Nergal window ready, and SHALL return the new `session_id` once the session is open in a pane. A branch name that is not a Nergal branch name SHALL fail with `invalid_args`.

#### Scenario: List then delete with the listed SHA

- **GIVEN** branch `nergal/a-1` has no session and points to commit `S`
- **WHEN** an agent runs `branch.list workspace_id=W`, reads `S` from the row and runs `branch.delete workspace_id=W branch=nergal/a-1 expected_sha=S` and the user answers Allow
- **THEN** `refs/heads/nergal/a-1` SHALL not exist and the restore record SHALL end with a line holding `nergal/a-1` and `S`

#### Scenario: Delete without expected_sha

- **WHEN** an agent runs `branch.delete workspace_id=W branch=nergal/a-1`
- **THEN** the error reason SHALL be `invalid_args` and no dialog SHALL open

#### Scenario: The branch moved since the list

- **GIVEN** the agent read SHA `S` and the branch now points to `T`
- **WHEN** it runs `branch.delete` with `expected_sha=S` and the user answers Allow
- **THEN** the branch SHALL remain at `T` and the result SHALL be kept with the reason that the branch changed

#### Scenario: Open a session on a branch

- **GIVEN** branch `nergal/a-1` has no session, the window is ready and the spawn guard passes
- **WHEN** an agent runs `branch.open-session workspace_id=W branch=nergal/a-1`
- **THEN** a session SHALL exist on that branch, its tab SHALL be open, and the result SHALL hold its `session_id`

#### Scenario: Two opens in one second get distinct sessions

- **GIVEN** two branches without sessions
- **WHEN** an agent opens a session on each within the same second
- **THEN** the two session ids SHALL differ and both calls SHALL succeed

#### Scenario: Window not ready

- **GIVEN** the webview is not ready
- **WHEN** an agent runs `branch.open-session workspace_id=W branch=nergal/a-1`
- **THEN** the error reason SHALL be `frontend_unavailable`, no dialog SHALL open and no session SHALL be created

#### Scenario: Not a Nergal branch

- **WHEN** an agent runs `branch.commits workspace_id=W branch=main`
- **THEN** the error reason SHALL be `invalid_args`

### Requirement: Ship and PR commands

The registry SHALL hold `ship.run` (`message?`, `pr_title`, `pr_body`, `auto_merge?`, `target_branch?`), `ship.preview`, `pr.create` (`title`, `body`), `pr.status` (the PR of the session branch and whether `gh` is available), `pr.list` (`workspace_id`), `pr.diff` (`workspace_id`, `pr_number`), `pr.checks` (`session_id`, or `workspace_id` with `pr_number`), `pr.merge` (`workspace_id`, `pr_number`, `strategy?` of `squash`, `merge` or `rebase`, default `squash`), `pr.auto-merge` (`pr_number`) and `git.merge` (`target_branch`, a local squash merge of the session branch into the target). `ship.run`, `pr.merge`, `pr.auto-merge` and `git.merge` SHALL be destructive. `pr.create` SHALL NOT be destructive. `ship.preview`, `pr.status`, `pr.list`, `pr.diff` and `pr.checks` SHALL be read-only. `ship.run` SHALL run commit, push and PR in the order of the ship flow, SHALL emit `ship:progress` for each stage, and SHALL return the PR info. `pr.create` SHALL return the PR URL. A merge that is blocked by a conflict SHALL fail with `failed` and a message that holds `mergeable=false`. When `gh` is not installed, a command that needs it SHALL fail with `gh_unavailable`. `git.merge` SHALL return `{success, conflict, message}` and SHALL report a conflict as `ok` with `conflict: true`, as the dialog does.

#### Scenario: Create a PR and get the URL

- **GIVEN** session `S1` has pushed commits and `gh` is available
- **WHEN** an agent runs `pr.create title="Add a" body="Why"`
- **THEN** a PR SHALL exist for the session branch against `main` and the result SHALL hold its `url` and `number`

#### Scenario: Create a PR without a worktree branch

- **GIVEN** the session has no worktree branch
- **WHEN** an agent runs `pr.create title="t" body="b"`
- **THEN** the error reason SHALL be `failed` with the message `session has no worktree branch`

#### Scenario: Ship in free mode emits the stages

- **GIVEN** agent control and free mode are on, one file is staged
- **WHEN** an agent runs `ship.run message="add a" pr_title="Add a" pr_body="Why"`
- **THEN** `ship:progress` SHALL be emitted for `commit`, `push` and `pr` in that order with `ok: true`, and the result SHALL hold the PR info

#### Scenario: Ship asks while free mode is off

- **GIVEN** free mode is off
- **WHEN** an agent runs `ship.run pr_title="t" pr_body="b"` and the user answers Deny
- **THEN** the error reason SHALL be `confirmation_denied`, and no commit, push or PR SHALL be made

#### Scenario: Merge with an unknown strategy

- **WHEN** an agent runs `pr.merge workspace_id=W pr_number=7 strategy=fast`
- **THEN** the error reason SHALL be `invalid_args`

#### Scenario: Merge blocked by a conflict

- **GIVEN** `gh pr merge` reports that the PR is not mergeable
- **WHEN** an agent runs `pr.merge workspace_id=W pr_number=7` and the user answers Allow
- **THEN** the error reason SHALL be `failed` and the message SHALL hold `mergeable=false`

#### Scenario: Auto-merge asks

- **GIVEN** free mode is off
- **WHEN** an agent runs `pr.auto-merge pr_number=7`
- **THEN** the dialog SHALL open before `gh pr merge --auto` runs

#### Scenario: gh missing

- **GIVEN** `gh` is not in the PATH
- **WHEN** an agent runs `pr.list workspace_id=W`
- **THEN** the error reason SHALL be `gh_unavailable` and `pr.status` SHALL still return with `gh_available: false`

#### Scenario: Local squash merge reports a conflict

- **GIVEN** the session branch conflicts with `main`
- **WHEN** an agent runs `git.merge target_branch=main` and the user answers Allow
- **THEN** the result SHALL be `{"success":false,"conflict":true,...}` and the envelope SHALL be `"ok":true`

### Requirement: Cleanup of a merged session

`session.cleanup-merged` SHALL be destructive. It SHALL archive the session plans, remove the worktree and its branch, and delete the session row, as `cleanup_merged_session` does. It SHALL refuse the last root session of a workspace with the same error as the Tauri command. It SHALL need the Nergal window ready, checked before any dialog. After the backend cleanup it SHALL ask the window to run the same session-removed transition as the Git panel (close the tab, pick the next session). It SHALL return `{deleted, warnings, archived_plans_path}`.

#### Scenario: Cleanup after Allow

- **GIVEN** a merged session `S2` with a worktree and free mode off
- **WHEN** an agent runs `session.cleanup-merged session_id=S2` and the user answers Allow
- **THEN** the worktree directory SHALL not exist, the session row SHALL be gone, the tab of `S2` SHALL be closed, and the result SHALL hold `"deleted":true`

#### Scenario: Last root session is refused

- **GIVEN** `S0` is the only root session of its workspace
- **WHEN** an agent runs `session.cleanup-merged session_id=S0` in free mode
- **THEN** the error reason SHALL be `failed`, the message SHALL be the one `refuse_last_root_session` returns, and nothing SHALL be deleted

#### Scenario: Window not ready

- **GIVEN** the webview is not ready
- **WHEN** an agent runs `session.cleanup-merged session_id=S2`
- **THEN** the error reason SHALL be `frontend_unavailable`, no dialog SHALL open and the worktree SHALL still exist

#### Scenario: Worktree removal fails

- **GIVEN** the worktree reclaim fails
- **WHEN** an agent runs `session.cleanup-merged session_id=S2` in free mode
- **THEN** the error reason SHALL be `failed` and the session row SHALL still exist

### Requirement: Conflict commands

The registry SHALL hold `conflict.list`, `conflict.versions` (`path`), `conflict.resolve` (`path`, `merged`) and `conflict.prompt` (`path`, `ours`, `theirs`, `original_merged`, `intent?`, returns the resolve prompt text). `conflict.list` and `conflict.versions` and `conflict.prompt` SHALL be read-only. `conflict.resolve` SHALL be destructive, SHALL confine `path` to the session worktree as a file write, SHALL write the merged content, stage that same path and return the conflicted paths that remain.

#### Scenario: Resolve one conflicted file

- **GIVEN** a pending merge with conflicts in `a.txt` and `b.txt`, and free mode on
- **WHEN** an agent runs `conflict.resolve path=a.txt merged="ok\n"`
- **THEN** `a.txt` SHALL hold `ok`, SHALL be staged, and the result SHALL be `["b.txt"]`

#### Scenario: Resolve asks while free mode is off

- **GIVEN** free mode is off
- **WHEN** an agent runs `conflict.resolve path=a.txt merged="x"` and the user answers Deny
- **THEN** `a.txt` SHALL keep its conflict markers

#### Scenario: Path escape is refused

- **WHEN** an agent runs `conflict.resolve path=../outside.txt merged="x"` in free mode
- **THEN** the error reason SHALL be `path_denied` and no file SHALL be written

#### Scenario: Versions of a conflicted file

- **GIVEN** `a.txt` is conflicted
- **WHEN** an agent runs `conflict.versions path=a.txt`
- **THEN** the result SHALL hold the `ours`, `theirs` and `merged` texts

### Requirement: Plan commands

The registry SHALL hold `plan.get` (the current plan of the session: path, content, whether it has edits, whether a review is pending), `plan.list` (the plans of the session and the plan capability), `plan.load` (`path`, a plan file inside the plans directory the session resolves), `plan.save` (`content`), `plan.diff`, `plan.approve` and `plan.reject` (`feedback`, required, non-empty after trimming). `plan.get`, `plan.list` and `plan.diff` SHALL be read-only. `plan.save` and `plan.approve` SHALL be destructive. `plan.reject` SHALL NOT be destructive. `plan.approve` and `plan.reject` SHALL resolve the pending plan review of the session through the plan-review FIFO the hook registered, with the same decision payloads the panel sends, SHALL save a dirty edited plan first and SHALL send no decision when that save fails. They SHALL claim the FIFO atomically, so a panel decision and a ctl decision for one review cannot both be written. When no review is pending for the session they SHALL fail with `no_pending_review`. After a decision they SHALL emit `plan:decided` with `{session_id, approved}`. `plan.load` SHALL fail with `path_denied` for a path outside the plans directory.

#### Scenario: Approve a pending review

- **GIVEN** session `S1` waits on a plan review with FIFO `F` and free mode is off
- **WHEN** an agent runs `plan.approve session_id=S1` and the user answers Allow
- **THEN** the bytes `{"approved":true}` SHALL be written to `F`, the registration SHALL be gone, and `plan:decided` SHALL be emitted with `approved: true`

#### Scenario: Approve asks because it releases the human review

- **GIVEN** free mode is off
- **WHEN** an agent runs `plan.approve session_id=S1`
- **THEN** the dialog SHALL open and nothing SHALL be written to `F` before Allow

#### Scenario: Reject with feedback

- **GIVEN** session `S1` waits on a plan review
- **WHEN** an agent runs `plan.reject session_id=S1 feedback="split step 2"`
- **THEN** `F` SHALL receive `{"approved":false,"message":...}` whose message starts with `YOUR PLAN WAS NOT APPROVED.` and ends with `split step 2`, and no dialog SHALL open

#### Scenario: Reject without feedback

- **WHEN** an agent runs `plan.reject session_id=S1 feedback="  "`
- **THEN** the error reason SHALL be `invalid_args` and `F` SHALL receive nothing

#### Scenario: No review pending

- **GIVEN** session `S1` has no registered plan-review FIFO
- **WHEN** an agent runs `plan.reject session_id=S1 feedback="x"`
- **THEN** the error reason SHALL be `no_pending_review`

#### Scenario: Panel and ctl race for one review

- **GIVEN** one pending review
- **WHEN** the panel and `plan.reject` submit at the same time
- **THEN** exactly one decision SHALL be written, and the other caller SHALL get the no-pending-review error

#### Scenario: Edited plan that cannot be saved blocks the decision

- **GIVEN** the in-memory plan has edits and the plans directory is read-only
- **WHEN** an agent runs `plan.approve` and the user answers Allow
- **THEN** the error reason SHALL be `failed` and `F` SHALL receive nothing

#### Scenario: Save a plan

- **GIVEN** the session has a current plan and free mode is on
- **WHEN** an agent runs `plan.save content="# New\n"`
- **THEN** the plan file SHALL hold `# New` and the result SHALL name the path

#### Scenario: Load a plan from outside the plans directory

- **WHEN** an agent runs `plan.load path=/etc/hostname`
- **THEN** the error reason SHALL be `path_denied`

#### Scenario: Codex session has no plan review

- **GIVEN** the session runs an agent whose plan capability is not applicable
- **WHEN** an agent runs `plan.list`
- **THEN** the result SHALL hold `"capability":"NotApplicable"` and an empty plan list

### Requirement: Annotation commands

The registry SHALL hold `annotation.list` (`session_id`), `annotation.add` (`type` of `comment`, `replace`, `delete` or `insert`; `target`; `content`), `annotation.delete` (`id`), `annotation.clear` (`session_id`), `spec-annotation.list` (`spec_key`), `spec-annotation.add` (`spec_key`, `type`, `target`, `content`), `spec-annotation.delete` (`id`), `spec-annotation.clear` (`spec_key`) and `spec-annotation.counts` (`prefix`). `annotation.clear` and `spec-annotation.clear` SHALL be destructive. `annotation.list`, `spec-annotation.list` and `spec-annotation.counts` SHALL be read-only. Annotations added through ctl SHALL be global comments of the plan or spec: the command SHALL generate the `id` and SHALL store empty position metadata, as the panel does for a global comment. A `spec_key` SHALL have the form `<change>/<artifact path>`. A write SHALL emit `ctl:domain-changed` with the domain `annotations`.

#### Scenario: Add and list a plan annotation

- **WHEN** an agent runs `annotation.add session_id=S1 type=comment target="[global]" content="tighten step 3"` and then `annotation.list session_id=S1`
- **THEN** the list SHALL hold one row with that content, and `ctl:domain-changed` SHALL have been emitted with `{"domain":"annotations","session_id":"S1"}`

#### Scenario: Unknown annotation type

- **WHEN** an agent runs `annotation.add session_id=S1 type=shout target=x content=y`
- **THEN** the error reason SHALL be `invalid_args`

#### Scenario: Clear asks

- **GIVEN** `S1` has 3 annotations and free mode is off
- **WHEN** an agent runs `annotation.clear session_id=S1` and the user answers Deny
- **THEN** the 3 annotations SHALL remain

#### Scenario: Spec annotation counts by prefix

- **GIVEN** two annotations on `my-change/proposal.md` and one on `other/design.md`
- **WHEN** an agent runs `spec-annotation.counts prefix="my-change/"`
- **THEN** the result SHALL be `[["my-change/proposal.md",2]]`

#### Scenario: Delete one annotation

- **GIVEN** a spec annotation with id `A`
- **WHEN** an agent runs `spec-annotation.delete id=A`
- **THEN** `spec-annotation.list` for its key SHALL not hold `A`, and no dialog SHALL open

### Requirement: Task commands

The registry SHALL hold `task.list`, `task.clear-completed`, `task.delete` (`task_id`) and `task.delete-all`. `task.list` SHALL be read-only and SHALL return the visible tasks of the session. The three delete commands SHALL be destructive and SHALL tombstone tasks as the panel does, so a later task hydration does not bring them back. A write SHALL emit `ctl:domain-changed` with the domain `tasks`.

#### Scenario: Clear completed tasks

- **GIVEN** `S1` has 2 completed and 1 pending task, and free mode is on
- **WHEN** an agent runs `task.clear-completed`
- **THEN** `task.list` SHALL hold only the pending task

#### Scenario: Delete one task asks

- **GIVEN** free mode is off
- **WHEN** an agent runs `task.delete task_id=T1` and the user answers Allow
- **THEN** `task.list` SHALL not hold `T1`

#### Scenario: Cleared tasks do not return

- **GIVEN** `task.clear-completed` ran
- **WHEN** the hook pipeline hydrates the task store from the visible tasks
- **THEN** the cleared tasks SHALL stay deleted

### Requirement: OpenSpec commands

The registry SHALL hold `openspec.list` (the active, archived and master-spec entries of the session's OpenSpec directory), `openspec.read` (`change`, `path`), `openspec.write` (`change`, `path`, `content`) and `openspec.dirs` (`workspace_id`, the configured OpenSpec and plans directory overrides and their defaults). `openspec.list`, `openspec.read` and `openspec.dirs` SHALL be read-only. `openspec.write` SHALL be destructive. It SHALL refuse the change name `_master` and archived changes with the errors the Tauri command returns, SHALL create missing parent directories inside the change directory, and SHALL confine the target as defined for file commands, including when the OpenSpec directory override points outside the repository.

#### Scenario: Write a new spec file

- **GIVEN** an active change `x` and free mode on
- **WHEN** an agent runs `openspec.write change=x path=specs/cap/spec.md content="## ADDED Requirements\n"`
- **THEN** the file SHALL exist with that content under the change directory

#### Scenario: Write asks while free mode is off

- **GIVEN** free mode is off
- **WHEN** an agent runs `openspec.write change=x path=proposal.md content="y"` and the user answers Deny
- **THEN** `proposal.md` SHALL be unchanged

#### Scenario: Master specs are read-only

- **WHEN** an agent runs `openspec.write change=_master path=specs/a/spec.md content=x` in free mode
- **THEN** the error reason SHALL be `failed` with the message `master specs are read-only`

#### Scenario: Archived change is refused

- **GIVEN** change `old` exists only under `changes/archive/`
- **WHEN** an agent runs `openspec.write change=old path=proposal.md content=x` in free mode
- **THEN** the error reason SHALL be `failed` with the message `change not found or is archived`

#### Scenario: Traversal in the change name

- **WHEN** an agent runs `openspec.read change=../../.. path=x`
- **THEN** the error reason SHALL be `path_denied` and nothing SHALL be read

#### Scenario: Override directory points into Nergal's config

- **GIVEN** the workspace OpenSpec directory override is the Nergal config directory
- **WHEN** an agent runs `openspec.write change=x path=config.json content="{}"` in free mode
- **THEN** the error reason SHALL be `path_denied` and the config file SHALL be unchanged

#### Scenario: List the changes

- **GIVEN** one active change `a`, one archived change `b` and one master spec `s`
- **WHEN** an agent runs `openspec.list`
- **THEN** the result SHALL hold `a` with status `active`, `b` with status `archived` and a `_master` entry listing `s`

### Requirement: File commands

The registry SHALL hold `file.list` (`path`), `file.search` (`query`), `file.read` (`path`, `offset?`, `limit?`), `file.write` (`path`, `content`), `file.editors` and `file.open-in-editor` (`editor_id`, `path?`). `file.list`, `file.search`, `file.read` and `file.editors` SHALL be read-only. `file.write` SHALL be destructive. `file.list` SHALL skip dot entries, `file.search` SHALL match file names with the same skip list and result cap (500) as the file picker, and both SHALL return paths relative to the session root. `file.read` SHALL return at most 1 MiB of text per call with `truncated` and `next_offset`, and SHALL fail with `not_text` for a file that is not valid UTF-8. `file.write` SHALL fail with `too_large` above 2 MiB and SHALL create missing parent directories inside the root. `file.open-in-editor` SHALL accept only an editor id from `file.editors`, SHALL fail with `unknown_editor` otherwise and SHALL open the session root or the confined `path` in that editor. All path arguments SHALL pass the confinement requirement.

#### Scenario: Read inside the worktree

- **GIVEN** `src/main.rs` holds `fn main() {}`
- **WHEN** an agent runs `file.read path=src/main.rs`
- **THEN** the result SHALL hold the text, `"truncated":false`

#### Scenario: Read a large file in pages

- **GIVEN** a text file of 1.5 MiB
- **WHEN** an agent runs `file.read path=big.txt`, then `file.read path=big.txt offset=<next_offset>`
- **THEN** the first result SHALL hold 1 MiB with `"truncated":true`, and the second SHALL hold the rest with `"truncated":false`

#### Scenario: Binary file

- **WHEN** an agent runs `file.read path=logo.png`
- **THEN** the error reason SHALL be `not_text`

#### Scenario: Write asks while free mode is off

- **GIVEN** free mode is off
- **WHEN** an agent runs `file.write path=notes/new.md content="x"` and the user answers Allow
- **THEN** `notes/new.md` SHALL exist with `x`, and the parent directory SHALL have been created

#### Scenario: Write too large

- **WHEN** an agent runs `file.write path=a.txt content=<3 MiB>` in free mode
- **THEN** the error reason SHALL be `too_large` and `a.txt` SHALL be unchanged

#### Scenario: Search

- **GIVEN** files `src/Button.tsx` and `docs/button.md`, and `node_modules/x/button.js`
- **WHEN** an agent runs `file.search query=button`
- **THEN** the result SHALL hold the first two paths and not the third

#### Scenario: Open in an unknown editor

- **WHEN** an agent runs `file.open-in-editor editor_id=rm`
- **THEN** the error reason SHALL be `unknown_editor`, and no process SHALL start

#### Scenario: Open a file in an available editor

- **GIVEN** `file.editors` lists `code` as available
- **WHEN** an agent runs `file.open-in-editor editor_id=code path=src/main.rs`
- **THEN** the editor SHALL start with the session root and the absolute confined file path, and the result SHALL be `{"opened":true}`

### Requirement: Confinement of agent file access

Every `ctl` command that reads or writes a path given by the caller (`file.*`, `conflict.resolve`, `openspec.*`, `plan.load`) SHALL resolve it through the session path guard, so it SHALL reject a `..` component, SHALL canonicalize the target (or its nearest existing ancestor), and SHALL accept it only inside the canonical session root (for OpenSpec commands, the canonical OpenSpec directory). On top of that, the command SHALL reject with `path_denied` a target whose canonical path is inside a protected root: the Nergal config directory, the Nergal data directory (database, plans archive, deleted-branches record), the per-user IPC directory, `~/.claude`, `~/.codex`, `~/.config`, `~/.ssh` and `~/.gnupg`, and the sentinel `~/.nergal-active`. A write SHALL also be rejected with `path_denied` when any component of the target is `.git` (a repository directory, or the `.git` file of a worktree) or when the target resolves to a symlink whose canonical target breaks these rules. These rules SHALL apply to the canonical path, so a symlink inside the session root that points to a protected root SHALL be rejected on read and on write. The rules SHALL NOT change the behavior of the Tauri commands used by the webview.

#### Scenario: Symlink to the Nergal config directory

- **GIVEN** `proj/cfg` is a symlink to the Nergal config directory
- **WHEN** an agent runs `file.read path=cfg/config.json`
- **THEN** the error reason SHALL be `path_denied` and nothing SHALL be read

#### Scenario: Workspace is the home directory

- **GIVEN** the session root is the user's home directory
- **WHEN** an agent runs `file.write path=.ssh/authorized_keys content=x` in free mode
- **THEN** the error reason SHALL be `path_denied` and the file SHALL be unchanged

#### Scenario: Write inside .git is refused

- **WHEN** an agent runs `file.write path=.git/hooks/pre-commit content="#!/bin/sh"` in free mode
- **THEN** the error reason SHALL be `path_denied` and no hook file SHALL be created

#### Scenario: Reading a file next to .git is allowed

- **WHEN** an agent runs `file.read path=.gitignore`
- **THEN** the read SHALL succeed

#### Scenario: Absolute path inside the root

- **GIVEN** the session root is `R`
- **WHEN** an agent runs `file.read path=R/src/main.rs` (the absolute form)
- **THEN** the read SHALL succeed, as the file picker's absolute tab paths do

#### Scenario: Absolute path outside the root

- **WHEN** an agent runs `file.read path=/etc/passwd`
- **THEN** the error reason SHALL be `path_denied`

#### Scenario: Webview commands keep their behavior

- **GIVEN** the webview editor opens an absolute path inside the session root that is a dotfile
- **WHEN** it calls `write_file_content`
- **THEN** the write SHALL succeed as before

### Requirement: Global search and transcript read

The registry SHALL hold `search.global` and `session.transcript`. `search.global` SHALL take `{text, scopes?, case_sensitive?, titles_only?, max_results?, active_workspace_id?}` and SHALL run the same search engine and scope resolution as the global search command, with `scopes` defaulting to `[{"kind":"all"}]` and `max_results` limited to 1 to 200. It SHALL be read-only. `session.transcript` SHALL take `{session_id, tail?}` where `session_id` matches `^[A-Za-z0-9._-]{1,128}$`, SHALL read the JSONL transcript the same way the transcript viewer does, SHALL return the last `tail` entries (default 50, at most 500) with each entry's content cut to 8000 characters, and SHALL be read-only. A `session_id` with a path separator SHALL fail with `invalid_args` and SHALL read nothing.

#### Scenario: Search the workspace files

- **GIVEN** a workspace `W` with a file `README.md` that holds the word `deploy`
- **WHEN** an agent runs `search.global text=deploy scopes='[{"kind":"workspaceFiles","workspaceId":"W"}]'`
- **THEN** the result SHALL hold a hit for `README.md`

#### Scenario: Search is capped

- **WHEN** an agent runs `search.global text=a max_results=500`
- **THEN** the error reason SHALL be `invalid_args`

#### Scenario: Transcript tail

- **GIVEN** a transcript with 120 entries
- **WHEN** an agent runs `session.transcript session_id=abc tail=10`
- **THEN** the result SHALL hold the last 10 entries in order

#### Scenario: Transcript id with a separator

- **WHEN** an agent runs `session.transcript session_id=../x`
- **THEN** the error reason SHALL be `invalid_args` and no file SHALL be opened

### Requirement: Blocking work and result size

Every command of this change that runs `git`, `gh` or filesystem work SHALL run it off the async runtime on a blocking thread. Read-only commands SHALL time out after 60 seconds with `command_timeout`, and at most 8 of them SHALL run at once, so a hung `gh` call cannot exhaust the blocking pool; a ninth SHALL wait for a permit within the same 60 seconds. A command that changes state SHALL be awaited until the operation ends, SHALL NOT be abandoned at a timeout, and SHALL be logged when it ends, whether or not the CLI has stopped waiting. A CLI that stopped waiting (`client_timeout`) SHALL be told in the help text that the operation may have completed. A text field in a result SHALL be cut at 1 MiB with a `truncated: true` flag on the result. `git` SHALL run with `GIT_TERMINAL_PROMPT=0` and `gh` with `GH_PROMPT_DISABLED=1`.

#### Scenario: Read times out without blocking the daemon

- **GIVEN** `gh pr list` hangs
- **WHEN** an agent runs `pr.list workspace_id=W`
- **THEN** after 60 seconds the error reason SHALL be `command_timeout`, and another `nergal ctl help` call SHALL still answer in under 1 second

#### Scenario: The ninth read waits

- **GIVEN** 8 read commands hold a permit
- **WHEN** a ninth `git.status` starts
- **THEN** it SHALL start its git process only after one permit is released

#### Scenario: Mutating command survives the client timeout

- **GIVEN** `git.push` takes 5 seconds and the CLI runs with `--timeout 1`
- **WHEN** one second passes
- **THEN** the CLI SHALL exit with `client_timeout`, the push SHALL still finish, and one activity row for `git.push` SHALL be recorded with outcome `ok` when it ends

#### Scenario: No credential prompt

- **GIVEN** a remote that needs credentials and no credential helper
- **WHEN** an agent runs `git.push`
- **THEN** the command SHALL fail with `failed` within the git network timeout and SHALL NOT wait for input

#### Scenario: Large diff is cut

- **GIVEN** a file diff of 3 MiB
- **WHEN** an agent runs `git.diff file_path=big.txt`
- **THEN** the `diff_text` SHALL be 1 MiB long and the result SHALL hold `"truncated":true`

### Requirement: Open panels refresh after a ctl change

After a ctl command changes git, task, annotation or plan state, the backend SHALL emit `ctl:domain-changed` with `{domain, session_id?, workspace_id?}` where `domain` is `git`, `tasks`, `annotations`, `plans` or `branches`. The webview SHALL refresh the matching open panel for that session or workspace through the refresh path the panel already uses. After a plan decision the webview SHALL set the plan review state of the session to `idle` for an approval and to `submitted` for a rejection, as the panel does. A command that fails SHALL NOT emit the event.

#### Scenario: Git panel follows a ctl commit

- **GIVEN** the Git panel of `S1` is open with 1 staged file
- **WHEN** an agent runs `git.commit message="x"`
- **THEN** `ctl:domain-changed` SHALL be emitted with `{"domain":"git","session_id":"S1"}` and the panel SHALL show no staged file without a user action

#### Scenario: Failed command emits nothing

- **WHEN** `git.commit` fails because nothing is staged
- **THEN** no `ctl:domain-changed` SHALL be emitted

#### Scenario: Plan panel follows a ctl approval

- **GIVEN** the plan panel of `S1` shows `pending_review`
- **WHEN** an agent runs `plan.approve` and the user answers Allow
- **THEN** the plan review state of `S1` SHALL become `idle`

#### Scenario: Plan panel follows a ctl rejection

- **GIVEN** the plan panel of `S1` shows `pending_review`
- **WHEN** an agent runs `plan.reject feedback="x"`
- **THEN** the plan review state of `S1` SHALL become `submitted`

### Requirement: Coverage ledger rows of git, ship, plans, tasks and files

Every Tauri command and shortcut action that the coverage ledger listed as pending for FRI-689 SHALL be `covered` by a command of this change, `not_agent_facing` with a reason, or pending for FRI-688 when it only opens a view that `ui.action` covers. The global search command SHALL move from pending FRI-690 to covered by `search.global`. The legacy commands `approve_plan` and `reject_plan` have no frontend caller and write no decision, so they SHALL be `not_agent_facing` with that reason. `submit_plan_decision` SHALL be covered by `plan.approve`, and `get_plan`, `save_plan` and `diff_plan` by `plan.get`, `plan.save` and `plan.diff`. `enqueue_conflict_context`, `set_pending_annotations` and `watch_openspec_for_session` SHALL be `not_agent_facing` with a reason. `init_git_repo`, `set_workspace_openspec_dir` and `set_workspace_plans_dir` SHALL be pending for FRI-688. No entry SHALL name FRI-689 when this change is complete.

#### Scenario: No entry keeps FRI-689

- **WHEN** the test suite runs after this change
- **THEN** the ledger test SHALL fail if any entry is `pending` with the id `FRI-689`

#### Scenario: Covered names exist

- **WHEN** the test suite runs
- **THEN** every `covered` entry that names a command of this change SHALL be found in the registry

#### Scenario: Every command of this change backs a ledger row

- **WHEN** the test suite runs
- **THEN** every command of this change SHALL be named by at least one `covered` ledger row, so a registry entry without a Tauri or shortcut counterpart fails the test

#### Scenario: Legacy plan commands stay classified

- **WHEN** the test suite runs
- **THEN** `submit_plan_decision` SHALL be covered by `plan.approve`, `get_plan` by `plan.get`, `save_plan` by `plan.save` and `diff_plan` by `plan.diff`, and `approve_plan` and `reject_plan` SHALL be `not_agent_facing`
