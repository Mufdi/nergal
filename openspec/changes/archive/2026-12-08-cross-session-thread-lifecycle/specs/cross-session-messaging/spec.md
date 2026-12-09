## RENAMED Requirements

- FROM: `### Requirement: A completed turn records its owner`
- TO: `### Requirement: The agent owner is recorded when the agent starts or completes a turn`

- FROM: `### Requirement: Threads with per-message hop cap, dedup, and count/time budget`
- TO: `### Requirement: Threads with per-message hop cap, dedup, and an inactivity deadline`

## MODIFIED Requirements

### Requirement: Threads with per-message hop cap, dedup, and an inactivity deadline

A thread SHALL be `{ id, originator_session, participants, status, max_hops, msg_count, deadline_at, opened_at, summary, summarized_at, created_at }`; each message SHALL carry its own `depth` representing **reach**. `depth = sender_message_depth + (target is a new thread participant ? 1 : 0)`. The router SHALL bound **reach** by `max_hops`. A thread SHALL have no message-count cap. Every recorded message SHALL set `deadline_at = max(deadline_at, now + deadline_secs)` (default `deadline_secs` 3600). Dedup SHALL use `hash(from, to, normalize(body))` (`normalize` = trim + collapse whitespace) and SHALL compare only messages recorded at or after the thread's `opened_at`. The originator SHALL NOT block.

A `send_to_session` without `thread_id` SHALL reuse the most recently created thread whose participants are exactly the sender and the target, and SHALL reopen it when closed (`active`, new `deadline_at`, `opened_at = now`). A send that names a thread by `thread_id` SHALL reopen it when it is closed and the sender is a participant. On both paths, an `active` thread with `deadline_at <= now` SHALL be closed first, then reopened. Relayed messages stored for a revived session SHALL use the same pair lookup. A thread with three or more participants SHALL be reached only through its `thread_id`. Resolving, expiring, reopening or creating the thread, and recording the message, SHALL happen in one database transaction.

A close SHALL change a thread only while it is `active` and `deadline_at <= now`. A close that changes nothing SHALL emit nothing and SHALL request no summary.

#### Scenario: Two-party dialogue is not capped by reach

- **WHEN** A and B exchange many messages back and forth in thread T (no new participants)
- **THEN** reach SHALL stay constant and the exchange SHALL NOT hit `hop_limit_reached`

#### Scenario: Transitive reach within the cap

- **WHEN** A messages B, then B messages a new participant C in thread T at a reach within `max_hops`
- **THEN** the relay SHALL proceed and C SHALL receive the message tagged with thread T

#### Scenario: Reach cap exceeded

- **WHEN** a `send_to_session` to a new participant would make reach exceed `max_hops`
- **THEN** the tool SHALL return a structured "hop limit reached" error and SHALL NOT deliver

#### Scenario: Fan-out branches are independent

- **WHEN** B sends to two new participants C and D in the same thread
- **THEN** each branch's reach SHALL derive from B's message depth, not from a shared thread counter

#### Scenario: Duplicate is suppressed with a distinct status

- **WHEN** a `send_to_session` repeats a `dedup_key` already recorded in the thread since its `opened_at`
- **THEN** the tool SHALL return the distinct status `duplicate_suppressed` (NOT a delivered/queued shape) so the caller does not await a phantom reply

#### Scenario: Budget exhausted

- **GIVEN** an active thread T between A and B with 40 messages, the last one recorded 10 minutes ago
- **WHEN** A sends a 41st message to B
- **THEN** no budget SHALL be exhausted: the message SHALL be recorded in T, T SHALL stay `active`, and `deadline_at` SHALL be `now + 3600`

#### Scenario: Each message moves the deadline

- **GIVEN** thread T created at t=0 with `deadline_secs` 3600
- **WHEN** a message is recorded at t=3000
- **THEN** `deadline_at` SHALL be 6600, and the sweeper SHALL NOT close T at t=3600

#### Scenario: Deadline closes an idle thread via active sweep

- **WHEN** a thread reaches its `deadline_at` while no further `send_to_session` occurs
- **THEN** an active daemon sweep SHALL close the thread and notify the user (the deadline SHALL NOT be evaluated only lazily on the next send)

#### Scenario: The same pair reopens its closed thread

