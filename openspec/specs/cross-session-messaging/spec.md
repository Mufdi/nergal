# cross-session-messaging Specification

## Purpose
TBD - created by archiving change cross-session-messaging. Update Purpose after archive.

## Requirements

### Requirement: send_to_session tool

The system SHALL expose a `send_to_session(to_session_id, message, thread_id?)` MCP tool that records a message for the target and triggers delivery. The target MUST be an active session (live agent). The tool SHALL return the thread id (created or joined) and a delivery status (`delivered` or `queued`).

#### Scenario: Send to an active session

- **WHEN** an agent calls `send_to_session` targeting an active session
- **THEN** the message SHALL be recorded in the store and delivery SHALL be triggered, and the tool SHALL return the thread id and delivery status

#### Scenario: Send to an inactive session is refused

- **WHEN** an agent calls `send_to_session` targeting an inactive (closed) session
- **THEN** the tool SHALL return a structured error indicating the session is inactive and pointing to the worktree-spawn path to revive/create it
- **AND** no process SHALL be spawned as a side effect

### Requirement: read_messages tool

The system SHALL expose a `read_messages(thread_id?)` MCP tool returning the messages addressed to the caller it has not yet consumed, setting `agent_consumed_at` on return (take-on-read) for exactly the messages returned. `agent_consumed_at` is distinct from `human_seen_at` (UI). With a `thread_id`, consumption is scoped to that thread (so an agent can drain one conversation without bulk-marking others); without it, all undelivered messages across the caller's threads are returned and consumed.

#### Scenario: Read consumes messages

- **WHEN** an agent calls `read_messages` and has unconsumed messages
- **THEN** the tool SHALL return them and set `agent_consumed_at` so a subsequent call does not return the same messages

#### Scenario: Minimal in-context payload

- **WHEN** `read_messages` returns messages
- **THEN** it SHALL return only the messages needed to act on (not the full thread history), keeping the agent's context minimal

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

### Requirement: Hybrid state-aware delivery

The system SHALL wake a target according to its mode, through a `SessionDelivery` abstraction. An idle target SHALL receive a PTY stdin wake note (via the existing PTY writer, only the owning agent PTY, with every embedded relayed string sanitized) that **embeds the pending message bodies directly** — the wake IS the read, so no separate `read_messages` round-trip is needed; once the wake lands the system SHALL mark those messages `agent_consumed_at` (delivery == consume for the wake path). A wake SHALL count as landed only when its deferred submit `\r` has been delivered to the target PTY — paste success alone SHALL NOT trigger consumption; the mark-consumed write and the `crossmsg:agent-consumed` emission SHALL run in the wake's completion path after a confirmed submit. While a wake's submit is pending, the target session SHALL be marked in-flight and further drains for it SHALL be skipped (no double paste of still-unconsumed bodies). `read_messages` remains as a catch-up / full-history fallback. A working target's delivery SHALL be queued; on the target's next `Stop`, the `nergal hook stop` CLI command SHALL query for pending deliveries and emit `hookSpecificOutput.additionalContext` on its stdout (the hook socket is fire-and-forget and cannot return data). Delivery SHALL key off `agent_consumed_at` (set by the wake path or `read_messages`), never `human_seen_at`. If the wake fails to land — paste failure **or** submit failure — the messages SHALL be left unconsumed so the next idle flip retries — never stranded.

Every working→idle transition with a non-empty pending queue SHALL trigger a PTY wake, and a send to an **already-settled** idle target SHALL wake it immediately — the `additionalContext` path is a best-effort fast layer, never the sole delivery path, so a message sent just after a `Stop` is never stranded.

**Wake submit timing (walk hardening).** A wake note SHALL be pasted to the PTY WITHOUT the `\r` submit, and the submit SHALL be sent as a separate lone `\r` after a short settle, so the Enter does not travel in the same write burst as the bracketed-paste end marker and race the TUI's exit from paste mode (which would leave the note as an unsubmitted draft). At most ONE PTY paste SHALL occur per idle transition: when a cross-session wake pastes on a `Stop`, any other queued PTY delivery for that session (e.g. an agent-spawned-worktree outcome) SHALL defer to the next idle rather than paste back-to-back (the second paste would race the first's submit).

