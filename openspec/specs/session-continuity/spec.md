# session-continuity Specification

## Purpose
TBD - created by archiving change session-resume-by-id. Update Purpose after archive.

## Requirements

### Requirement: Only the top-level agent process writes session identity

For `SessionStart` and `Stop`, the hook CLI SHALL attach `agent_chain`: its ancestor processes from its parent upward (at most 16), each as `{ pid, claude }`, where `claude` marks a Claude Code executable, plus `agent_chain_complete`, true when the walk reached pid 1 or a process without a parent. The backend SHALL find the PTY shell pid of the event's session in the chain and count the runs of consecutive `claude: true` entries below it. The event is nested when that count is two or more. A complete chain without the shell pid is nested: the process does not descend from the session's PTY. An event without a valid chain, with an incomplete chain that lacks the shell pid, or whose session has no known shell pid, is top-level. Session identity writes (conversation id, `Stop` transcript marker, background tasks, last assistant message) SHALL run only for top-level events.

#### Scenario: Agent launched directly by the PTY shell

- **GIVEN** session `s1` whose PTY shell has pid `500`
- **WHEN** a `SessionStart` arrives with chain `[{901, claude}, {500, no}]`
- **THEN** the event SHALL be top-level

#### Scenario: Agent behind a wrapper script

- **GIVEN** session `s1` whose PTY shell has pid `500`
- **WHEN** a `SessionStart` arrives with chain `[{902, claude}, {650, no (bash wrapper)}, {500, no}]`
- **THEN** the event SHALL be top-level

#### Scenario: npx launcher counts as one agent

- **GIVEN** session `s1` whose PTY shell has pid `500`
- **WHEN** a `SessionStart` arrives with chain `[{903, claude (node)}, {700, claude (npx)}, {500, no}]`
- **THEN** the event SHALL be top-level

#### Scenario: Nested claude launched from a tool shell

- **GIVEN** session `s1` whose PTY shell has pid `500`
- **WHEN** a `SessionStart` arrives with chain `[{7400, claude}, {7310, no (tool shell)}, {901, claude}, {500, no}]`
- **THEN** the event SHALL be nested

#### Scenario: Detached process outside the session's PTY

- **GIVEN** session `s1` whose PTY shell has pid `500`
- **WHEN** a `SessionStart` arrives with chain `[{8800, claude}, {8700, no (tmux server)}, {1, no}]` and `agent_chain_complete = true`
- **THEN** the event SHALL be nested

#### Scenario: Truncated chain or no chain

- **WHEN** a `SessionStart` for `s1` arrives with an incomplete chain that does not contain the PTY shell pid, or with no chain
- **THEN** the event SHALL be top-level

#### Scenario: Malformed chain

- **WHEN** `agent_chain` is not an array of objects with an integer `pid` in the `u32` range and a boolean `claude`
- **THEN** the backend SHALL treat the chain as absent

#### Scenario: Nested Stop does not move the transcript marker

- **GIVEN** session `s1` with `session_transcripts.transcript_path = "/p/-repo/aaaa-1111.jsonl"`
- **WHEN** a nested `Stop` arrives for `s1` with `transcript_path = "/p/-repo/zzzz-9999.jsonl"`
- **THEN** `transcript_path` for `s1` SHALL stay `"/p/-repo/aaaa-1111.jsonl"`

### Requirement: Claude Code conversation id is recorded per session

On a top-level `SessionStart` event for a Claude Code session, the backend SHALL store the event's `session_id` in `sessions.agent_internal_session_id` (existing `TEXT NULL` column). A later top-level `SessionStart` with another id SHALL overwrite it. Other agents' sessions SHALL NOT be written.

#### Scenario: SessionStart records the conversation id

- **GIVEN** a Claude Code session row `s1` with `agent_internal_session_id = NULL`
- **WHEN** a top-level `SessionStart` event arrives with `nergal_session_id = "s1"` and `session_id = "aaaa-1111"`
- **THEN** `agent_internal_session_id` for `s1` SHALL be `"aaaa-1111"`