- **GIVEN** a closed thread T whose participants are exactly A and B, and no newer thread between them
- **WHEN** A calls `send_to_session` to B without `thread_id`
- **THEN** the message SHALL be recorded in T, T SHALL become `active` with `deadline_at = now + 3600` and `opened_at = now`, and no new thread SHALL be created

#### Scenario: The same body after a reopen is delivered

- **GIVEN** thread T between A and B holding the message "ok" from A recorded before T's latest `opened_at`
- **WHEN** A sends "ok" to B again
- **THEN** the message SHALL be recorded and delivered, not `duplicate_suppressed`

#### Scenario: An active pair thread is reused

- **GIVEN** an active thread T between A and B
- **WHEN** B calls `send_to_session` to A without `thread_id`
- **THEN** the message SHALL be recorded in T

#### Scenario: A first message between a pair creates a thread

- **GIVEN** no thread whose participants are exactly A and C
- **WHEN** A calls `send_to_session` to C without `thread_id`
- **THEN** a new thread SHALL be created with participants A and C

#### Scenario: Concurrent first messages create one thread

- **GIVEN** no thread between A and B
- **WHEN** A sends to B and B sends to A at the same time
- **THEN** exactly one thread with participants A and B SHALL exist, holding both messages

#### Scenario: A three-party thread is not reused by pair lookup

- **GIVEN** a thread T3 with participants A, B and C, and no thread with exactly A and B
- **WHEN** A calls `send_to_session` to B without `thread_id`
- **THEN** a new thread with participants A and B SHALL be created, and T3 SHALL NOT change

#### Scenario: The send path closes an expired thread before it reopens it

- **GIVEN** an `active` thread T between A and B with `deadline_at` 60 seconds in the past, not yet closed by the sweeper
- **WHEN** A sends to B
- **THEN** T SHALL be closed with the sweeper's close effects (a summary request included), then reopened, and the message SHALL be recorded in T

#### Scenario: A reply by thread_id to a closed thread reopens it

- **GIVEN** a closed thread T between A and B, and a wake note in B that names T
- **WHEN** B calls `send_to_session(to=A, thread_id=T)`
- **THEN** T SHALL become `active`, the message SHALL be recorded in T and the result SHALL NOT be `thread_closed`

#### Scenario: A three-party thread reopens by thread_id

- **GIVEN** a closed thread T3 with participants A, B and C
- **WHEN** C calls `send_to_session(to=A, thread_id=T3)`
- **THEN** T3 SHALL become `active` and the message SHALL be recorded in T3

#### Scenario: A pending relay keeps its thread open

- **GIVEN** a pair thread T with an unconsumed relayed message and `deadline_at` 6 days ahead
- **WHEN** a normal message is recorded in T
- **THEN** `deadline_at` SHALL stay 6 days ahead

#### Scenario: A sweep does not close a thread a send just extended

- **GIVEN** the sweeper listed thread T as expired, and a send to T then set `deadline_at = now + 3600`
- **WHEN** the sweeper closes T
- **THEN** T SHALL stay `active`, no `crossmsg:thread-closed` SHALL be emitted and no summary SHALL be requested

### Requirement: list_threads tool

The system SHALL expose a `list_threads` MCP tool returning the threads the caller participates in, with their status, participants and summary. The summary SHALL be `null` when the thread has none yet.

#### Scenario: Enumerate the caller's threads

- **WHEN** an agent calls `list_threads`
- **THEN** the tool SHALL return the threads the caller participates in, with their status, participants and summary

#### Scenario: A thread without a summary

- **GIVEN** an active thread that never closed
- **WHEN** an agent calls `list_threads`
- **THEN** that thread's `summary` SHALL be `null`

### Requirement: Codex root status counts only while Codex leads the terminal

Codex reports its root status with OSC 7501 without ever sending the query. For a Codex session, an unsolicited OSC 7501 report SHALL apply only while the PTY's foreground process group is not the shell's group and its leader executable file name is `codex` or starts with `codex-`. The check SHALL run for each report and SHALL NOT arm the PTY. Claude Code keeps the rule that reports apply once its query was seen.

#### Scenario: A Codex turn end shows done and enables the wake

- **GIVEN** a Codex session whose process leads the foreground group and whose root status is `working`
- **WHEN** the report `state=done:app=codex` arrives without any query
- **THEN** the root status SHALL become `done`, the session indicator SHALL show done, and a queued message SHALL be able to wake the session

#### Scenario: A report from another program is ignored

