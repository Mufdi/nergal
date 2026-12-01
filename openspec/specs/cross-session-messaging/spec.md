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

### Requirement: Threads with per-message hop cap, dedup, and count/time budget

A thread SHALL be `{ id, originator_session, participants, status, max_hops, msg_count, msg_budget, deadline_at }`; each message SHALL carry its own `depth` representing **reach**. `depth = sender_message_depth + (target is a new thread participant ? 1 : 0)` — pulling in a new participant increments reach; a reply between existing participants does not. The router SHALL bound **reach** by `max_hops` and **conversation length** separately by `msg_budget` (a message-count cap) plus a wall-clock `deadline_at` (NOT a token budget — nergal cannot measure tokens spent inside agent turns). It SHALL deduplicate via `hash(from, to, normalize(body))` (`normalize` = trim + collapse whitespace). The originator SHALL NOT block; replies arrive asynchronously tagged with the thread id.

#### Scenario: Two-party dialogue is not capped by reach

- **WHEN** A and B exchange many messages back and forth in thread T (no new participants)
- **THEN** reach SHALL stay constant and the exchange SHALL NOT hit `hop_limit_reached`; only `msg_budget`/`deadline_at` bound its length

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

- **WHEN** a `send_to_session` repeats an already-seen `dedup_key` within the thread
- **THEN** the tool SHALL return the distinct status `duplicate_suppressed` (NOT a delivered/queued shape) so the caller does not await a phantom reply

#### Scenario: Budget exhausted

- **WHEN** a thread's message-count cap is reached
- **THEN** the thread SHALL be closed, its participants SHALL be notified through `SessionDelivery` (respecting the kill-switch and idle/working guards), and further `send_to_session` on it SHALL be refused

#### Scenario: Deadline closes an idle thread via active sweep

- **WHEN** a thread reaches its `deadline_at` while no further `send_to_session` occurs
- **THEN** an active daemon sweep SHALL close the thread and notify the user (the deadline SHALL NOT be evaluated only lazily on the next send)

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

The system SHALL expose a `search_sessions(query)` MCP tool that searches across both active and inactive sessions by name, summary, and transcript content using the existing `search/mod.rs` engine with its `transcripts_dir` scope (ripgrep-backed; performance is ripgrep-bounded, not indexed). It SHALL return read-only descriptors, marking inactive sessions as not messageable.

#### Scenario: Find an inactive session read-only

- **WHEN** an agent calls `search_sessions` with a query matching an inactive session's transcript or summary
- **THEN** the tool SHALL return that session marked as inactive/read-only

### Requirement: list_threads tool

The system SHALL expose a `list_threads` MCP tool returning the threads the caller participates in, with their status and participants.

#### Scenario: Enumerate the caller's threads

- **WHEN** an agent calls `list_threads`
- **THEN** the tool SHALL return the threads the caller participates in, with their status and participants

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

### Requirement: No wake before the first completed turn

The system SHALL NOT paste a wake note into a session's PTY unless the process group in the PTY's foreground is the one that completed the session's last turn. While there is no turn owner, or the foreground group differs from it, `send_to_session` SHALL report `queued`, messages SHALL stay queued, and they SHALL be drained when a turn completes. The rule SHALL hold for every agent.

#### Scenario: Fresh session queues until its first turn ends

- **GIVEN** a live Codex session that has not completed a turn
- **WHEN** another session calls `send_to_session` to it
- **THEN** the send status SHALL be `queued`, no text SHALL be written to its PTY and the message SHALL stay queued

#### Scenario: First completed turn drains the queue

- **GIVEN** a fresh session with a queued message
- **WHEN** its first top-level `Stop` arrives and its agent is ready
- **THEN** the wake note SHALL be pasted and submitted

#### Scenario: A fresh Claude Code session also waits

- **GIVEN** a fresh Claude Code session whose root status reports idle before any turn
- **WHEN** another session calls `send_to_session` to it
- **THEN** no text SHALL be written to its PTY until its first turn completes

#### Scenario: Every readiness state is covered

- **WHEN** the wake decision is evaluated over every combination of turn owner (none, group A, completed marker without group), foreground group (shell, A, another group B, unreadable), terminal mode (canonical, raw, unreadable) and session mode (idle, running)
- **THEN** on Unix a paste SHALL happen only for owner A, foreground A, raw mode and idle mode; the marker without a group SHALL allow a paste only on targets without process groups, with an unreadable foreground and idle mode

#### Scenario: Another program in the foreground

- **GIVEN** a session whose agent completed a turn as group 801 and then exited, and the user runs `vim` (group 950, raw mode) in that PTY
- **WHEN** a drain runs for it
- **THEN** no text SHALL be written to its PTY

### Requirement: A completed turn records its owner

When a turn completes (top-level `Stop`, root status from working to done or idle, or `agent_completed`), the system SHALL record the PTY's foreground process group as the turn owner, never the shell's group. On Linux, for a hook event, the hook process or one of its ancestors SHALL belong to that group; on macOS the group is recorded without that check. The record SHALL be cleared when the PTY stops being live. Targets without process groups SHALL record a marker without a group.

