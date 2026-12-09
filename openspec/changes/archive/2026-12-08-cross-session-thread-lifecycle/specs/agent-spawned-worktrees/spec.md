## ADDED Requirements

### Requirement: A relayed message to a revived Codex session is delivered once its agent is ready

When the user approves a resume of a Codex session with a non-empty message, the system SHALL store that message (the human-edited text when the gate edited it) as one pending cross-session message from the requester to the target. It SHALL store it in the requester–target pair thread (reused, or reopened when closed, or created when none exists; see cross-session-messaging "Threads with per-message hop cap, dedup, and an inactivity deadline") and SHALL emit `crossmsg:new`. The stored message SHALL NOT be suppressed as a duplicate, even when the pair thread already holds a consumed message with the same body. The thread's deadline SHALL be at least the approval time plus a 7-day fallback until the message is consumed. It SHALL NOT queue a launch prompt for the Codex session. The message SHALL reach the session only through the cross-session wake, which pastes it once the agent is ready (see cross-session-messaging "A wake pastes only into a ready agent"); no completed turn is required. When storing fails, the approval SHALL fail and SHALL NOT launch. When a later approval step fails, the stored message SHALL be removed.

#### Scenario: Approval stores the message in the pair thread, not a launch prompt

- **GIVEN** a pending resume request from session R for inactive Codex session S with a stored thread id and message `revisa el PR`, and a closed thread T between R and S
- **WHEN** the user approves it
- **THEN** S SHALL have exactly one undelivered cross-session message, from R, with body `revisa el PR`, in thread T, and T SHALL be `active`
- **AND** no launch prompt SHALL be queued for S

#### Scenario: The edited text is stored

- **GIVEN** the same request, and the user edits the message to `revisa el PR 42` in the gate
- **WHEN** the user approves it
- **THEN** the stored message body SHALL be `revisa el PR 42`

#### Scenario: A body the session already consumed is relayed again

- **GIVEN** a pair thread between R and S that holds a consumed message from R with body `revisa el PR`
- **WHEN** the user approves a resume of S with the message `revisa el PR`
- **THEN** S SHALL have one new undelivered message with body `revisa el PR`

#### Scenario: The relay thread outlives a slow first turn

- **GIVEN** an approved Codex revive of S with a stored message from R at time 1000, and a cross-session deadline of 3600 s
- **WHEN** S becomes ready 7000 s after the approval and the wake delivers the message
- **THEN** the thread SHALL still be `active`, and S's reply with `send_to_session` in that thread SHALL be accepted

#### Scenario: A ready revived session receives the message before its first turn

- **GIVEN** an approved Codex revive of S with the stored message `revisa el PR` from R, and S's agent leading the foreground group in raw mode, not busy, with no completed turn
- **WHEN** the wake runs
- **THEN** one wake note naming R and containing `revisa el PR` SHALL be pasted, and the message SHALL be marked consumed

#### Scenario: Nothing is pasted while the revived session is not ready

- **GIVEN** an approved Codex revive of S with a stored message, and S's foreground group is the shell
- **WHEN** another session sends to S
- **THEN** the send status SHALL be `queued` and no text SHALL be written to S's PTY

## REMOVED Requirements

### Requirement: A relayed message to a revived Codex session waits for its first completed turn

**Reason**: The user removed the first-completed-turn rule from cross-session delivery (FRI-658, 2026-12-03): a message is pasted as soon as the agent is ready. The relay also moved from a new thread per relay to the pair thread.

**Migration**: Replaced by "A relayed message to a revived Codex session is delivered once its agent is ready". Nothing to migrate: relays stored by an older build are ordinary pending messages.