- **GIVEN** a Codex session whose agent exited, so the shell (or `cat`) is in the foreground
- **WHEN** a report `state=done:app=codex` is printed in that PTY
- **THEN** the root status SHALL NOT change

#### Scenario: A first idle report records no turn owner

- **GIVEN** a Codex session whose process leads the foreground group, in raw mode, with a queued message
- **WHEN** its first report is `state=idle:app=codex` and the settle window passes
- **THEN** the root status SHALL become `idle`, the Codex leader SHALL be the agent owner without a completed turn, and the wake note SHALL be pasted and submitted

### Requirement: A wake pastes only into a ready agent

Right before a wake note is pasted, the system SHALL check that the leader of the PTY's foreground process group is the session's agent owner (same pid and start time; see "The agent owner is recorded when the agent starts or completes a turn") and that the terminal is in non-canonical mode. A completed turn SHALL NOT be required. Startup and resume dialogs SHALL be protected by the busy rule (root status `blocked`, or hook mode `running` without a root status). When a check fails, or on a Unix target (Linux, macOS) a value cannot be read, nothing SHALL be written and the messages SHALL stay queued. On targets without process groups (Windows) a live, not busy session with a recorded owner marker SHALL allow the paste.

#### Scenario: Shell in the foreground

- **GIVEN** an idle target whose PTY foreground process group is its shell (pid 500)
- **WHEN** a drain runs for it
- **THEN** no text SHALL be written to its PTY and its messages SHALL stay queued

#### Scenario: Terminal still canonical

- **GIVEN** an idle target with its agent owner in the foreground and `ICANON` set
- **WHEN** a drain runs for it
- **THEN** no text SHALL be written to its PTY

#### Scenario: Agent ready

- **GIVEN** an idle target whose agent owner (pid 801) is in the foreground and `ICANON` clear
- **WHEN** a drain runs for it
- **THEN** the wake note SHALL be pasted and submitted

#### Scenario: A resumed session receives a message before its first turn

- **GIVEN** a Claude Code session resumed by the user, waiting at its prompt with no completed turn in this process, its owner (pid 801) recorded at `SessionStart`, root status `idle`, pid 801 in the foreground and `ICANON` clear
- **WHEN** another session calls `send_to_session` to it and the settle window passes
- **THEN** the wake note SHALL be pasted and submitted without any user input in that session

#### Scenario: A resumed session at a startup dialog withholds the wake

- **GIVEN** a resumed Claude Code session showing a startup dialog with root status `blocked`, its owner in the foreground and `ICANON` clear
- **WHEN** another session calls `send_to_session` to it
- **THEN** the status SHALL be `queued` and nothing SHALL be written to its PTY

#### Scenario: Another program in the foreground

- **GIVEN** a session whose agent owner (pid 801) exited and whose user runs `vim` (group 950, raw mode) in that PTY
- **WHEN** a drain runs for it
- **THEN** no text SHALL be written to its PTY

#### Scenario: A claude command after the agent was killed is not the owner

- **GIVEN** a Claude Code session whose owner pid 801 was killed with SIGKILL (no `SessionEnd`)
- **WHEN** the user runs `claude doctor` (pid 960, no hook and no OSC query) and a wake is evaluated
- **THEN** nothing SHALL be written

#### Scenario: A suspended and resumed agent still receives wakes

- **GIVEN** a Claude Code session whose owner pid 801 was suspended with Ctrl+Z while a message is queued, and resumed with `fg`
- **WHEN** a wake is evaluated with pid 801 back in the foreground, `ICANON` clear and the session not busy
- **THEN** the wake note SHALL be pasted and submitted

### Requirement: On Linux a wake is withheld while another process may hold the terminal

On Linux the system SHALL also withhold a wake when the foreground group leader's start time differs from the one recorded with the owner, when any process of the foreground group other than the owner's recorded pids has its stdin on the session's PTY slave, or when `/proc` cannot be read. This check SHALL run only when the wake is evaluated.

#### Scenario: An editor opened by the agent holds the terminal

- **GIVEN** an idle target with its owner (pid 801) in the foreground group, `ICANON` clear, and a child `$EDITOR` (pid 802) in the same group whose stdin is the session's PTY slave
- **WHEN** a drain runs for it on Linux
- **THEN** no text SHALL be written to its PTY and its messages SHALL stay queued