#### Scenario: An agent relaunched in the same PTY

- **GIVEN** a session whose agent completed a turn as group 801 and exited, and the user starts the agent again (group 960) in that PTY
- **WHEN** a message is sent before the new agent completes a turn
- **THEN** the send status SHALL be `queued` and no text SHALL be written until group 960 completes a turn

#### Scenario: The shell's group never becomes the turn owner

- **GIVEN** a session whose agent sent `Stop` and quit before the server read the foreground group, so the shell (pid 500) is in the foreground
- **WHEN** the `Stop` is processed
- **THEN** no turn owner SHALL be recorded, and a later drain SHALL write nothing

#### Scenario: A first idle report is not a turn

- **GIVEN** a fresh Claude Code session
- **WHEN** its first OSC 7501 report is `idle`
- **THEN** no turn owner SHALL be recorded

### Requirement: Codex root status counts only while Codex leads the terminal

Codex reports its root status with OSC 7501 without ever sending the query. For a Codex session, an unsolicited OSC 7501 report SHALL apply only while the PTY's foreground process group is not the shell's group and its leader executable file name is `codex` or starts with `codex-`. The check SHALL run for each report and SHALL NOT arm the PTY. Claude Code keeps the rule that reports apply once its query was seen.

#### Scenario: A Codex turn end shows done and enables the wake

- **GIVEN** a Codex session whose process leads the foreground group and whose root status is `working`
- **WHEN** the report `state=done:app=codex` arrives without any query
- **THEN** the root status SHALL become `done`, the session indicator SHALL show done, and the foreground group SHALL be recorded as the turn owner so a queued message can wake the session

#### Scenario: A report from another program is ignored

- **GIVEN** a Codex session whose agent exited, so the shell (or `cat`) is in the foreground
- **WHEN** a report `state=done:app=codex` is printed in that PTY
- **THEN** the root status SHALL NOT change and no turn owner SHALL be recorded

#### Scenario: A first idle report records no turn owner

- **GIVEN** a fresh Codex session whose process leads the foreground group
- **WHEN** its first report is `state=idle:app=codex`
- **THEN** the root status SHALL become `idle` and no turn owner SHALL be recorded

### Requirement: A wake pastes only into a ready agent

Right before a wake note is pasted, the system SHALL check that the PTY's foreground process group equals the session's turn owner (which excludes the shell) and that the terminal is in non-canonical mode. When a check fails, or on a Unix target (Linux, macOS) a value cannot be read, nothing SHALL be written and the messages SHALL stay queued. On targets without process groups (Windows) the completed-turn marker alone SHALL allow the paste.

#### Scenario: Shell in the foreground

- **GIVEN** an idle target that completed a turn and whose PTY foreground process group is its shell (pid 500)
- **WHEN** a drain runs for it
- **THEN** no text SHALL be written to its PTY and its messages SHALL stay queued

#### Scenario: Terminal still canonical

- **GIVEN** an idle target that completed a turn, with its agent in the foreground and `ICANON` set
- **WHEN** a drain runs for it
- **THEN** no text SHALL be written to its PTY

#### Scenario: Agent ready

- **GIVEN** an idle target that completed a turn, with its agent (pid 801) in the foreground and `ICANON` clear
- **WHEN** a drain runs for it
- **THEN** the wake note SHALL be pasted and submitted

### Requirement: On Linux a wake is withheld while another process may hold the terminal

On Linux the system SHALL also withhold a wake when the group leader's start time differs from the one recorded with the turn owner, when any process of the foreground group other than the agent's own recorded pids has its stdin on the session's PTY slave, or when `/proc` cannot be read. This check SHALL run only when the wake is evaluated.

#### Scenario: An editor opened by the agent holds the terminal

- **GIVEN** an idle target that completed a turn, with its agent (pid 801) in the foreground group, `ICANON` clear, and a child `$EDITOR` (pid 802) in the same group whose stdin is the session's PTY slave
- **WHEN** a drain runs for it on Linux
- **THEN** no text SHALL be written to its PTY and its messages SHALL stay queued

#### Scenario: A recycled leader pid is not the agent

- **GIVEN** a recorded turn owner whose group leader start time is 10 and a process now holding that pid with start time 11
- **WHEN** a drain runs for it on Linux
- **THEN** no text SHALL be written to its PTY

### Requirement: A withheld wake is retried by a readiness poll

While a session is live, idle and has queued messages, a readiness poll SHALL re-check the wake conditions with backoff and SHALL drain on the first ready check. Polling SHALL stop when the session is no longer live, no longer idle, or has no queued message.

#### Scenario: The poll delivers once the agent is ready

- **GIVEN** a withheld wake for a live idle target with queued messages
- **WHEN** a later poll finds the agent ready
- **THEN** that poll SHALL paste the wake note, and polling SHALL stop when the session is no longer live, no longer idle, or has no queued message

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