#### Scenario: A new conversation overwrites the id

- **GIVEN** session `s1` with `agent_internal_session_id = "aaaa-1111"`
- **WHEN** a top-level `SessionStart` event arrives with `nergal_session_id = "s1"` and `session_id = "bbbb-2222"` (after `/clear`)
- **THEN** `agent_internal_session_id` for `s1` SHALL be `"bbbb-2222"`

#### Scenario: Stop does not write the id

- **GIVEN** session `s1` with `agent_internal_session_id = "aaaa-1111"`
- **WHEN** a top-level `Stop` event arrives with `nergal_session_id = "s1"` and `session_id = "cccc-3333"`
- **THEN** `agent_internal_session_id` for `s1` SHALL stay `"aaaa-1111"`

#### Scenario: Another agent's session is not written

- **GIVEN** session `p1` whose `agent_id` is `"pi"` and `agent_internal_session_id = "pi-uuid"`
- **WHEN** a top-level `SessionStart` event arrives with `nergal_session_id = "p1"` and `session_id = "dddd-4444"`
- **THEN** `agent_internal_session_id` for `p1` SHALL stay `"pi-uuid"`

### Requirement: Claude Code sessions resume their own conversation

When a Claude Code session reopens in `continue` mode, the backend SHALL pick at most one conversation id and SHALL NOT pass the `continue` sentinel to the adapter. When `agent_internal_session_id` is set, it is the only candidate. When it is `NULL`, the only candidate is the file stem of `session_transcripts.transcript_path`. That candidate is dropped when an older session of the same workspace has the same `transcript_path` or that stem as its id, and when the transcript lives in the repo root's project directory and the session is not the oldest of its workspace. A candidate is used only when `<id>.jsonl` exists in a direct subdirectory of a Claude Code projects directory. Without a usable candidate the session starts a fresh conversation.

The projects directories are `$CLAUDE_CONFIG_DIR/projects` (or `~/.claude/projects`) and the grandparent directory of the stored `transcript_path`.

#### Scenario: Stored id with a transcript on disk

- **GIVEN** session `s1` with `agent_internal_session_id = "aaaa-1111"` and a file `<projects>/-repo/aaaa-1111.jsonl`
- **WHEN** `s1` is reopened in `continue` mode
- **THEN** the agent launch command SHALL contain `--resume aaaa-1111`

#### Scenario: Stored id after /clear without a transcript yet

- **GIVEN** session `s1` with `agent_internal_session_id = "bbbb-2222"`, no file `bbbb-2222.jsonl`, and `transcript_path` ending in `aaaa-1111.jsonl` that exists
- **WHEN** `s1` is reopened in `continue` mode
- **THEN** the launch command SHALL contain neither `--resume` nor `--continue`

#### Scenario: Legacy session falls back to its last Stop transcript

- **GIVEN** session `s2` with `agent_internal_session_id = NULL` and an existing `transcript_path = "<projects>/-repo--worktrees-x/bbbb-2222.jsonl"`
- **WHEN** `s2` is reopened in `continue` mode
- **THEN** the launch command SHALL contain `--resume bbbb-2222`

#### Scenario: A shared legacy transcript goes to the oldest session only

- **GIVEN** sessions `root` (created 100) and `extra` (created 200) in one workspace, both with `agent_internal_session_id = NULL` and the same existing `transcript_path` ending in `cccc-3333.jsonl`
- **WHEN** `extra` is reopened in `continue` mode
- **THEN** its launch command SHALL contain no resume flag
- **AND** reopening `root` SHALL produce `--resume cccc-3333`

#### Scenario: Legacy repo-root transcript stays with the oldest session

- **GIVEN** workspace `w` at `/repo` with sessions `root` (created 100) and `demoted` (created 200), and `demoted` has `agent_internal_session_id = NULL` and an existing `transcript_path = "<projects>/-repo/m1.jsonl"` that no other row references
- **WHEN** `demoted` is reopened in `continue` mode
- **THEN** its launch command SHALL contain no resume flag