#### Scenario: A recycled leader pid is not the agent

- **GIVEN** a recorded owner whose group leader start time is 10 and a process now holding that pid with start time 11
- **WHEN** a drain runs for it on Linux
- **THEN** no text SHALL be written to its PTY

#### Scenario: Unreadable proc withholds the wake

- **GIVEN** an idle target with its owner in the foreground and `ICANON` clear, and `/proc/<pid>/fd/0` of a group member cannot be read
- **WHEN** a drain runs for it on Linux
- **THEN** no text SHALL be written to its PTY

### Requirement: A withheld wake is retried by a readiness poll

While a session is live, not busy and has queued messages, a readiness poll SHALL re-check the wake conditions with backoff and SHALL drain on the first ready check. A send that leaves a message `queued` for a live, not busy target SHALL schedule that poll. Polling SHALL stop when the session is no longer live, becomes busy, or has no queued message.

#### Scenario: The poll delivers once the agent is ready

- **GIVEN** a withheld wake for a live idle target with queued messages
- **WHEN** a later poll finds the agent ready
- **THEN** that poll SHALL paste the wake note, and polling SHALL stop when the session is no longer live, no longer idle, or has no queued message

#### Scenario: A queued send schedules the poll

- **GIVEN** a live, not busy target whose terminal is still canonical
- **WHEN** another session calls `send_to_session` to it and the result is `queued`
- **THEN** a readiness poll SHALL be scheduled for the target

### Requirement: The agent owner is recorded when the agent starts or completes a turn

The system SHALL record, per live PTY, the agent owner: the leader pid and start time of the agent's foreground process group, plus the group's pids, never the shell's group. It SHALL record it on a top-level `SessionStart` and a top-level `Stop` (from the hook's ancestor that leads the foreground group, on Linux), when Claude Code sends the OSC 7501 query, and on a trusted Codex report or root status turn end (foreground leader). A record with a different leader SHALL replace the previous owner; a record with the same leader SHALL keep the union of the recorded pids. Targets without process groups SHALL record a marker without a group. The record SHALL be cleared when the PTY stops being live.

#### Scenario: An agent relaunched in the same PTY

- **GIVEN** a session whose owner 801 exited, and the user starts the agent again (group 960) in that PTY
- **WHEN** the new agent's top-level `SessionStart` arrives
- **THEN** group 960 SHALL become the owner, and a message sent before its first turn SHALL be delivered once it is ready

#### Scenario: The shell's group never becomes the turn owner

- **GIVEN** a session whose agent sent `Stop` and quit before the server read the foreground group, so the shell (pid 500) is in the foreground
- **WHEN** the `Stop` is processed
- **THEN** no owner SHALL be recorded, and a later drain SHALL write nothing

#### Scenario: A first idle report is not a turn

- **GIVEN** a Claude Code session whose owner was recorded at `SessionStart`
- **WHEN** its first OSC 7501 report is `idle`
- **THEN** the owner SHALL stay the one recorded at `SessionStart`

#### Scenario: A Claude Code run without the OSC query still gets an owner

- **GIVEN** a Claude Code session whose agent never sends the OSC 7501 query
- **WHEN** its top-level `SessionStart` arrives with the agent (pid 801) leading the foreground group
- **THEN** pid 801 SHALL become the owner

## ADDED Requirements

### Requirement: A closed thread gets a summary

When a close changes a thread, the system SHALL ask the session summarizer, in the background, for a summary built from the previous `summary` and the messages after `summarized_at` up to the newest message at close time. Success SHALL store `summary` and move `summarized_at` to that newest message. Failure SHALL change nothing. The request SHALL use the global summary backend and SHALL be skipped while cross-session messaging is disabled, when the summary backend is `Off` for any participant's project, or when a participant's project cannot be resolved.

#### Scenario: First close summarizes all messages

- **GIVEN** thread T with 5 messages, no `summary` and no `summarized_at`
- **WHEN** T closes
- **THEN** the summarizer SHALL receive the 5 messages and no previous summary, and T SHALL store the result with `summarized_at` equal to the newest message's `created_at`

#### Scenario: A reopened thread summarizes only new messages

- **GIVEN** thread T with summary S1 and `summarized_at` 1000, reopened, with 3 messages recorded after 1000
- **WHEN** T closes again
- **THEN** the summarizer SHALL receive S1 and only those 3 messages

