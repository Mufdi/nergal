## MODIFIED Requirements

### Requirement: request_session_resume revives an existing inactive session through the same gate

The system SHALL expose a `request_session_resume(session_id, message?)` MCP tool that requests reviving an existing, currently-inactive session (the natural complement to `send_to_session` refusing an inactive target: that session exists and was worked before but is not live now). It SHALL go through the SAME human gate as `create_worktree_session`, be gated by `agent_spawned_worktrees_enabled`, and be non-blocking (return `{ pending_request_id }`). It SHALL validate that the session exists (`unknown_session` otherwise) and is not already live (`already_live`, pointing to `send_to_session`). A resume request SHALL carry NO agent-chosen escalation inputs — it reuses the target session's own launch options. On approval the system SHALL resume the session in its existing worktree ("continue" mode, no new worktree created). If a `message` was given, the system SHALL deliver it to the revived session: as a labeled, advisory relayed first turn when the agent's resume takes a launch prompt, and as a pending cross-session message for a Codex session (see "A relayed message to a revived Codex session waits for its first completed turn"). To avoid pasting into a not-yet-ready prompt, the target SHALL be marked busy the instant it is approved, and delivery to it SHALL queue until its first idle from the moment its agent PTY is reserved (for a Codex session, until its first completed turn). Between the approval and that reservation the session is not live, so `send_to_session` to it SHALL return `inactive_target`; the frontend reserves the PTY right after the approval returns, so this window is short.

#### Scenario: Resume requests through the gate, never creates directly

- **WHEN** an agent calls `request_session_resume` for an existing inactive session
- **THEN** the system SHALL enqueue a pending resume request behind the human gate and return `{ pending_request_id }`, reviving nothing until the user approves

#### Scenario: Unknown or already-live target

- **WHEN** the target session does not exist, OR is already live
- **THEN** the tool SHALL return `unknown_session` (does not exist) or `already_live` (use `send_to_session` instead), enqueuing nothing

#### Scenario: Approved resume revives in place and delivers the message

- **WHEN** the user approves a resume whose target is a Claude Code session that still exists and is still not live
- **THEN** the session SHALL be resumed in its existing worktree (no new worktree), and any provided message SHALL be delivered to it as a labeled advisory relayed turn

#### Scenario: No new escalation surface

- **WHEN** the gate shows a resume request
- **THEN** it SHALL NOT present create-only escalation inputs (branch, agent, permission preset, startup_command) — a resume reuses the target's own launch options

#### Scenario: Send before the PTY reservation is refused, after it queues

- **GIVEN** the user approved a resume of session S and S is marked busy
- **WHEN** `send_to_session` targets S before its agent PTY is reserved, and again after the reservation
- **THEN** the first send SHALL return `inactive_target`, and the second SHALL return `queued`

## ADDED Requirements

### Requirement: A Codex session is revived only by its stored thread id

`request_session_resume` for a Codex session SHALL require a stored thread id (`agent_internal_session_id`). Without one it SHALL return status `not_revivable` with a hint that the session has no recorded Codex thread, and SHALL enqueue nothing. At approval, a Codex target without a stored thread id SHALL resolve as `failed` and SHALL NOT launch. Nergal SHALL NOT revive a Codex session for an agent request with `codex resume --last`.

#### Scenario: No stored thread id

- **GIVEN** inactive Codex session S whose `agent_internal_session_id` is empty
- **WHEN** an agent calls `request_session_resume` for S with message `hola`
- **THEN** the tool SHALL return status `not_revivable`, the gate SHALL hold no request for S, and no PTY SHALL be spawned

#### Scenario: Stored thread id resumes that thread

- **GIVEN** inactive Codex session S that stores thread id `0199a1b2-0000-7000-8000-000000000001`
- **WHEN** the user approves a `request_session_resume` request for S
- **THEN** S SHALL launch with args `["--no-daemon", "resume", "0199a1b2-0000-7000-8000-000000000001"]`