#### Scenario: Ids with path characters are rejected

- **GIVEN** session `s1` with `agent_internal_session_id = "../x"`
- **WHEN** `s1` is reopened in `continue` mode
- **THEN** the launch command SHALL contain no resume flag

### Requirement: Lost worktree keeps the session and its conversation

At startup, for each session whose `worktree_path` directory does not exist, the backend SHALL set `worktree_path` and `worktree_branch` to `NULL` and SHALL keep `agent_internal_session_id` and the `session_transcripts` row. The backend SHALL keep the names of the sessions it demoted. The frontend SHALL fetch that list once after its listeners mount and SHALL show one toast that names the sessions. A second fetch SHALL return an empty list.

#### Scenario: Missing worktree becomes a repo-root session with its own id

- **GIVEN** session `s3` named "Fixes" with `worktree_path = "/repo/.worktrees/nergal/x"` (missing on disk) and `agent_internal_session_id = "eeee-5555"`
- **WHEN** the startup reconciliation runs
- **THEN** `worktree_path` and `worktree_branch` of `s3` SHALL be `NULL`
- **AND** `agent_internal_session_id` of `s3` SHALL be `"eeee-5555"`
- **AND** the first fetch of demoted sessions SHALL return `["Fixes"]` and the second SHALL return `[]`

#### Scenario: Present worktrees are untouched

- **GIVEN** every session's `worktree_path` exists on disk
- **WHEN** the startup reconciliation runs
- **THEN** no session row SHALL change and the fetch SHALL return `[]`

### Requirement: The last repo-root session of a workspace cannot be deleted

A repo-root session has `worktree_path = NULL`. `delete_session` and `cleanup_merged_session` SHALL refuse the only repo-root session of its workspace and SHALL change no row. Each SHALL check this before any side effect, and `delete_session` again under the lock that deletes the row. Every other session SHALL be deletable. The sidebar SHALL offer delete on a session when it is a worktree session or when its workspace lists more than one repo-root session. When the backend refuses a delete, the frontend SHALL reload the workspaces and show an error toast.

New sessions keep the current rule: the first session of a workspace is a repo-root session, and later sessions of a git workspace get a worktree.

#### Scenario: Deleting one of two repo-root sessions

- **GIVEN** workspace `w` with repo-root sessions `r1` and `r2`
- **WHEN** `delete_session(r2)` runs
- **THEN** `r2` SHALL be removed and `r1` SHALL remain

#### Scenario: Deleting the only repo-root session is refused

- **GIVEN** workspace `w` with repo-root session `r1` and worktree session `t1`
- **WHEN** `delete_session(r1)` runs
- **THEN** it SHALL return an error and `r1` SHALL remain

#### Scenario: Merged-PR cleanup keeps the only repo-root session

- **GIVEN** workspace `w` with repo-root session `r1` (on a feature branch whose PR was merged) and worktree session `t1`
- **WHEN** `cleanup_merged_session(r1)` runs
- **THEN** it SHALL return an error and `r1` SHALL remain

#### Scenario: Sidebar hides delete on the last repo-root session

- **GIVEN** workspace `w` with repo-root session `r1` and worktree session `t1`
- **WHEN** the sidebar renders `w`
- **THEN** the row of `r1` SHALL have no delete action and the row of `t1` SHALL have one

#### Scenario: Sidebar shows delete on a second repo-root session

- **GIVEN** workspace `w` with repo-root sessions `r1` and `r2`
- **WHEN** the sidebar renders `w`
- **THEN** both rows SHALL have a delete action

### Requirement: Deleting a worktree session drops its branch when it is safe