#### Scenario: A message recorded after the close is left for the next summary

- **GIVEN** thread T closed at send time with newest message at 2000, and the reopening message recorded at 2001 before the summary request reads the thread
- **WHEN** the summary request runs
- **THEN** it SHALL read messages up to 2000 only, and `summarized_at` SHALL become 2000

#### Scenario: A failed summary is retried on the next close

- **GIVEN** thread T with summary S1, `summarized_at` 1000, and a summarizer that fails
- **WHEN** T closes
- **THEN** T SHALL keep S1 and `summarized_at` 1000

#### Scenario: Summaries respect the summary opt-in

- **GIVEN** cross-session messaging enabled and the summary backend `Off`
- **WHEN** a thread closes
- **THEN** no summary request SHALL run

#### Scenario: Summaries are off with the feature

- **GIVEN** cross-session messaging disabled
- **WHEN** a thread would close
- **THEN** no summary request SHALL run

#### Scenario: A thread summary runs only on a tool-free backend

- **GIVEN** summaries enabled for every participant's project, and the summary backend is the agent CLI with agent command `codex` (or any command that is not `claude`)
- **WHEN** a thread closes
- **THEN** no summarizer SHALL run, the thread SHALL keep its previous `summary`, and `summarized_at` SHALL not change

#### Scenario: A Claude Code thread summary runs without tools

- **GIVEN** the summary backend is the agent CLI with agent command `claude`
- **WHEN** a thread summary runs
- **THEN** the summarizer SHALL be started with no built-in tools, no MCP servers, no session file, and an empty temporary working directory

### Requirement: An unprocessed delivery is requeued when its agent is gone

On targets with process groups (Linux, macOS), a message the target agent did not act on SHALL never stay consumed; a duplicate delivery is acceptable. Each consumption SHALL be noted under the owner it was decided for, or under an explicit no-owner key, and cleared as "A note clears when the turn that processed it ends" says. Notes SHALL be requeued when their owner is replaced or gone (PTY end, disarming `SessionEnd` from that owner, failed start-time check in the sweep); no-owner notes when any owner is recorded or the PTY ends.

#### Scenario: Session dies before acting on a wake

- **GIVEN** owner 801 of session B consumed message M after its last turn end
- **WHEN** B's PTY ends
- **THEN** M's `agent_consumed_at` SHALL be cleared

#### Scenario: A processed message stays consumed

- **GIVEN** owner 801 of session B consumed message M, then sent a top-level `Stop`
- **WHEN** B's PTY ends
- **THEN** M's `agent_consumed_at` SHALL stay set

#### Scenario: A drain in the same second as Stop is still tracked

- **GIVEN** a top-level `Stop` of owner 801 at second 1000 that triggers a drain consuming message M at second 1000
- **WHEN** B's PTY ends before owner 801's next turn end
- **THEN** M's `agent_consumed_at` SHALL be cleared

#### Scenario: An agent killed with SIGKILL and relaunched receives the message again

- **GIVEN** owner 801 of session B consumed message M, then was killed with SIGKILL (no `SessionEnd`)
- **WHEN** the user relaunches the agent in the same shell and its `SessionStart` records owner 960
- **THEN** M's `agent_consumed_at` SHALL be cleared, and owner 960's first turn end SHALL NOT mark M processed

#### Scenario: A dead owner is found by the sweep

- **GIVEN** owner 801 of session B consumed message M, then crashed, and no new agent starts
- **WHEN** the deadline sweep runs and pid 801 no longer has start time of owner 801
- **THEN** M's `agent_consumed_at` SHALL be cleared

#### Scenario: A background agent completion is not a turn end

- **GIVEN** owner 801 consumed message M while a background agent was running
- **WHEN** the background agent's `agent_completed` arrives and then owner 801 is killed before its turn ends
- **THEN** M's `agent_consumed_at` SHALL be cleared

#### Scenario: A wake decided before SessionEnd and settled after it is requeued

- **GIVEN** a wake decided for owner 801, and a disarming `SessionEnd` that clears owner 801 before the submit settles
- **WHEN** the submit settles and M is marked consumed
- **THEN** M's `agent_consumed_at` SHALL be cleared at once

#### Scenario: History from before this PTY is never requeued

- **GIVEN** session B with message M1 consumed under an owner of an earlier PTY and message M2 consumed under the current owner after its last turn end
- **WHEN** B's PTY ends
- **THEN** only M2's `agent_consumed_at` SHALL be cleared

