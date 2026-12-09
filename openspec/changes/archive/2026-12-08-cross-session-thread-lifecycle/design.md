## Context

Cross-session messaging (`src-tauri/src/mcp/messaging.rs`, `delivery.rs`) stores threads and messages in `cross_session_threads` / `cross_session_messages` (migration 028). Today a thread closes 30 minutes after creation (`deadline_at = created + deadline_secs`, never extended) or at 30 messages. The user's database holds 349 threads, all with two participants, all closed by the deadline; the longest had 18 messages. Every send without `thread_id` creates a new thread, so 50 pairs have several threads.

Delivery gates every wake on a recorded **turn owner**: the foreground process group seen at the last completed turn (`agents/state.rs:185-203`). A session resumed by hand has no turn owner until its first `Stop`, so a message waits until the user types (`messaging.rs:618` returns `queued` and schedules no poll). The turn owner is used only by delivery (verified: `hooks/server.rs:573-614,1656`, `pty.rs:236-252,358-388,569`, `mcp/delivery.rs:139-243`, `mcp/messaging.rs:618`).

A wake marks its messages consumed once the submit lands (`delivery.rs:103-113`). Nothing reverts that when the session dies before its agent acts on it.

User decisions (2026-12-03, `handoff/.work-modules.json` → `interview_answers`): inactivity deadline of 1 hour; the same pair reopens its latest thread; old threads are not migrated (the UI groups them, FRI-657); no message cap; a summary at close; remove the first-turn rule (sessions that receive messages are never fresh); requeue unprocessed deliveries.

## Goals / Non-Goals

**Goals**
- A conversation between two sessions lives in one thread that closes only after 1 hour of silence and reopens on the next message.
- A closed thread carries a short summary that later closes refresh incrementally.
- A message reaches any live, ready agent without waiting for a completed turn.
- A message that a dying session never processed is delivered again after resume.
- The Cross-session panel keeps one open thread per session.

**Non-Goals**
- Panel and sidebar redesign, grouping by pair, summary display (FRI-657).
- Deleting threads when a session or worktree is deleted (FRI-659).
- Exposing `deadline_secs` in Settings.
- Loop protection between agents (the user removed the message cap knowingly).
- Fresh sessions as message targets (they come from the worktree flow).

## Decisions

### Thread lifecycle

```mermaid
stateDiagram-v2
    [*] --> active: first send between the pair
    active --> active: message recorded / deadline_at = now + deadline_secs
    active --> closed: sweeper (deadline_at <= now)
    active --> closed: send path finds deadline_at <= now
    closed --> active: next send by the pair (or by thread_id) / reopen
    closed --> [*]: thread deleted (FRI-659)
    note right of closed: on every close: spawn summary request
```

**D1. Sliding deadline written on each message.** Every recorded message sets `deadline_at = max(deadline_at, now + deadline_secs)`. The `max` keeps a pending relay's 7-day fallback (D2) from being cut back to 1 hour by a normal message. The sweeper query stays as it is (`deadline_at <= now`).
- *Alternative:* derive the deadline from `MAX(messages.created_at)` in the sweeper query. No extra write, but a join per sweep and two sources of truth for `deadline_at` (relay threads still write it). Rejected.
- Relay threads keep their 7-day fallback (`RELAY_FALLBACK_SECS`) at insert and the lowering-only update at consumption (`db/cross_session.rs:179-184`), which is consistent with a sliding deadline.