When `delete_session` removes a worktree session's directory, it SHALL delete the session's `worktree_branch` only when every commit of the branch is reachable from a remote-tracking ref or from the session's `merge_target` (or, when that is unset, the repo root's `HEAD`). A `git` failure while checking SHALL count as not safe. The deletion SHALL be a compare-and-delete on the commit it checked. Before deleting, the branch name, repository and old commit SHALL be appended to a durable record that is never truncated; if that append fails the branch SHALL be kept. A `branch_deleted` notice SHALL carry the restore command `git branch <name> <sha>`. A branch checked out in any worktree, or being rebased or bisected in one, SHALL be kept. A failure to check whether the branch exists SHALL keep it. Otherwise it SHALL keep the branch and return a `branch_kept` notice that names it. A branch that no longer exists is not an error. A session kept after a failed reclaim keeps its branch, and so does a session whose directory could not be removed.

`delete_session` SHALL return typed notices (`worktree_left` for a directory that stayed on disk, `branch_kept` for a kept branch, `branch_deleted` for a deleted branch). The frontend SHALL show `worktree_left` as an error toast titled "Worktree left on disk", `branch_kept` as an info toast titled "Branch kept", and `branch_deleted` as an info toast titled "Branch deleted" whose description contains the restore command.

#### Scenario: Pushed branch is deleted

- **GIVEN** a worktree session on branch `nergal/x` whose tip is also on `origin/nergal/x`
- **WHEN** the session is deleted
- **THEN** the local branch `nergal/x` SHALL no longer exist, a `branch_deleted` notice SHALL contain `git branch nergal/x <sha>`, and the durable record SHALL gain one line with the repository, `nergal/x` and `<sha>`

#### Scenario: Branch merged into the merge target is deleted

- **GIVEN** a worktree session on branch `nergal/y` with `merge_target = "dev"`, and every commit of `nergal/y` is an ancestor of `dev`
- **WHEN** the session is deleted
- **THEN** `nergal/y` SHALL no longer exist

#### Scenario: Branch with local-only commits is kept

- **GIVEN** a worktree session on branch `nergal/z` with one commit that is on no remote-tracking ref and not in its merge target
- **WHEN** the session is deleted
- **THEN** `nergal/z` SHALL still exist and a `branch_kept` notice SHALL name `nergal/z`

#### Scenario: Branch checked out somewhere is kept

- **GIVEN** a worktree session on branch `nergal/w` that is checked out in the repo root (or any other worktree)
- **WHEN** the session is deleted
- **THEN** `nergal/w` SHALL still exist and a `branch_kept` notice SHALL name it

#### Scenario: Unknown merge target is not safe

- **GIVEN** a worktree session with `merge_target = "gone"` (no such branch) and a branch with commits on no remote
- **WHEN** the session is deleted
- **THEN** the branch SHALL be kept

#### Scenario: Branch moved after the check

- **GIVEN** a branch checked at commit `A` that gains commit `B` before the delete
- **WHEN** the compare-and-delete runs against `A`
- **THEN** the branch SHALL be kept

### Requirement: A half-deleted worktree session is pending delete

A worktree session whose `worktree_path` is no longer a working git worktree SHALL be reported with `worktree_pending_delete = true` (computed on every workspace load, never persisted). It is not working when the `.git` entry is missing, or when `.git` is a file whose `gitdir:` target is missing or has no `HEAD` (a failed `git worktree remove --force` drops the registration in the main repository and can leave the `.git` file behind). A `.git` directory counts as working. The sidebar SHALL mark such a session. `start_claude_session` and `spawn_aux_shell` SHALL refuse to start anything for it, whatever path requested the launch, and `start_claude_session` SHALL also refuse a missing working directory. Selecting it SHALL show a panel that explains the worktree is half deleted, shows the manual remedy with the path, and offers only the delete action. A refused launch SHALL remove the empty terminal container and show an error toast.

#### Scenario: Pending delete is computed from disk

- **GIVEN** a session with `worktree_path = "<repo>/.worktrees/nergal/x"` where the directory exists without `.git`
- **WHEN** the workspaces are loaded
- **THEN** that session SHALL have `worktree_pending_delete = true`

#### Scenario: Removed directory is still pending