#### Scenario: A note taken after the turn started is kept by a late turn end

- **GIVEN** Claude Code owner 801 whose hook `Stop` of turn N ran, a wake that consumed M2 and started turn N+1, and the root status turn end of N applied after M2 was noted
- **WHEN** owner 801 is killed before turn N+1 ends
- **THEN** M2's `agent_consumed_at` SHALL be cleared

#### Scenario: A consumption before any owner is recorded

- **GIVEN** session B with no recorded owner, whose agent consumed M through `read_messages`
- **WHEN** B's agent is killed and the PTY ends
- **THEN** M's `agent_consumed_at` SHALL be cleared

#### Scenario: A late SessionEnd does not end the new owner

- **GIVEN** session B whose new agent (owner 960) recorded its owner at `SessionStart`, and a disarming `SessionEnd` from the previous process (801) handled afterwards
- **WHEN** the late `SessionEnd` is processed
- **THEN** owner 960 SHALL stay recorded and its notes SHALL stay noted

#### Scenario: A clear does not requeue

- **GIVEN** owner 801 of session B consumed message M after its last turn end
- **WHEN** a `SessionEnd` with reason `clear` arrives for B
- **THEN** M's `agent_consumed_at` SHALL stay set

#### Scenario: The requeued message is delivered after resume

- **GIVEN** message M to B requeued when B's owner was gone
- **WHEN** B is resumed and its agent is ready
- **THEN** M SHALL be delivered in a wake note

### Requirement: A note clears when the turn that processed it ends

Each owner SHALL count its turns on one ordered stream: hook `UserPromptSubmit` and top-level `Stop` for Claude Code; root status Working and its turn end for Codex. A note SHALL record the turn that processes it: for a wake, the first turn that starts after the wake was decided (the wake's own prompt); for `read_messages`, the turn in progress. A turn end SHALL clear the owner's notes whose processing turn is that turn or an earlier one. Turn ends from the other stream, and `agent_completed`, SHALL clear nothing.

#### Scenario: A wake processed by the turn its prompt started stays consumed

- **GIVEN** Claude Code owner 801 at turn 4, whose wake for message M was decided after `Stop` of turn 4, then `UserPromptSubmit` started turn 5, then the submit settled and M was noted
- **WHEN** the top-level `Stop` of turn 5 arrives and then B's PTY ends
- **THEN** M's `agent_consumed_at` SHALL stay set

#### Scenario: A message read during a turn stays consumed after that turn ends

- **GIVEN** Claude Code owner 801 in turn 3, whose agent consumed M through `read_messages`
- **WHEN** the top-level `Stop` of turn 3 arrives and then B's PTY ends
- **THEN** M's `agent_consumed_at` SHALL stay set

#### Scenario: A Codex wake clears at its own turn end

- **GIVEN** Codex owner 960 idle after turn 2, whose wake for M was decided, then the root status reported Working (turn 3), then M was noted
- **WHEN** the root status reports the end of turn 3 and then the PTY ends
- **THEN** M's `agent_consumed_at` SHALL stay set

#### Scenario: Wake checks with nothing to deliver do not delay a later note's clear

- **GIVEN** Claude Code owner 801 idle at turn 0, and three idle wake checks for B that found no pending message
- **WHEN** message M arrives, its wake is pasted and submitted, `UserPromptSubmit` starts turn 1, the top-level `Stop` of turn 1 arrives, and then B's tab is closed
- **THEN** M's `agent_consumed_at` SHALL stay set and M SHALL NOT be pasted when B is opened again

#### Scenario: A wake that failed gives its processing turn back

- **GIVEN** Claude Code owner 801 idle at turn 0, and a wake for message M whose submit failed
- **WHEN** the next wake for M is pasted and submitted, turn 1 starts and ends, and then B's PTY ends
- **THEN** M's `agent_consumed_at` SHALL stay set

## REMOVED Requirements

### Requirement: No wake before the first completed turn

**Reason**: It was a workaround for a technical limit. It kept a resumed session from receiving messages until someone typed in it. Sessions that receive messages are never fresh: new sessions come from the worktree flow.

**Migration**: The agent owner is now recorded when the agent starts ("The agent owner is recorded when the agent starts or completes a turn"), so "A wake pastes only into a ready agent" no longer waits for a turn.
