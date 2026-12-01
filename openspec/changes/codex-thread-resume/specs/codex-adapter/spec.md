## REMOVED Requirements

### Requirement: Session resume via UUID from rollout filename

**Reason**: The rollout file does not exist 2 s after spawn: Codex writes it when the first turn starts. The real file name also embeds a timestamp before the UUID. No code ever persisted the id this way.

**Migration**: Replaced by "Nergal stores the Codex thread id from the rollout session_meta", "The rollout of a session is selected by launch kind" and "Resume invokes codex resume with the stored thread id".

## ADDED Requirements

### Requirement: Nergal stores the Codex thread id from the rollout session_meta

Nergal SHALL persist each Codex session's thread id in the session row's `agent_internal_session_id` column. The thread id SHALL be `payload.id` of the `session_meta` record (the first line) of the session's rollout, and SHALL be a valid UUID. Codex writes the rollout when the first turn starts, so the rollout tail SHALL keep looking for it while the session's event pump runs, with no fixed time limit. A thread id SHALL belong to at most one Nergal session: Nergal SHALL NOT persist a thread id that another session row already stores.

#### Scenario: A rollout created after the first turn is bound

- **GIVEN** a fresh Codex session S spawned at time T with cwd `/w`, and no rollout for it yet
- **WHEN** at T+90 s a rollout appears whose `session_meta` has `id` `0199a1b2-0000-7000-8000-000000000001`, `cwd` `/w`, timestamp T+1 s and no `parent_thread_id`
- **THEN** S's `agent_internal_session_id` SHALL be `0199a1b2-0000-7000-8000-000000000001`

#### Scenario: A thread id stored on another session is not taken

- **GIVEN** session row R stores thread id `U`, and S's tail selects the rollout whose `payload.id` is `U`
- **WHEN** the tail reports `U` for S
- **THEN** S's `agent_internal_session_id` SHALL stay unchanged and R SHALL still store `U`

#### Scenario: A malformed thread id is not stored

- **WHEN** the selected rollout's `session_meta` `payload.id` is `../x`
- **THEN** nothing SHALL be written to `agent_internal_session_id`

### Requirement: The rollout of a session is selected by launch kind

Only a root-thread rollout SHALL count: it is a user thread: its `session_meta` has no `parent_thread_id`, a `source` that is absent or a string, and a `thread_source` that is absent or `user` (subagent, review, compact and guardian threads fail one of these). Fresh launch: a root-thread rollout with the spawn cwd and a `session_meta.timestamp` not earlier than the spawn time minus 5 seconds. Resume by thread id `U`: the rollout whose `payload.id` is `U`, in any date directory. `continue` or `resume_pick`: the most recently modified root-thread rollout with the spawn cwd, modified after the spawn. On Linux, a fresh, `continue` or `resume_pick` candidate SHALL also be open in a process of the session's agent PTY tree; a candidate no such process holds SHALL be skipped, and when the open files cannot be read no fresh, `continue` or `resume_pick` candidate SHALL be selected on that attempt. Off Linux, among several fresh candidates the timestamp closest to the spawn time wins.

#### Scenario: An older conversation in the same cwd is not bound

- **GIVEN** a fresh Codex session S spawned at time T with cwd `/w`
- **WHEN** a rollout with `cwd` `/w` and `session_meta.timestamp` T-3600 s is appended at T+10 s
- **THEN** S's `agent_internal_session_id` SHALL stay empty

#### Scenario: A subagent rollout is not bound

- **GIVEN** a fresh Codex session S spawned at time T with cwd `/w`
- **WHEN** a rollout appears with `cwd` `/w`, timestamp T+20 s and `parent_thread_id` `0199a1b2-0000-7000-8000-000000000001`
- **THEN** S's `agent_internal_session_id` SHALL NOT be set from that rollout

#### Scenario: A Codex started outside the session in the same cwd is not bound

- **GIVEN** a fresh Codex session S spawned at time T with cwd `/w`, on Linux, that has not completed a turn
- **WHEN** at T+600 s a Codex process outside S's PTY tree creates and writes root-thread rollout `V` with `cwd` `/w` and timestamp T+600 s
- **THEN** S's `agent_internal_session_id` SHALL NOT be `V`

#### Scenario: A resumed session tails its own rollout

- **GIVEN** session S stores thread id `U`, and two root-thread rollouts with `cwd` `/w` exist, where `U`'s rollout has the older modification time
- **WHEN** S is resumed
- **THEN** the tail SHALL read the rollout whose `payload.id` is `U`, and S SHALL still store `U`

#### Scenario: A continued session binds the rollout it appends to

- **GIVEN** Codex session S without a stored thread id is reopened with `continue` at time T in cwd `/w`
- **WHEN** root-thread rollout `V` with `cwd` `/w` is modified at T+30 s, and another root-thread rollout with `cwd` `/w` was last modified at T-60 s
- **THEN** S's `agent_internal_session_id` SHALL be `V`

### Requirement: The rollout tail follows the session's agent PTY

Each launch of a Codex session SHALL start a rollout tail for that launch's kind, replacing a tail left by an earlier launch of the same session. A tail that has not found its rollout SHALL stop looking once the session's agent PTY is no longer live.

#### Scenario: A revive replaces the tail of the earlier launch

- **GIVEN** Codex session S was launched fresh, its tail never found a rollout, and S's PTY was closed
- **WHEN** S is launched again with `resume` and thread id `U`
- **THEN** a new tail SHALL select the rollout by thread id `U`, and the earlier tail SHALL be cancelled

#### Scenario: A closed session stops polling

- **GIVEN** a fresh Codex session S whose tail has not found a rollout
- **WHEN** S's agent PTY is closed
- **THEN** the tail SHALL stop within one polling interval and SHALL report no thread id afterwards

### Requirement: Resume invokes codex resume with the stored thread id

When a Codex session stores a thread id, its resume SHALL launch `codex resume <thread id>`.

#### Scenario: Resume invokes codex resume

- **GIVEN** Codex session S whose `agent_internal_session_id` is `0199a1b2-0000-7000-8000-000000000001`
- **WHEN** S is resumed in "continue" mode
- **THEN** `spawn(ctx)` SHALL return args `["--no-daemon", "resume", "0199a1b2-0000-7000-8000-000000000001"]`