- **GIVEN** a session with `worktree_path = "<repo>/.worktrees/nergal/x"` where the directory no longer exists
- **WHEN** the workspaces are loaded
- **THEN** that session SHALL have `worktree_pending_delete = true`

#### Scenario: Dropped registration is pending

- **GIVEN** a session whose worktree directory still has a `.git` file, but the `gitdir:` directory it names no longer exists
- **WHEN** the workspaces are loaded
- **THEN** that session SHALL have `worktree_pending_delete = true`

#### Scenario: Healthy worktree is not pending

- **GIVEN** a session whose worktree directory contains a `.git` file whose `gitdir:` directory exists and has a `HEAD`
- **WHEN** the workspaces are loaded
- **THEN** that session SHALL have `worktree_pending_delete = false`

#### Scenario: Pending session never launches the agent

- **GIVEN** a session with `worktree_pending_delete = true`
- **WHEN** `start_claude_session` is called for it (sidebar, shortcut, resume modal, deep link or MCP)
- **THEN** it SHALL return an error and no agent SHALL start

### Requirement: Resume follows Claude Code continuations

A transcript holds conversation when it has at least one top-level row of type `user` or `assistant`; a transcript with only metadata rows (for example `ai-title` and `agent-name`) is a stub. When the stored conversation's transcript ends with a `continued-in` record whose `continuedInSessionId` is a valid conversation id with a transcript that holds conversation, the session SHALL resume that continuation instead, following a chain of continuations to its last link that holds conversation. A continuation that is a stub, is missing or has an invalid id, and a cycle, SHALL leave the resume on the last conversation reached that holds conversation. When the stored conversation's own transcript is a stub, the session SHALL resume its predecessor: the transcript in the same project directory whose last `continued-in` names the stored id, following predecessors until one holds conversation. When no predecessor exists, the session SHALL resume the stored id.

#### Scenario: Continued conversation resumes its continuation

- **GIVEN** a session whose stored conversation `A` ends with `continued-in` → `B`, and `B` has a transcript with a `user` row
- **WHEN** the session is launched in `continue` mode
- **THEN** it SHALL resume `B`

#### Scenario: A stub continuation is not followed

- **GIVEN** a session whose stored conversation `A` has `user` rows and ends with `continued-in` → `B`, and `B` has a transcript with only an `ai-title` row and an `agent-name` row
- **WHEN** the session is launched in `continue` mode
- **THEN** it SHALL resume `A`

#### Scenario: A stored stub resumes its predecessor

- **GIVEN** a session whose stored conversation is `B`, whose transcript has only metadata rows, and conversation `A` has `user` rows and ends with `continued-in` → `B`
- **WHEN** the session is launched in `continue` mode
- **THEN** it SHALL resume `A`

#### Scenario: A stored stub without a predecessor is kept

- **GIVEN** a session whose stored conversation `B` has a transcript with only metadata rows and no transcript names `B` in a `continued-in` record
- **WHEN** the session is launched in `continue` mode
- **THEN** it SHALL resume `B`

### Requirement: The fresh-session flag lasts for one launch

A session created in the current run starts its first agent terminal in `new` mode. The first launch SHALL remove the session from the fresh set, so every later launch of the same session uses `continue` mode, whether it is reopened from the sidebar, a shortcut, the resume modal, or after a refused delete.

#### Scenario: Reopening a session created in this run resumes it

- **GIVEN** a session created in the current run whose first terminal was started and then destroyed
- **WHEN** the user selects the session again
- **THEN** its terminal SHALL start in `continue` mode

### Requirement: Hook events are bound to the sending process's session

On Linux, the hook server SHALL walk the peer's ancestors to the nearest live session's PTY shell before processing an event. An event whose `nergal_session_id` differs from that session SHALL be rejected before any processing (no activity or mode update, identity write, drain, plan-review release or frontend emit), and the rejection SHALL be logged with a rate limit. On other targets the hook server SHALL keep today's behavior.

#### Scenario: A shared agent daemon's Stop is rejected