**D2. Pair lookup over the participants JSON.** `latest_pair_thread(a, b)` selects the newest thread with `json_array_length(participants) = 2` that contains both ids, ordered by `created_at DESC`. The send path uses it when `thread_id` is absent. On both paths (pair lookup or explicit `thread_id`), an expired active thread is closed first, and a closed thread is reopened when the sender is a participant (`status = 'active'`, `opened_at = now`, new `deadline_at`). The explicit path matters: the wake note tells the recipient to reply with `thread_id` (`delivery.rs:273`), and today a closed thread answers `thread_closed` (`messaging.rs:528-534`). `thread_closed` no longer exists for participants; the participant gate still refuses others.
- *Alternative:* a `pair_key` column (sorted ids) with an index. Faster at scale, but it needs a backfill and a write path for every participant change. With hundreds of threads a scan is enough. Rejected for now.
- The new-thread insert moves after the pair lookup and stays before the hop and dedup checks, as today.
- **One transaction.** Today the send path reads the thread (`messaging.rs:510`) and writes it (589) in separate `with_db` calls. The new send path resolves, expires, reopens or creates the thread, checks dedup, inserts the message and writes the deadline inside one `with_db` closure that opens a SQLite transaction. Two concurrent first sends between A and B therefore end in one thread.
- **Accepted:** consuming any message lowers the thread deadline (`db/cross_session.rs:179-184`), so in a shared pair thread it can cut a still-pending relay's 7-day fallback. Delivery still works (the undelivered query ignores thread status) and the reply reopens the thread; the cost is an extra close and summary.
- **Relays.** `store_relayed_message` (423-450) also resolves through the pair lookup. A relayed message writes `deadline_at = max(deadline_at, now + RELAY_FALLBACK_SECS)` so a pending revival does not close the thread; the existing lowering-only update at consumption (`db/cross_session.rs:179-184`) brings it back to `now + deadline_secs`.

**D3. One conditional close.** `close_thread(thread_id, now, reason)` runs `UPDATE … SET status='closed' WHERE id=?1 AND status='active' AND deadline_at <= ?2`. Only when one row changed does it capture the newest message `created_at` (the summary upper bound), emit `crossmsg:thread-closed` and spawn the summary request. The sweeper and the send path both call it. The sweeper keeps listing under one lock and closing per thread; the condition makes a close of a thread that a send just extended a no-op. The send path then reopens the thread for the incoming message inside its transaction.

**D10. Dedup scoped to the current opening.** A pair now keeps one thread, so an unbounded dedup (`cross_session_dedup_exists`, `db/cross_session.rs:111-118`) would suppress any repeated short body ("ok") forever. Migration 036 adds `opened_at`; creation and reopen set it; dedup compares only messages with `created_at >= opened_at` (`opened_at` NULL on old rows → `created_at` of the thread).
- *Alternative:* a fixed time window (e.g. 10 minutes). Independent of the lifecycle, but a second constant to tune. Rejected: the opening already bounds a conversation.

**D4. Remove the message cap and migrate the persisted deadline.** `msg_budget` leaves `CrossSessionConfig`, `router::budget_exhausted` and the thread struct. The column stays in SQLite and new rows write `NULL` (no destructive migration). The config file persists every field: the user's file holds `deadline_secs: 1800` and `msg_budget: 30`. Serde ignores the unknown `msg_budget` key. Every config load maps a persisted `deadline_secs` of exactly 1800 to 3600 in memory; the next normal save persists it. The read-only loader maps it too and never writes.
- *Alternative:* stop persisting backend-only defaults. A broader config refactor outside this change. Rejected.
- A user who hand-set 1800 gets 3600. No UI exposes the field, so only a hand edit could have set it. Accepted.

**D5. Thread summary with an explicit instruction.** Each backend builds its prompt from the hardcoded `INSTRUCTION` plus `SESSION TRANSCRIPT:` (`agent_cli.rs:45-48`, and the API-key backend likewise). The `Summarizer` trait therefore gains the instruction and a content label as parameters, and both backends use them. `summarize_transcript` passes today's instruction and label, so its output does not change. A public `summarize_text(backend, cfg, agent_cmd, instruction, label, text)` calls the same trait.
- A new thread summary runner receives the thread id and the upper bound captured by `close_thread`. It reads the previous `summary` and the messages with `summarized_at < created_at <= upper_bound`, formats them as `<session name>: <body>` lines, keeps the 48 KB tail, and asks for one sentence of at most 140 characters. It reuses the summary runner's semaphore and is single-flight per thread. Success writes `summary` and `summarized_at = upper_bound` and emits `crossmsg:thread-summarized`.
- **Opt-in.** Session summaries are `Off` by default (`summary/mod.rs:1-4`). Thread bodies come from other sessions, so the runner skips when `effective_summary_backend` is `Off` for any participant's project, when a participant's project cannot be resolved, and when cross-session messaging is disabled. The request runs on the global summary backend and agent command, the same ones a session summary uses without a per-project override.
- *Alternative:* store the summary per pair in a new table. The pair is a UI concept (FRI-657); the thread is the storage unit, and a reopened pair thread is the same row. Rejected.
- Migration `036_cross_session_thread_summary.sql` adds `summary TEXT NULL` and `summarized_at INTEGER NULL`.