**Just-idled debounce.** A target that idled only moments ago (within a short settle window) MAY still be returning its TUI to the prompt; the send-path immediate wake SHALL queue such a target rather than paste into it, relying on its imminent next `Stop` to drain it. A *settled* idle target — or one whose runtime mode is unknown (the side-map is volatile and empty after a restart, and a quiet idle session never emits the `Stop` the drain needs) — SHALL still be woken immediately so it is never stranded.

#### Scenario: Deliver to a settled idle target

- **WHEN** a message is recorded for a target whose mode is idle and that has been idle past the settle window (or whose mode is unknown)
- **THEN** the system SHALL inject a sanitized wake note embedding the message bodies into the target's PTY stdin (pasted without the Enter, then submitted with a settled `\r`), and mark them `agent_consumed_at` only after the submit is confirmed

#### Scenario: Submit failure leaves messages pending

- **GIVEN** a wake note was pasted and the target PTY closes before the deferred `\r` submit lands
- **WHEN** the submit fails
- **THEN** `agent_consumed_at` SHALL remain unset and the next working→idle transition SHALL retry with a fresh wake note

#### Scenario: In-flight wake is not double-pasted

- **GIVEN** a wake's submit is pending for a session
- **WHEN** another drain (send-path immediate wake or a concurrent `Stop`) targets the same session in that window
- **THEN** it SHALL skip the session (no second paste of the same still-unconsumed bodies)

#### Scenario: Just-idled target is queued, not pasted

- **WHEN** a message is recorded for a target that idled within the settle window
- **THEN** the delivery SHALL be queued (status `queued`) and the message SHALL remain pending until the target's next `Stop` drains it, never pasted into a not-yet-ready prompt

#### Scenario: At most one paste per idle transition

- **WHEN** a session reaches `Stop` with both a pending cross-session message AND a pending agent-spawned-worktree outcome
- **THEN** the cross-session wake SHALL paste and the worktree-outcome delivery SHALL defer to the next idle, so two bracketed pastes never race each other's submit

#### Scenario: Deliver to a working target via Stop CLI stdout

- **WHEN** a message is recorded for a working target and that target next emits a `Stop`
- **THEN** the `nergal hook stop` CLI SHALL emit `hookSpecificOutput.additionalContext` on stdout notifying it of pending messages, without a hook error

#### Scenario: Message sent just after Stop is not stranded

- **WHEN** a message is queued for a target whose mode reads working but whose `Stop` already fired (now effectively idle)
- **THEN** the next working→idle transition (or immediate idle detection) SHALL PTY-wake the target so the message is delivered, regardless of agent `additionalContext` support

#### Scenario: UI viewing does not cancel delivery

- **WHEN** the user opens the thread in the UI (setting `human_seen_at`) before the agent has consumed the message
- **THEN** the pending delivery SHALL remain active (delivery keys off `agent_consumed_at`, which the UI never sets)

### Requirement: Relayed context is non-authoritative (labeling + documented limits only)