- **GIVEN** session `s1` whose PTY shell has pid `500`, with mode `running`
- **WHEN** a `Stop` naming `s1` arrives from a peer whose ancestors are `[sh 9100, codex app-server 121068, systemd --user 3108, init 1]`
- **THEN** the event SHALL be rejected, `s1` SHALL stay `running`, and no queued message SHALL be drained for `s1`

#### Scenario: A forged event without a chain is rejected

- **GIVEN** sessions `s1` (shell 500) and `s2` (shell 600)
- **WHEN** a `Stop` naming `s1`, with no `agent_chain`, arrives from a peer whose ancestors include shell 600
- **THEN** the event SHALL be rejected

#### Scenario: An event from the session's own tree is processed

- **GIVEN** session `s1` whose PTY shell has pid `500`
- **WHEN** a `PreToolUse` naming `s1` arrives from a peer whose ancestors are `[nergal 8001, codex 801, shell 500]`
- **THEN** the event SHALL be processed as today

#### Scenario: A reused peer pid is rejected

- **GIVEN** a connection accepted from pid 7 with start time 5
- **WHEN** a line arrives and pid 7 now has start time 6
- **THEN** the line SHALL be rejected

#### Scenario: A forged event for an ended session is rejected

- **GIVEN** live session `s2` (shell 600) and ended session `s1` with stored conversation id `aaaa`
- **WHEN** a `SessionStart` naming `s1` with conversation id `zzzz` arrives from a peer whose ancestors include shell 600
- **THEN** the event SHALL be rejected and `s1`'s conversation id SHALL stay `aaaa`

### Requirement: An event outside every session tree is rejected

On Linux, when the ancestor walk finds no live session, the hook server SHALL reject every event except a `SessionEnd` naming a session that is no longer live, which SHALL follow today's path.

#### Scenario: A late SessionEnd from a killed session keeps today's path

- **GIVEN** session `s1` whose PTY was killed and marked dead
- **WHEN** a `SessionEnd` naming `s1` arrives from its dying agent, whose shell no longer exists
- **THEN** the event SHALL be processed as today and `session:end` SHALL be emitted for `s1`

#### Scenario: A forger outside every session tree is rejected

- **GIVEN** ended session `s1` with stored conversation id `aaaa`
- **WHEN** a `SessionStart` naming `s1` with conversation id `zzzz` arrives from a peer reparented to `systemd --user`, with no live session shell among its ancestors
- **THEN** the event SHALL be rejected and `s1`'s conversation id SHALL stay `aaaa`

### Requirement: The hook server answers each line with a verdict

On every target and for every line it reads, including control messages such as `rescan_agents`, the hook server SHALL write a one-line verdict: `ack`, or `reject` for an event the binding refuses. On Linux it SHALL write the verdict after the ancestor walk and before processing the event.

#### Scenario: The ack follows the walk

- **WHEN** a hook peer exits right after it receives the ack
- **THEN** the event SHALL already be bound to its session and SHALL be processed

### Requirement: The hook CLI waits for the verdict

After writing its event, the hook CLI SHALL wait for the verdict for at most 250 ms. `nergal hook plan-review` SHALL exit at once printing nothing on `reject`; a non-blocking sender SHALL treat `reject` like `ack`.

#### Scenario: The CLI waits for the ack

- **WHEN** `nergal hook send` writes an event
- **THEN** it SHALL wait for the server's ack line before exiting, and SHALL exit after 250 ms if no ack arrives

#### Scenario: A rejected plan review does not block the CLI

- **GIVEN** a `PlanReview` event whose sender is not under any session's PTY shell (Claude Code inside `tmux`)
- **WHEN** the server rejects it
- **THEN** it SHALL answer `reject`, and `nergal hook plan-review` SHALL exit at once printing nothing instead of waiting on its FIFO

#### Scenario: A non-blocking sender treats a reject as an ack

- **WHEN** the server answers `reject` to `nergal hook send`
- **THEN** the sender SHALL exit successfully