**D6. The turn owner becomes an agent owner recorded at start.** The existing turn owner (`TurnOwner` + `OwnerIdentity`, `agents/state.rs:185-203`) already holds what a wake needs: the agent's group leader, its start time and the group's pids, checked against the foreground at wake time (`delivery.rs:181-243`). It was only recorded at a turn end. It is now also recorded:
- on a top-level `SessionStart`, with the same hook peer walk as `Stop` (`turn_owner_for_stop`, `hooks/server.rs:435-443`: the foreground group must be one of the hook's ancestors' groups and not the shell's);
- when Claude Code sends the OSC 7501 query (foreground leader at that moment; the query comes from the program in front);
- on a trusted Codex report and on any root status turn end (`pty.rs:236-252, 358-388`), as today.
A record with a different leader `(pid, start_time)` replaces the previous owner; one with the same leader keeps the union of the recorded pids, because the OSC record stores only the leader (`pty.rs:383`) while the walk stores a wrapper plus the agent (`agent_pids_in_group`, `hooks/server.rs:639`). A disarming `SessionEnd` ends the owner only when its walk ancestors contain the owner leader pid (Linux); otherwise it is a late event from an earlier process and is ignored. The rest of the wake check is unchanged: owner group == foreground group, non-canonical mode, Linux leader start time and foreign readers. It is renamed "agent owner" because a turn is no longer required.
- *Alternative (rounds 1–3):* identify the agent by its executable and bind it to OSC arming. Rejected in round 4: Claude Code runs that never send the query (older versions, protocol off, `claude` inside tmux in the PTY) would never get a wake, a binary replaced by an update reads `claude (deleted)`, and the executable rules added brittleness that the hook peer walk does not have.
- *Alternative:* record the agent pid at launch. The shell launches the agent, so Nergal only knows the shell pid (`pty.rs:1411-1416`). Rejected.
- `claude doctor` after a SIGKILL sends no hook and no query, so it never becomes the owner; the old owner's leader is gone or has another start time, so the wake is withheld. Ctrl+Z / `fg` keeps the same pid, so wakes resume.
- **Dialogs.** The removed first-turn gate also kept wakes out of the trust screen. That screen reports root status `blocked` (existing scenario "Folder-trust prompt queues the message"); a Claude run without root status keeps hook mode `running` from `SessionStart`, so it is busy until its first `Stop`, as today. Whether the resume dialog and Codex's startup prompts report `blocked` is checked on the installed build (task 7.6); a gap becomes a regression test and a fix in this change.
- `line_may_end_turn` gates the foreground probe in the hook reader (`hooks/server.rs:536-540`); `SessionStart` joins it so the probe runs before the ack.

**D7. Send path schedules the readiness poll.** With the turn-owner branch gone, `send_to_session` decides like the drain: busy → `queued`; not ready → `queued` and schedule the poll; ready → wake. This closes the hole where a `queued` result scheduled nothing.

**D8. Requeue from notes kept per agent owner.** Invariant (from the user's requeue decision): a message the target agent did not act on never stays consumed; a duplicate delivery is acceptable. Rounds 1–4 showed that "runs" bounded by EOF, kill and `SessionEnd` miss agents that die silently (SIGKILL, crash, a lost hook). The notes therefore hang off the agent owner, which Nergal can check directly.
- `LivePty` gains `consumed: Vec<(OwnerKey, Vec<String>)>`, where `OwnerKey` is the owner's leader `(pid, start_time)` (a marker on targets without process groups). Everything below runs inside one entry update of the `live_ptys` map, so a note, a clear, an owner change and a removal never interleave.
- **Note.** The wake captures the `OwnerKey` together with its readiness decision (`ready_for_wake`) and carries it through `paste_to_session` to the settle callback (`SettleCallback`, `delivery.rs:24`). After the DB mark, `note_consumed(session, owner_key, ids)` appends to that owner's notes only if it is still the current owner; otherwise it returns `false` and the caller requeues the ids at once. `read_messages` captures the caller's current `OwnerKey` before its DB mark and does the same.
- **Clear (revised after the adversarial review).** The first rule cleared, at a turn end, only notes taken before that turn started. A wake's note lands after its own prompt started the next turn (the submit settles 250 ms after the paste), and `read_messages` always notes inside a turn, so a processed message kept its note and was requeued on every normal exit. Rule now: each owner counts turns on ONE ordered stream (Claude Code: hook `UserPromptSubmit` / top-level `Stop`; Codex: root status Working / turn end), so a turn end is never applied out of order against the next turn start. A wake records `clear_after = turn at decision + 1` (the turn its own prompt starts); `read_messages` records the turn in progress. A turn end of turn T clears notes with `clear_after <= T`. The other stream's turn ends and `agent_completed` clear nothing. The late root `Done(N)` race of round 5 disappears for Claude Code, whose root ends no longer clear notes.
- **No owner yet.** A consumption with no recorded owner (missed `SessionStart` walk, Codex before its first report, unreadable start time) is noted under an explicit no-owner key. Those notes are requeued as soon as any owner is recorded or the PTY ends.
- **Off the reader thread.** Owner replacement can happen in `apply_program_reports` on the PTY reader thread (`pty.rs:538-540, 569`). Requeues triggered there and on EOF run in `std::thread::spawn`, because the reader must never wait on the DB mutex (`pty.rs:300-301`, precedent `persist_codex_turn_marker`).
- **Scope.** Targets without process groups (Windows, frozen) record a marker that never changes, so a relaunch is not a replacement. The invariant is scoped to targets with process groups.
- **Requeue.** An owner's notes are requeued: when a new owner replaces it; when `mark_dead_if` removes the PTY (it returns the removed `LivePty`); on a disarming `SessionEnd` (`disarms_on_session_end`, `hooks/events.rs:32-34`; not `clear` or `resume`), which also clears the owner; and in the 60-second deadline sweep, for any owner whose leader pid no longer has the recorded start time. The requeue `UPDATE … SET agent_consumed_at = NULL WHERE id IN (…)` runs after the map and `session_ptys` locks are released (precedent: the instance reap at `pty.rs:2460-2466`).
- A late `SessionEnd` from an earlier process is mostly rejected by `bind_hook_event` (`hooks/server.rs:415-429`); one that slips through clears the current owner's notes into the queue: a duplicate, never a loss.
- *Alternative:* compare `agent_consumed_at` with `last_stop_at`. Both are whole seconds, and the `Stop` handler writes `last_stop_at` then drains in the same second. Rejected.
- *Alternative:* notify the sender instead. The user chose requeue.
- The notes live in memory: a Nergal crash loses them, but a crash also ends every agent run. Accepted.

**D9. Per-session open thread in the frontend.** `crossSessionActiveThreadAtom` becomes a `sessionScopedMapAtom<string>` keyed by session id, read through the active session. The `crossmsg:new` auto-select writes the thread id only into the entries of the thread's participants, background sessions included (their open thread follows their newest conversation). `crossSessionMessagesAtom` holds `{ threadId, messages }`; a fetch result whose thread is no longer the active session's open thread is dropped. `crossmsg:thread-summarized` joins the refresh listeners. `pruneSessionStateAction` already reclaims entries on permanent close.

## Risks / Trade-offs

- [A loop between two agents never stops on its own] → Accepted by the user. The panel shows the traffic, and the kill-switch stops all delivery.
- [An agent start that the hook walk misses (no hook installed, Windows/macOS frozen paths)] → The owner is then recorded at the first turn end, which is today's behavior.
- [A startup or resume dialog that does not report `blocked` receives a paste] → Task 7.6 checks the dialogs on the installed build; a gap becomes a regression test and a fix before the walk.
- [Requeue duplicates a message the agent partly handled] → The resumed agent sees the message again with its transcript context. Accepted over losing it.
- [A summary sends other sessions' message bodies to a model] → Gated by the summary opt-in of every participant's project (D5).
- [Summary cost] → One cheap headless call per close, at most one per hour of silence per thread, single-flight and semaphore-bounded, only while the feature is on.
- [Hand-set `deadline_secs: 1800` is rewritten] → No UI sets it; documented in D4.
## Migration Plan

1. Migration `036` adds three nullable columns (`summary`, `summarized_at`, `opened_at`). Old rows keep `summary NULL` until their next close.
2. Config load maps `deadline_secs` 1800 → 3600; the next save persists it and drops `msg_budget`.
3. Old closed threads reopen on the next message between their pair (the newest one wins).
4. Rollback: an older build ignores the new columns. It would close threads by its old rules again.

## Open Questions

None. Every product question was settled with the user on 2026-12-03.

## Revision 1: adversarial review fixes (2026-12-03)

- **D8 clear rule.** Replaced as described in D8 "Clear (revised …)": one ordered turn stream per agent, and a note clears at the end of the turn that processes it. Why: the first rule requeued every processed message on a normal exit (review finding 2).
- **Relay dedup.** A relay (`store_relayed_message`) skips the dedup check. Why: dedup now spans the whole pair-thread opening, so a revive with a body the session already consumed stored nothing and the revived session got no message (finding 1). Retries stay idempotent through the existing undelivered-relay lookup.
- **agent-spawned-worktrees.** Its requirement "A relayed message to a revived Codex session waits for its first completed turn" contradicted D6 and D2; this change now carries a delta for it (finding 3). The `request_session_resume` description and the worktree-gate toast follow.
- **Tool descriptions.** `send_to_session` (omitting `thread_id` reuses or reopens the pair thread) and `list_threads` (`summary`) describe the new behavior (finding 4).


## Revision 2: adversarial re-review fixes (2026-12-03)

- **Thread summaries need a tool-free backend.** Codex has no switch that turns off its shell; read-only sandbox still reads any absolute path. User decision: a thread summary runs only through the Claude Code CLI (tools, MCP and session file off, empty temp dir) or the API-key backend; with Codex or any other agent command the thread closes without a new summary. Session summaries keep running on Codex, with `--ignore-user-config`, `--ephemeral`, read-only sandbox and the empty temp dir (their input is the session's own transcript).
- **Distinct processing turn per wake.** Two wakes decided before the first wake's turn starts would share `clear_after`, so the earlier turn's end could clear the later message: a loss. Each wake reserves the next unreserved turn (`max(reserved, current) + 1`); a merged processing turn only leaves a duplicate.
- **A requeue on a live session schedules the readiness poll**, so the message is redelivered without waiting for an unrelated event.

## Revision 3: walk B1 fix (2026-12-08)

- **A reservation is taken only by a wake that pastes.** The walk showed processed messages pasted again after the tab or the app closed (Claude Code and Codex). `drain_idle` reserved the processing turn before it checked the in-flight mark and the pending list, and it runs on every idle transition, readiness poll and turn end. Each empty drain moved the reservation ahead, so a real wake got a `clear_after` several turns past the turn that processed it, its note never cleared, and the PTY end requeued it. The reservation now happens after the in-flight mark and a non-empty pending list, right before the paste. A failed paste or a failed submit gives its turn back (`release_wake_turn`, only while it is still the latest reservation). Alternatives: reserve at settle time (rejected: a second wake decided after the first submit but before its turn starts would share the turn, the loss Revision 2 fixed); cap the reservation at `current + 1` (rejected: same sharing problem).

## Revision 4: the Claude Code turn start was never sent (2026-12-08)

- **The walk still saw processed messages pasted again after the session died (Claude Code only).** The clear rule (D8) counts Claude Code turns from `UserPromptSubmit` and top-level `Stop`. Nergal stopped installing the hook that forwards `UserPromptSubmit` on 2026-06-11, when the old send-gate was removed; the only remaining entry, `inject-edits`, talks to nobody. The turn counter stayed at 0, so wake notes never cleared and the PTY end requeued them. Codex is unaffected: it counts turns from the root status the PTY reports. The Red tests of groups 5 and 7 called `begin_turn` directly, so they never exercised the installed hook set.
- **Decision (user, 2026-12-08): restore `nergal hook send user-prompt` as an async hook.** Alternatives: forward the event from the synchronous `inject-edits` hook (rejected: adds a socket round-trip to every prompt submit); count Claude Code turns by `Stop` only (rejected: a late async `Stop` could clear a message the agent has not processed, a loss). Upgrading users see the hooks-setup prompt once, because the hook status compares the settings with `HOOKS`.