#### Scenario: Manual reopen without a thread id is unchanged

- **GIVEN** Codex session S without a stored thread id
- **WHEN** the user reopens S from the sidebar
- **THEN** S SHALL launch with args `["--no-daemon", "resume", "--last"]`

### Requirement: A relayed message to a revived Codex session waits for its first completed turn

When the user approves a resume of a Codex session with a non-empty message, the system SHALL store that message (the human-edited text when the gate edited it) as one pending cross-session message from the requester to the target. It SHALL use a new thread whose participants are the requester and the target, and SHALL emit `crossmsg:new`. The thread's normal deadline SHALL start when the message is consumed, not at approval; until then a 7-day fallback deadline applies. It SHALL NOT queue a launch prompt for the Codex session. The message SHALL reach the session only through the cross-session wake. When storing fails, the approval SHALL fail and SHALL NOT launch. When a later approval step fails, the stored thread and message SHALL be removed.

#### Scenario: Approval stores the message, not a launch prompt

- **GIVEN** a pending resume request from session R for inactive Codex session S with a stored thread id and message `revisa el PR`
- **WHEN** the user approves it
- **THEN** S SHALL have exactly one undelivered cross-session message, from R, with body `revisa el PR`, in a thread whose participants are R and S
- **AND** no launch prompt SHALL be queued for S

#### Scenario: The edited text is stored

- **GIVEN** the same request, and the user edits the message to `revisa el PR 42` in the gate
- **WHEN** the user approves it
- **THEN** the stored message body SHALL be `revisa el PR 42`

#### Scenario: The relay thread outlives a slow first turn

- **GIVEN** an approved Codex revive of S with a stored message from R, and a cross-session deadline of 1800 s
- **WHEN** S completes its first turn 3600 s after the approval and the wake delivers the message
- **THEN** the thread SHALL still be `active`, its deadline SHALL be the consume time plus 1800 s, and S's reply with `send_to_session` in that thread SHALL be accepted

#### Scenario: Nothing is pasted before the first turn

- **GIVEN** an approved Codex revive of S with a stored message, and S's agent PTY reserved
- **WHEN** another session sends to S before S completes a turn
- **THEN** the send status SHALL be `queued` and no text SHALL be written to S's PTY

#### Scenario: The first completed turn delivers it once

- **GIVEN** an approved Codex revive of S with the stored message `revisa el PR` from R
- **WHEN** S completes its first turn after the revive and the wake runs
- **THEN** one wake note naming R and containing `revisa el PR` SHALL be pasted, and the message SHALL be marked consumed

### Requirement: A Codex revive with a message needs cross-session messaging

Only the cross-session wake delivers a relayed message to a revived Codex session. So, when cross-session messaging is off, `request_session_resume` for a Codex session with a non-blank message SHALL return status `cross_session_disabled` and SHALL enqueue nothing. The approval SHALL check it again and resolve as `failed` without launching when cross-session messaging was turned off while the request waited.

#### Scenario: Message with cross-session messaging off

- **GIVEN** inactive Codex session S with a stored thread id, and cross-session messaging disabled
- **WHEN** an agent calls `request_session_resume` for S with message `hola`
- **THEN** the tool SHALL return status `cross_session_disabled` and the gate SHALL hold no request for S

#### Scenario: Cross-session messaging turned off while the request waits

- **GIVEN** a pending resume request with message `hola` for Codex session S, made while cross-session messaging was on
- **WHEN** the user turns cross-session messaging off and then approves the request
- **THEN** the request SHALL resolve as `failed`, no message SHALL be stored and S SHALL NOT launch

#### Scenario: No message with cross-session messaging off

- **GIVEN** inactive Codex session S with a stored thread id, and cross-session messaging disabled
- **WHEN** an agent calls `request_session_resume` for S without a message
- **THEN** the tool SHALL return status `pending`
