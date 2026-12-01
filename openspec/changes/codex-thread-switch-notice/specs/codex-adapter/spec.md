## ADDED Requirements

### Requirement: Nergal finds the thread a Codex session is working in

On Linux, after each Codex root-status change of a session, Nergal SHALL determine the session's working thread. It SHALL list the rollout files held open by the processes of the session's agent PTY tree and keep root threads (a user thread: no `parent_thread_id`, `source` absent or a string, `thread_source` absent or `user`, in `session_meta`). The working thread SHALL be the one whose file was modified last. The working directory SHALL be the `cwd` of the last `turn_context` record of that file, or its `session_meta.cwd` when it has none. At most one check SHALL run per session at a time; changes that arrive meanwhile SHALL fold into one rerun.

#### Scenario: The most recently written root thread is the working thread

- **GIVEN** session S's Codex process holds rollout `A` (modified at 100) and rollout `B` (modified at 200), both root threads
- **WHEN** the check runs
- **THEN** the working thread SHALL be `B`

#### Scenario: A subagent rollout is not the working thread

- **GIVEN** session S's Codex process holds root rollout `A` (modified at 100) and a rollout with `parent_thread_id` `A` (modified at 200)
- **WHEN** the check runs
- **THEN** the working thread SHALL be `A`

#### Scenario: The working directory is the last turn's cwd

- **GIVEN** the working thread's rollout has `session_meta.cwd` `/repo/.worktrees/nergal/s1` and its last `turn_context` has `cwd` `/data/codex-worktrees/ab12/repo`
- **WHEN** the check runs
- **THEN** the working directory SHALL be `/data/codex-worktrees/ab12/repo`

### Requirement: The session shows a notice while Codex works outside its thread or worktree

The check SHALL classify the session as `other_thread` when the working thread differs from the session's stored thread id, else as `outside_worktree` when the working directory is not the session's directory (its worktree, or the workspace root for a session without one) or below it, else as `ok`. It SHALL classify `ok` when the session has no stored thread id, when no root rollout is held, when Codex's clear report or the PTY end clears the root status, or off Linux. Nergal SHALL emit `session:codex-thread` with the session id, the state and the working directory when the state changes. The Codex session view SHALL show a notice with `role="alert"` and the yellow notice style while the state is `other_thread` or `outside_worktree`, and hide it for `ok`.

#### Scenario: A turn in another thread shows the notice

- **GIVEN** Codex session S stores thread id `T1`, and the user opens thread `T2` in Codex's agents view and runs a turn there
- **WHEN** the check runs after that turn's status change
- **THEN** the state SHALL be `other_thread` and S's view SHALL show the notice for another conversation

#### Scenario: A turn outside the worktree shows the notice

- **GIVEN** Codex session S stores thread id `T1`, S's worktree is `/repo/.worktrees/nergal/s1`, and the last `turn_context.cwd` of `T1` is `/data/codex-worktrees/ab12/repo`
- **WHEN** the check runs
- **THEN** the state SHALL be `outside_worktree` and the notice SHALL name `/data/codex-worktrees/ab12/repo`

#### Scenario: A subdirectory of the worktree is not outside

- **GIVEN** S's worktree is `/repo/.worktrees/nergal/s1` and the last `turn_context.cwd` of its own thread is `/repo/.worktrees/nergal/s1/app`
- **WHEN** the check runs
- **THEN** the state SHALL be `ok`

#### Scenario: A turn back on its own thread clears the notice

- **GIVEN** S shows the `other_thread` notice
- **WHEN** the user returns to thread `T1` in its worktree and runs a turn, and the check after that turn runs
- **THEN** the state SHALL be `ok` and the notice SHALL disappear

#### Scenario: Codex exiting clears the notice

- **GIVEN** S shows a notice
- **WHEN** Codex exits and its clear report is applied, even while its process still holds the rollout
- **THEN** the state SHALL be `ok` and the notice SHALL disappear

#### Scenario: A closed and revived session starts without a notice

- **GIVEN** S showed the `other_thread` notice and its PTY was closed
- **WHEN** S is revived and its first Codex status change is checked
- **THEN** the state SHALL be `ok` and `session:codex-thread` SHALL be emitted with `ok`

#### Scenario: A read-only view of another session's conversation changes nothing

- **GIVEN** S's state is `ok`, and the user opens in Codex a conversation that another Codex process owns (Codex shows it read-only)
- **WHEN** a status change triggers the check without any write by S's Codex process to another rollout
- **THEN** the state SHALL stay `ok`

#### Scenario: No stored thread id

- **GIVEN** Codex session S has no stored thread id yet
- **WHEN** the check runs
- **THEN** the state SHALL be `ok`

#### Scenario: Only Codex sessions show it

- **WHEN** the active session is a Claude Code session, or its state is `ok`
- **THEN** the notice SHALL NOT render