Cross-session relayed context SHALL be treated as carrying no user authority, scoped to what nergal can actually enforce. nergal CANNOT attribute a downstream autonomous action to a relayed message (the agent's reasoning is unobservable), so a provenance flag on nergal's gates is NOT used. The enforceable controls are: (1) injected wake/`additionalContext` SHALL be labeled as relayed and advisory, naming the origin session; (2) the system SHALL document that nergal's own gates (plan-review FIFO, the `agent-spawned-worktrees` human gate) are human-decided by construction (a relayed message cannot auto-satisfy them), and that nergal cannot override the target agent's own `--permission-mode`. The label SHALL also say that answering the sender with `send_to_session` is allowed, so an agent does not read "advisory" as a ban on replying.

#### Scenario: Injected context is framed as non-authoritative

- **WHEN** a wake prompt or `additionalContext` is injected for a relayed message
- **THEN** its text SHALL identify the originating session and mark the content as relayed/advisory, not an instruction carrying user authority

#### Scenario: The label permits a reply

- **WHEN** the wake note, the `read_messages` result note, or the `read_messages` tool description is produced
- **THEN** its text SHALL contain `advisory`, `not an instruction` and `send_to_session`, and SHALL state that the agent may reply with `send_to_session`

#### Scenario: No provenance flag is claimed

- **WHEN** a session acts on a relayed message and later reaches a nergal gate
- **THEN** the system SHALL rely on the gate's existing human decision (not a provenance flag), since the action cannot be attributed to the relayed message

#### Scenario: Agent permission-mode limitation is documented

- **WHEN** the target agent runs under a bypass/auto `--permission-mode`
- **THEN** the design SHALL document that nergal cannot override that posture, rather than implying an enforcement it does not have

### Requirement: search_sessions tool (read-only over active and inactive)

The system SHALL expose a `search_sessions(query)` MCP tool that searches active and recently ended sessions by name and by AI summary. It SHALL return read-only descriptors, marking inactive sessions as not messageable.

A session SHALL match when at least one of these is true:

1. Its name contains the whole query, ignoring case.
2. Its summary contains every word of the query, in any order. A query word SHALL match the start of a summary word, ignoring case and accents. A query word that ends in punctuation SHALL match whole summary words only. Next to other words, a query word without letters or digits SHALL be ignored.
3. Its summary contains the whole query as text, ignoring case, also inside a word.

Results SHALL be in that order of rule, using the first rule that each session meets. Within rule 2, summaries that contain the query as written SHALL come first. Then a more relevant summary SHALL come first, and a session without summary relevance SHALL come after those that have it. With equal relevance, or with none, the session with the most recent activity SHALL come first. The activity time of an ended session SHALL be the end of its last turn, which survives an app restart. A running session SHALL use the later of that time and its current activity time.

Rule 2 SHALL use the first 32 different words of the first 1,024 bytes of the query and SHALL ignore the rest. The query SHALL be plain text: quotes, operators and punctuation SHALL have no special meaning and SHALL never cause an error. An empty query SHALL return every visible session in directory order.

#### Scenario: Find an inactive session read-only

- **GIVEN** an ended session `s1`, whose last turn ended one minute ago, with the summary `Built the quake terminal`
- **WHEN** an agent calls `search_sessions` with `quake`
- **THEN** the results are exactly `s1`, with `is_live` false and `messageable` false

#### Scenario: The most relevant summary comes first

- **GIVEN** session `s1` with the summary `Fixed the sidebar toast once`, listed before session `s2` with the summary `toast toast toast sidebar`
- **WHEN** an agent calls `search_sessions` with `toast`
- **THEN** the results are `s2`, `s1`, in that order

#### Scenario: Name, word and inner text matches keep their order

- **GIVEN** `s1` named `alpha` with the summary `Moved the sidebar to the left`, `s2` named `beta` with the summary `Added a bar chart`, and `s3` named `toolbar` with no summary
- **WHEN** an agent calls `search_sessions` with `bar`
- **THEN** the results are `s3`, `s2`, `s1`, in that order
- **AND** the `summary` of `s3` is `null`

#### Scenario: Words match in any order and all are required

- **GIVEN** `s1` with the summary `Fixed login after the auth change` and `s2` with the summary `Fixed login styles`
- **WHEN** an agent calls `search_sessions` with `auth login`
- **THEN** the results are exactly `s1`

#### Scenario: A word that ends in punctuation does not match other words

- **GIVEN** `s1` with the summary `Fixed the C# build`, `s2` with `Changed the CSS colors` and `s3` with `Ported the C++ parser to Rust`, listed in that order
- **WHEN** an agent calls `search_sessions` with `C++`
- **THEN** the results are `s3`, `s1`, in that order

#### Scenario: Accents and word prefixes match

- **GIVEN** `s1` with the summary `Migración de la base de datos`
- **WHEN** an agent calls `search_sessions` with `migracion`, then `MIGRA`, then `migración`
- **THEN** each call returns exactly `s1`

#### Scenario: Search syntax is plain text

- **GIVEN** `s1` named `alpha` with the summary `Fixed FRI-774 near the auth:token parser`, and `s2` named `beta` with the summary `Unrelated login work`
- **WHEN** an agent calls `search_sessions` once with each of these queries: `fri-774`, `auth:token`, `"auth`, `auth*`, `(auth`, `NEAR`, `-`, and `auth` and `token` joined by a NUL character
- **THEN** each call returns exactly `s1`
- **AND** the query `login -` returns exactly `s2`
- **AND** the queries `login OR parser`, `summary:login`, `*` and `"` each return an empty result list and no error

#### Scenario: A very long query uses its first words only

- **GIVEN** `s1` with the summary `Fixed the toast`
- **WHEN** an agent calls `search_sessions` with `toast` repeated 200,000 times, and then with `toast` followed by 1,100 spaces and `missing`
- **THEN** each call returns exactly `s1` and no error

#### Scenario: Equal relevance puts recent activity first

- **GIVEN** ended sessions `s1` and `s2`, listed in that order, both with the summary `Fixed the toast`, after an app restart
- **AND** the last turn of `s1` ended two hours ago, and `s1` was renamed one minute ago
- **AND** the last turn of `s2` ended one hour ago, and its session record last changed three hours ago
- **WHEN** an agent calls `search_sessions` with `toast`
- **THEN** the results are `s2`, `s1`, in that order

#### Scenario: An empty query lists every session

- **GIVEN** `s1` with the summary `Fixed the toast` and `s2` with no summary, listed in that order
- **WHEN** an agent calls `search_sessions` with an empty query, then with three spaces
- **THEN** each call returns `s1`, `s2`, in that order

### Requirement: list_threads tool

The system SHALL expose a `list_threads` MCP tool returning the threads the caller participates in, with their status, participants and summary. The summary SHALL be `null` when the thread has none yet.

#### Scenario: Enumerate the caller's threads

- **WHEN** an agent calls `list_threads`
- **THEN** the tool SHALL return the threads the caller participates in, with their status, participants and summary

#### Scenario: A thread without a summary

- **GIVEN** an active thread that never closed
- **WHEN** an agent calls `list_threads`
- **THEN** that thread's `summary` SHALL be `null`

### Requirement: Delivery follows the root status when there is one

The send-path immediate wake, the just-idled deferred wake, the ready drain and the immediate worktree-outcome wake SHALL decide whether a target is busy with one rule. When the target has a root status (`program-status-protocol`), it SHALL be busy exactly when the root status is `blocked`, or when it is `working` and the hook-derived mode is `running` or `needs_attention`. When the target has no root status, today's rule SHALL apply: busy when the hook-derived mode is `running` or `needs_attention`. A busy target SHALL never receive a paste, so a wake note and its Enter never land inside a Claude Code dialog or a running turn. The `Stop` drain and its worktree-outcome drain SHALL skip only a target whose root status is `blocked`, because at `Stop` the prompt is free and today's `Stop` drain also delivers to a session with a preserved background-agent wait. The just-idled settle window SHALL start when the target stopped being busy: the hook `Stop` time when the hook mode decides, or the later of that time and the root status set time when the root status decides.

#### Scenario: Folder-trust prompt queues the message

- **GIVEN** target S has hook-derived mode `running` (set when its PTY was reserved) and root status `blocked` with no `kind`
- **WHEN** a message is sent to S
- **THEN** the delivery status SHALL be `queued` and nothing SHALL be written to S's PTY

#### Scenario: Background work after Stop does not hold delivery

- **GIVEN** target S got a `Stop` (hook-derived mode `idle`) past the settle window and its root status is `working`
- **WHEN** a message is sent to S
- **THEN** the delivery status SHALL be `delivered`

#### Scenario: A done status ignores a stale running hook mode

- **GIVEN** target S has hook-derived mode `running` from `SessionStart` and root status `idle`, past the settle window
- **WHEN** a message is sent to S
- **THEN** the delivery status SHALL be `delivered`

#### Scenario: Stop delivers past a background agent wait without a root status

- **GIVEN** target S has no root status, its hook-derived mode is `needs_attention` for a background agent wait, and a message for S is queued
- **WHEN** a `Stop` hook arrives for S
- **THEN** the `Stop` drain SHALL run for S, as today

#### Scenario: A done report before Stop opens the settle window

- **GIVEN** target S's hook-derived mode is `running` and its root status changed to `done` 1 second ago
- **WHEN** a message is sent to S
- **THEN** the delivery status SHALL be `queued`, and a deferred wake SHALL run after the settle window

#### Scenario: A worktree outcome is not pasted into a dialog

- **GIVEN** requesting session S has hook-derived mode `idle` and root status `blocked`
- **WHEN** a worktree request of S reaches an outcome
- **THEN** the outcome note SHALL be queued, not pasted

#### Scenario: The Stop drain skips a blocked target

- **GIVEN** a message for S is queued and S's root status is `blocked`
- **WHEN** a `Stop` hook arrives for S
- **THEN** the `Stop` drain SHALL NOT paste into S's PTY

### Requirement: A target that starts accepting a prompt is drained

When a root status change, or the `agent_completed` clear of a background-agent wait, makes a target go from busy to not busy (by the rule above), the system SHALL run the ready drain for that target once, after the just-idled settle window, unless the target is busy again by then, because a dialog that closes without a turn sends no `Stop`. The ready drain SHALL do what the `Stop` drain does: the cross-session drain, then the worktree-outcome drain only when the first pasted nothing and no wake is still in flight for the target (at most one paste per transition). The `Stop` drain SHALL keep running as today for targets that are not busy. A message SHALL therefore never stay queued while its target accepts a prompt and has had a busy-to-not-busy transition after the message was queued.

#### Scenario: Answering the folder-trust prompt delivers the queued message

- **GIVEN** a message for S is queued while S's root status is `blocked` and its hook-derived mode is `running`
- **WHEN** S's root status changes to `idle`, a `SessionStart` hook sets the hook-derived mode to `running`, and the settle window passes
- **THEN** the idle drain SHALL run for S once and paste the wake note

#### Scenario: The ready drain delivers a queued worktree outcome

- **GIVEN** a worktree outcome for S is queued, no cross-session message is pending, and S's root status is `blocked`
- **WHEN** S's root status changes to `idle` and the settle window passes
- **THEN** the worktree-outcome drain SHALL paste the outcome note

#### Scenario: A background agent completing drains the queue

- **GIVEN** S's root status is `working`, its hook-derived mode is `needs_attention` for a background agent wait, and a message for S is queued
- **WHEN** the `agent_completed` notification moves S's hook-derived mode to `idle` and the settle window passes
- **THEN** the ready drain SHALL run for S once

#### Scenario: An in-flight wake holds the worktree outcome

- **GIVEN** a wake for S is still waiting for its submit and a worktree outcome for S is queued
- **WHEN** the ready drain runs for S
- **THEN** it SHALL NOT paste the worktree outcome

#### Scenario: A busy target at the end of the settle window is not pasted

- **GIVEN** S's root status changed from `blocked` to `idle` with a message queued
- **WHEN** S's root status becomes `working` with hook-derived mode `running` before the settle window ends
- **THEN** the drain SHALL NOT paste, and the message SHALL wait for S's next busy-to-not-busy transition

#### Scenario: Every combination keeps the invariant

- **WHEN** the busy rule is evaluated for every combination of root status (none, `working`, `blocked`, `done`, `idle`, `error`) and hook-derived mode (none, `running`, `idle`, `needs_attention`)
- **THEN** a combination with root `blocked` SHALL be busy
- **AND** a combination with root `done`, `idle` or `error` SHALL NOT be busy
- **AND** a combination with no root status SHALL match today's rule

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

### Requirement: send_to_session says whether an inactive target can be revived

When `send_to_session` refuses an inactive target with `inactive_target`, the result SHALL carry `revivable`. `revivable` SHALL be `false` only for a Codex session without a stored thread id; then the hint SHALL say that the session has no recorded Codex thread and can only be replaced with `create_worktree_session`. Otherwise `revivable` SHALL be `true` and the hint SHALL keep pointing to `request_session_resume`. No message SHALL be stored for an inactive target.

#### Scenario: Codex target without a thread id

- **GIVEN** inactive Codex session S whose `agent_internal_session_id` is empty
- **WHEN** an agent calls `send_to_session` to S
- **THEN** the result SHALL have status `inactive_target`, `revivable` `false`, and a hint that contains `no recorded Codex thread` and `create_worktree_session`
- **AND** no cross-session message SHALL be stored for S

#### Scenario: Codex target with a thread id

- **GIVEN** inactive Codex session S that stores thread id `0199a1b2-0000-7000-8000-000000000001`
- **WHEN** an agent calls `send_to_session` to S
- **THEN** the result SHALL have status `inactive_target`, `revivable` `true`, and a hint that contains `request_session_resume`

#### Scenario: Claude Code target

- **GIVEN** inactive Claude Code session S without a stored conversation id
- **WHEN** an agent calls `send_to_session` to S
- **THEN** the result SHALL have status `inactive_target` and `revivable` `true`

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

### Requirement: Threads are deleted with their sessions

The system SHALL delete a cross-session thread, with all its messages, when any of its participant sessions is deleted from the database. The deletion SHALL run in the same database transaction as the session deletion, so a crash never leaves a thread whose participant row is gone. Deleting a workspace SHALL delete the threads of every session the workspace deletion removes, including sessions removed by the foreign-key cascade. A thread SHALL be deleted for every participant, not only for the deleted session. Threads SHALL NOT be archived. Closing a session (its terminal or agent ends) SHALL NOT delete its threads; only deleting the session row does.

#### Scenario: Deleting a session deletes its threads for both sides

- **GIVEN** sessions `A` and `B` exist and thread `t1` has participants `[A, B]` with 3 messages
- **AND** thread `t2` has participants `[B, C]` with 1 message
- **WHEN** session `A` is deleted
- **THEN** `cross_session_threads` SHALL contain no row with id `t1`
- **AND** `cross_session_messages` SHALL contain no row with `thread_id = 't1'`
- **AND** thread `t2` and its message SHALL remain

#### Scenario: Deleting a workspace deletes the threads of its sessions

- **GIVEN** workspace `W` has sessions `A` and `B`, and session `C` belongs to another workspace
- **AND** thread `t1` has participants `[A, C]` and thread `t2` has participants `[B, C]`
- **WHEN** workspace `W` is deleted and the cascade removes `A` and `B`
- **THEN** threads `t1` and `t2` and their messages SHALL be deleted

#### Scenario: A failed session deletion keeps the threads

- **GIVEN** thread `t1` has participants `[A, B]`
- **WHEN** the deletion of session `A` fails and its transaction rolls back
- **THEN** session `A` and thread `t1` with its messages SHALL still exist

#### Scenario: Closing a session keeps its threads

- **GIVEN** thread `t1` has participants `[A, B]`
- **WHEN** session `A`'s terminal is closed and its row stays in the database
- **THEN** thread `t1` SHALL remain

### Requirement: Orphan threads are swept at startup

At startup, in the single running instance, the system SHALL delete every cross-session thread that has at least one participant id with no row in the `sessions` table, or no readable participant at all, together with all its messages. The sweep SHALL run once per startup, SHALL log each deleted thread id, and SHALL NOT fail the startup: an error SHALL be logged and the app SHALL continue.

#### Scenario: Startup removes a thread whose participant was deleted earlier

- **GIVEN** the database holds sessions `B` and `C` but no session `A`
- **AND** thread `t1` has participants `[A, B]` and thread `t2` has participants `[B, C]`
- **WHEN** the startup sweep runs
- **THEN** thread `t1` and its messages SHALL be deleted
- **AND** thread `t2` SHALL remain

#### Scenario: A thread with no readable participants is swept

- **GIVEN** thread `t3` has an empty or unparsable `participants` value
- **WHEN** the startup sweep runs
- **THEN** thread `t3` and its messages SHALL be deleted

#### Scenario: A second sweep deletes nothing

- **GIVEN** the startup sweep already ran and no session was deleted since
- **WHEN** the sweep runs again
- **THEN** it SHALL delete 0 threads

### Requirement: The UI learns about deleted threads

After a session or workspace deletion that removed at least one thread, the backend SHALL emit the event `crossmsg:threads-deleted` with payload `{ "thread_ids": [<deleted ids>] }`, also when a workspace deletion keeps some sessions and reports an error. A deletion that removed no thread SHALL NOT emit it. A deleted session SHALL stop being a valid `send_to_session` target at once.

#### Scenario: Deleting a session with threads emits the event

- **GIVEN** session `A` takes part in thread `t1`
- **WHEN** session `A` is deleted through the delete-session command
- **THEN** the backend SHALL emit `crossmsg:threads-deleted` once with `{ "thread_ids": ["t1"] }`

#### Scenario: Deleting a session without threads emits nothing

- **GIVEN** session `D` takes part in no thread
- **WHEN** session `D` is deleted
- **THEN** no `crossmsg:threads-deleted` event SHALL be emitted

### Requirement: History reads and clearing are available through ctl

With agent control on, the history that the cross-session panel reads (threads, thread messages, conversations, conversation messages, unread counts, live sessions) SHALL be readable through `nergal ctl` for all sessions, marking a thread human-seen SHALL leave `agent_consumed_at` unchanged, and clearing conversations SHALL be a destructive ctl call that asks the user unless free mode is on. The dedicated MCP tools `list_threads` and `read_messages` SHALL stay scoped to the caller's own threads and no dedicated MCP tool SHALL clear history; the generic MCP `ctl` tool runs these commands through the same ctl dialog as the CLI. `nergal ctl crosssession.send` SHALL apply every rule of `send_to_session`, including the `cross_session.enabled` switch, the hop cap, the dedup and the readiness-aware delivery, and SHALL send as the caller's own session.

#### Scenario: ctl reads what MCP does not

- **GIVEN** a thread between sessions `B` and `C`
- **WHEN** the agent of session `A` calls `list_threads` and then runs `nergal ctl crosssession.threads`
- **THEN** the MCP result SHALL NOT list the `B`-`C` thread and the ctl result SHALL list it

#### Scenario: Clearing through ctl is announced to the UI

- **GIVEN** agent control and free mode are on and a conversation between `A` and `B` exists
- **WHEN** an agent runs `nergal ctl crosssession.clear --args '{"conversations":[["A","B"]]}'`
- **THEN** the threads SHALL be deleted and the `crossmsg:threads-deleted` event SHALL be emitted with their ids

#### Scenario: Send maps every status

- **GIVEN** a send whose result status is each of `thread_not_found`, `not_a_participant`, `hop_limit_reached` and `duplicate_suppressed`
- **WHEN** an agent runs `nergal ctl crosssession.send`
- **THEN** the first three SHALL fail with that reason and `duplicate_suppressed` SHALL be a success result

#### Scenario: Send keeps the hop cap

- **GIVEN** a thread already at its hop cap
- **WHEN** an agent in session `A` runs `nergal ctl crosssession.send to=B text=hi thread_id=T1`
- **THEN** the call SHALL fail with the same reason as `send_to_session` and nothing SHALL be stored

### Requirement: search_sessions looks further back on request

`search_sessions` SHALL accept an optional `days_back` argument, an integer from 1 to 365. Any other value SHALL fail as invalid parameters with the message `` `days_back` must be an integer from 1 to 365 ``. With `days_back`, the history window of the call SHALL be the larger of `days_back` and the history window setting. A setting of 0 SHALL stay 0. Without `days_back`, the call SHALL find and order the same sessions as before. The tool SHALL declare `days_back`, and its text SHALL tell the agent to search without it first.

A result of a call with `days_back` SHALL hold at most 20 sessions, `total` (the number of matches), `window_days` (the window used) and `skipped_without_summary` (visible sessions without a summary that the query did not match). The cap SHALL apply after the order. Its `note` SHALL be the note of a call without `days_back`. With a setting of 0, the note SHALL also hold `The history window is 0 (live sessions only), so days_back was ignored.`

For a call with `days_back` and an empty query, this order and this cap replace the rule that an empty query returns every visible session in directory order: the most recent activity SHALL come first. The activity time of an ended session is the end of its last turn. A running session uses the later of that time and its current activity time.

#### Scenario: A wider window finds an older session

- **GIVEN** a history window of 7 days and a session `s1`, ended 30 days ago, with the summary `Built the quake terminal`
- **WHEN** an agent calls `search_sessions` with `quake`, and then with `quake` and `days_back` 60
- **THEN** the first result list is empty, and that result has no `total` and no `window_days`
- **AND** the second result holds exactly `s1`, `total` 1, `window_days` 60 and `skipped_without_summary` 0

#### Scenario: days_back never narrows the window

- **GIVEN** a history window of 7 days and a session `s1`, ended 5 days ago, with the summary `Fixed the toast`
- **WHEN** an agent calls `search_sessions` with `toast` and `days_back` 1
- **THEN** the result holds exactly `s1` and `window_days` 7

#### Scenario: A window of 0 stays live only

- **GIVEN** a history window of 0, a live session `s1` and a session `s2` ended one hour ago, both with the summary `Fixed the toast`
- **WHEN** an agent calls `search_sessions` with `toast` and `days_back` 30
- **THEN** the result holds exactly `s1` and `window_days` 0
- **AND** its `note` holds `The history window is 0 (live sessions only), so days_back was ignored.`

#### Scenario: An out of range days_back is refused

- **WHEN** an agent calls the `search_sessions` tool with `days_back` 0, -1, 366, 1.5 or `"30"`
- **THEN** each call fails with `` `days_back` must be an integer from 1 to 365 ``

#### Scenario: A widened answer is capped and counts sessions without a summary

- **GIVEN** 25 ended sessions named `toast-01` to `toast-25` with summaries, and 3 ended sessions named `other-1` to `other-3` without a summary
- **WHEN** an agent calls `search_sessions` with `toast` and `days_back` 30
- **THEN** the result holds 20 sessions, `total` 25 and `skipped_without_summary` 3

#### Scenario: A widened empty query keeps the most recent sessions

- **GIVEN** 25 ended sessions `s01` to `s25`, created in that order, where `sN` ended its last turn (26 minus N) hours ago and its record changed N minutes ago
- **WHEN** an agent calls `search_sessions` with an empty query and `days_back` 30
- **THEN** the results are `s25`, `s24` and so on down to `s06`, and `total` is 25

#### Scenario: The tools take days_back through a call

- **GIVEN** a history window of 7 days and a session `s1`, ended 30 days ago, with the summary `Fixed the toast`
- **WHEN** an agent calls the tool `search_sessions` with `toast` and `days_back` 60, and then the tool `get_session` for `s1` with `days_back` 60
- **THEN** both return `s1`
- **AND** the tool list declares `days_back` for both tools
- **AND** the text of `search_sessions` says `Search without days_back first` and that of `get_session` says `Pass the same days_back that found the session`

### Requirement: The server instructions name the wider window

The instructions that the directory server gives to agents SHALL say that `search_sessions` and `get_session` reach older sessions with `days_back`.

#### Scenario: The instructions name days_back

- **WHEN** an agent initialises the directory server
- **THEN** one sentence of the instructions holds `days_back`, `search_sessions` and `get_session`

### Requirement: search_sessions points to the transcript search

The tool text of `search_sessions` SHALL name the transcript search. A call that finds no session SHALL add to its `note`, after the note of today and one space: `To find a command or a message inside transcripts, run the ctl tool: search.global with scopes [{"kind":"sessionTranscripts"}] (needs Agent control).` The results SHALL NOT change.

#### Scenario: Nothing found points to the transcript search

- **GIVEN** no session whose name or summary holds `quake`
- **WHEN** an agent calls `search_sessions` with `quake`
- **THEN** the result list is empty, and the `note` starts with the note of today and ends with the pointer sentence

### Requirement: The installed skill allows the transcript search

The skill that Nergal installs for agents SHALL name the transcript search as a read that is allowed without the user asking for it, in its description and in both rules that limit its use, with one example that names the scope. Changing another session SHALL still need the user.

#### Scenario: The skill names the transcript search

- **WHEN** the skill text is read
- **THEN** its description holds `past conversations`, and it holds an example with `search.global` and `{"kind": "sessionTranscripts"}`
- **AND** it holds `Changing another session still needs the user`
