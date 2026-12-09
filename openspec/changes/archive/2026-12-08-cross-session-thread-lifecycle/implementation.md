# Implementation — cross-session-thread-lifecycle

Read `proposal.md` (why), `specs/` (what) and `design.md` (decisions D1–D9) first. Paths are repo-relative.

## Verified codebase facts (do not re-assume)

### Send path — `src-tauri/src/mcp/messaging.rs`
- `new_thread()` at 379-398 builds a thread with `status:"active"`, `max_hops`, `msg_budget` from cfg and `deadline_at`.
- Absent `thread_id`: a thread is created and inserted at 514-525 (`now + cfg.deadline_secs` at 520), before the hop, dedup and budget checks. Present `thread_id`: fetched at 510-513, missing → `thread_not_found`.
- `status != "active"` → `thread_closed` at 528-534. Participant gate 540-546, hop cap 548-564, dedup 566-574.
- Budget: `router::budget_exhausted(new_count, cfg.msg_budget)` at 578 (`router.rs:62-64`); `new_status` at 586; `update_cross_session_thread` at 589-591 writes participants, status, msg_count only (`db/cross_session.rs:65-78`). Sender result `delivered_thread_closed` at 675.
- Turn-owner gate at send: 618 (`turn_owner(to).is_none()` → `queued`, no poll). Send-path wake decision near 659 calls `ready_for_wake`.
- `store_relayed_message` 423-450 reuses a thread through `cross_session_undelivered_thread_for` (`db/cross_session.rs:122-140`) with `RELAY_FALLBACK_SECS` (377, used 440).
- `now_secs()` at 365. Sweeper `run_deadline_sweeper` 782-806, spawned `lib.rs:960-967`, every 60 s; sets `closed` and emits `crossmsg:thread-closed {thread_id, reason:"deadline"}`; no participant notification.
- Busy rule `busy_rule`/`delivery_busy` 34-47; `stop_drain_allowed` 51-53; settle `idle_since` 61-68. Readiness poll 179-217 (scheduled 258-294), backoff 1 s → 15 s, exits when not live, busy or empty.
- `read_messages` take-on-read consumes at 692-700. `cross_session_set_enabled` 813-818.

### DB — `src-tauri/src/db/`
- Tables from `src-tauri/migrations/028_cross_session.sql`; no FK to sessions; index `(to_session, agent_consumed_at)`.
- `migrate()` array `db/mod.rs:251-312`, `include_str!("../../migrations/NNN_name.sql")`, version = index + 1. Highest file is 035 (`mod.rs:300`). Next: `036_cross_session_thread_summary.sql`. An unregistered file runs nothing.
- `db/cross_session.rs`: insert 8, row mapper 29, get 48, update 65-78, set status 80-86, insert message 88, dedup `cross_session_dedup_exists` 111-118 (thread + key, no time bound), `mark_cross_session_agent_consumed` 164-189 (transaction at 170; lowering-only `deadline_at` at 179-184), delete thread 191 (transaction at 192), all threads 234, messages for thread 249, past-deadline query 305-318. Columns list constant `CROSS_THREAD_COLS`.
- Sweeper lists expired threads under one lock and closes each under a separate lock (`messaging.rs:790-799`); the send path reads (510) and writes (589) in separate `with_db` calls. No shared transaction today.
- Stop handler order (`hooks/server.rs`): `record_stop_marker` at 1456 (writes `last_stop_at` in whole seconds), then `drain_idle` at 1581.
- `SessionEnd` (`hooks/server.rs:1652-1666`) guards a late event with `agent_state.live_pty(csid)` + `program_status_armed`. `AgentState::program_status_armed` `agents/state.rs:610`, `disarm_program_status` 606.
- Summaries are opt-in, `Off` by default (`mcp/summary/mod.rs:1-4`); `Config::effective_summary_backend(project_path)` `config.rs:564`. The backends embed the instruction themselves (`agent_cli.rs:45-48`).
- `session_transcripts.last_stop_at` is `u64` seconds (`db/mod.rs:39`), written by `record_stop_marker` (`hooks/server.rs:1291-1309`, `as_secs()`), and for Codex on OSC turn end (`pty.rs:305`).

### Summarizer — `src-tauri/src/mcp/summary/`
- `INSTRUCTION` `mod.rs:30-33` (transcript-specific). Private `Summarizer::summarize(&str)` `mod.rs:61-64`. `summarize_transcript` `mod.rs:70-125` (48 KB tail at 37).
- Backends: AgentCli (`agent_cli.rs`, 120 s timeout at 22, 80-88; prompt as argument 45-48, 67) and ApiKey (`api_key.rs:36-51`).
- Runner `runner.rs:70-128`: 60 s debounce, single-flight, semaphore of 2; only caller `directory.rs:224`.

### Turn owner (to remove) and readiness
- `TurnOwner{Group(i32),Completed}`, `OwnerIdentity`, `LivePty` at `agents/state.rs:185-203`; `mark_live` 308-318 resets the owner; `record_turn_owner` 370-377, `clear_turn_owner` 394-399, `turn_owner` 401-405, plus `record_owner_identity`/`owner_identity`.
- Recording: `hooks/server.rs:573-617` (`turn_owner_for_stop` 435-443) called at 826; `pty.rs:236-252` (`osc_turn_owner`), 358-388 (`record_osc_turn_owner`) called at 569; cleared `hooks/server.rs:1656`.
- Gates: `mcp/delivery.rs` `AppBridge::ready_for_wake` 127-145 → `wake_ready` 181-200 (`Group(owner)==fg && canonical==Some(false) && idle`, or `Completed` with no readable fg); `foreign_reader_gate`/`terminal_clear_of_foreign_readers` 208-243 need `owner_identity`. Callers: `drain_idle` 398, `deliver_rename` 322, poll `messaging.rs:205`, send `messaging.rs:659`, `worktree_sessions.rs:544,574`.
- Probes: `ForegroundHandle::probe` `pty.rs:336-349`, `foreground_probe` 658-665 (tcgetpgrp + tcgetattr ICANON). Shell pid only: `set_shell_pid` `pty.rs:1411-1416`.
- `platform_proc.rs`: `descendants` 66, `is_claude_process(name, exe, cmd)` 521-531, `pgrp_of` 639, `start_time_of` 646, `exe_file_name_of` 655-659, `read_group_members` 698. Codex precedent `unsolicited_report_trusted` `pty.rs:219-231`.
- Resume: `SessionStart` → mode `running` (`hooks/events.rs:288-295`, applied `hooks/server.rs:1519-1527`); PTY reservation `mark_live` + `running` (`pty.rs:1476-1478`). The rule "A target that starts accepting a prompt is drained" (root status idle) already triggers the ready drain; the turn-owner gate is what blocks it.

### PTY end paths (requeue hooks)
- EOF `pty.rs:1351-1371` → `on_agent_pty_eof` → `mark_dead_if` 1501-1507. Kill `kill_session_pty_inner` 2447-2461. `SessionEnd` `hooks/server.rs:1652-1666`. None touch messages today.

### Config — `src-tauri/src/config.rs`
- `CrossSessionConfig` 302-337: `enabled` false, `max_hops` 4, `msg_budget` 30, `deadline_secs` 1800 (`default_deadline_secs` 324-326). File: `config.json` in Nergal's per-user config dir (469); `load`/`load_from` 476/484; `load_read_only_from` 517. No `deny_unknown_fields`. The user's file persists `deadline_secs: 1800` and `msg_budget: 30` (checked 2026-12-03).
- Backend-owned (`commands/config_misc.rs:21-28`); Settings shows only the toggle (`src/components/settings/McpSection.tsx:65-91`). TS type `src/lib/types.ts:86-88`.

### Frontend
- `src/stores/crossSession.ts`: `CrossSessionThread` 11-21 (has `msg_budget`), `crossSessionActiveThreadAtom` 56 (global), `crossSessionMessagesAtom` 59, `selectCrossSessionThreadLive` 82-92, `openCrossSessionThread` 107-110, listeners 112-157 (auto-select at 140).
- `src/components/crosssession/CrossSessionPanel.tsx` reads/writes the active thread at 45, 82, 89, 97, 147, 187-188.
- `sessionScopedMapAtom` `src/stores/sessionScope.ts:15-25`, prune 30-39; precedent `crossSessionUnreadMapAtom` `crossSession.ts:42`.

### Tests touching the removed rules
- First-turn rule: `mcp/messaging_wake_gate_tests.rs:47-94`, `mcp/worktree_sessions_resume_tests.rs:330-356+`, `mcp/worktree_sessions_resume_review_tests.rs:116-126`, `mcp/delivery_wake_ready_tests.rs`, `mcp/delivery_foreign_reader_tests.rs`.
- Owner seeded as precondition: `messaging.rs:921`, `messaging_status_tests.rs:171`, `messaging_poll_review_tests.rs:43`, `messaging_resume_tests.rs:165`.
- Recording side: `agents/turn_owner_tests.rs`, `agents/owner_identity_tests.rs`, `pty_turn_owner_tests.rs`, `pty_reader_lock_tests.rs:19,67`, `pty_unsolicited_status_tests.rs:160,171`, `hooks/hook_identity_tests.rs:129`.
- Budget close: inline tests near `messaging.rs:1018-1021` (`delivered_thread_closed`, `thread_closed`).

## Execution order

1. **G1 DB + config**: migration 036, struct/columns, new queries, config default + legacy rewrite, `msg_budget` removal.
2. **G2 Thread lifecycle** in `messaging.rs`: `close_thread`, pair lookup + reopen, sliding deadline, send-time expiry, budget removal, `list_threads` summary.
3. **G3 Summary**: `summarize_text`, `thread_summary` runner, trigger from `close_thread`.
4. **G4 Agent owner at start**: owner recorded on `SessionStart` and the OSC query, send-path poll, first-turn tests rewritten.
5. **G5 Requeue**: per-owner consumption notes, clear on the owner's turn end, requeue when the owner is gone.
6. **G6 Frontend**: per-session active thread, participant-only auto-select, stale-fetch drop, TS type update.
7. **G7 Verification**.

## Per-section plan

### G1 — DB and config
- `src-tauri/migrations/036_cross_session_thread_summary.sql`: `ALTER TABLE cross_session_threads ADD COLUMN summary TEXT;`, `ADD COLUMN summarized_at INTEGER;`, `ADD COLUMN opened_at INTEGER;`. Register it at the end of the `migrate()` array (`db/mod.rs`).
- `db/mod.rs` `CrossSessionThread`: drop `msg_budget`, add `summary: Option<String>`, `summarized_at: Option<u64>`, `opened_at: Option<u64>`. Update `CROSS_THREAD_COLS`, the row mapper and the insert (write `NULL` to `msg_budget`, `opened_at = created_at`).
- `db/cross_session.rs` (transactions use `self.conn.unchecked_transaction()`, precedent at 170 and 192):
  - `latest_pair_thread(a, b)`: newest thread with `json_array_length(participants)=2` containing both (`json_each`).
  - `reopen_cross_session_thread(id, now, deadline_at)`: `active`, `opened_at = now`, new deadline.
  - `close_cross_session_thread_if_expired(id, now) -> Option<u64>`: the conditional `UPDATE … WHERE status='active' AND deadline_at <= now`; on one changed row returns the newest message `created_at` (summary upper bound).
  - Dedup (`cross_session_dedup_exists`, 111-118) gains the `created_at >= COALESCE(opened_at, thread.created_at)` bound.
  - `cross_session_messages_between(thread_id, after: Option<u64>, upto: u64)`, `set_cross_session_thread_summary(id, summary, summarized_at)`, `requeue_cross_session_messages(ids: &[String]) -> usize`.
  - A transactional `record_cross_session_send(...)` that resolves or creates the thread (pair lookup, expiry close, reopen), checks dedup, inserts the message and writes `deadline_at = max(deadline_at, now + deadline_secs)`, returning the outcome plus an optional close upper bound. The hop and participant gates stay as today, evaluated inside it.
- `config.rs`: remove `msg_budget` + its default fn; `default_deadline_secs` → 3600; every load (`load_from` and `load_read_only_from`) maps a persisted 1800 to 3600 in memory; only the normal save writes it; the read-only loader never writes.
- `router.rs`: remove `budget_exhausted` and its tests.

### G2 — Thread lifecycle
- `close_thread(ctx, thread_id, now, reason)`: calls `close_cross_session_thread_if_expired`; only when it changed a row: emit `crossmsg:thread-closed` and request a summary with the returned upper bound (G3). The sweeper calls it per listed thread.
- Send path: replace the separate read (510) and write (589) with `record_cross_session_send`. It handles both the pair path and the explicit `thread_id` path: expired active → conditional close; closed and the sender is a participant → reopen. The `thread_closed` branch (528-534) goes away for participants; update the inline test at `messaging.rs:1018-1021`. The deadline write is `max(deadline_at, now + deadline_secs)`. After it returns, emit `crossmsg:thread-closed` and request the summary when the send closed an expired thread.
- `store_relayed_message` (423-450): resolve through the pair lookup; write `deadline_at = max(deadline_at, now + RELAY_FALLBACK_SECS)`.
- Remove the budget branch (578, 586) and the `delivered_thread_closed` status; `new_status` is always `active`.
- `list_threads` output gains `summary`.

### G3 — Summary
- `mcp/summary/`: the `Summarizer` trait takes `instruction` and a content `label`; `agent_cli.rs:45-48` and the API-key backend build their prompt from those parameters instead of the constant. `summarize_transcript` passes `INSTRUCTION` and `SESSION TRANSCRIPT` (unchanged output; its existing tests must stay green). New `pub async fn summarize_text(backend, cfg, agent_cmd, instruction, label, text)`.
- New `mcp/summary/thread.rs`: `maybe_spawn_thread_summary(app, db, thread_id, upto)` — single-flight per thread id, reuse the runner semaphore; skip when cross-session messaging is disabled, when `effective_summary_backend` (`config.rs:564`) is `Off` for any participant's project, or when a participant's project cannot be resolved; run on the global backend and agent command, like a session summary without a per-project override; build lines `<session name or short id>: <body>` from `cross_session_messages_between(thread_id, summarized_at, upto)`, keep the 48 KB tail, instruction: one sentence, at most 140 characters, plain text, what the sessions agreed or are doing. On success `set_cross_session_thread_summary(id, summary, upto)` and emit `crossmsg:thread-summarized {thread_id}`. On error log and return.
- Session names: resolve through the existing sessions table lookup used by `list_sessions` (`mcp/directory.rs`).

### G4 — Agent owner recorded at start
- Keep `TurnOwner` and `OwnerIdentity` (`agents/state.rs:185-203`); rename to an agent-owner vocabulary only where it clarifies (e.g. `record_agent_owner`). `mark_live` still resets it (308-318).
- `hooks/server.rs`: run the same owner recording as `Stop` (`record_turn_end_owner` 585-617 via `turn_owner_for_stop` 435-443) on a top-level `SessionStart`. Add `SessionStart` to `line_may_end_turn` (536-540) so the foreground probe runs before the ack. Keep the `SessionEnd` clear (1656) and make it the requeue trigger (G5).
- `pty.rs`: when the Claude OSC 7501 query is seen (538-543, where the PTY arms), record the foreground leader as the owner (same shell-group exclusion as `osc_turn_owner`, 236-252). Trusted Codex reports and root status turn ends keep recording as today (358-388, 569).
- `delivery.rs` `wake_ready` (181-200) and the foreign-reader gate (208-243): unchanged logic, now fed by an owner recorded at start. Windows marker: unchanged.
- `messaging.rs:618`: remove the `turn_owner(to).is_none()` → `queued` branch; when the target is not busy but not ready (including no owner yet), return `queued` and schedule the poll (258-294).
- Tests: rewrite the first-turn tests listed above (`messaging_wake_gate_tests.rs`, `worktree_sessions_resume*_tests.rs`, `delivery_wake_ready_tests.rs`) to: owner recorded at `SessionStart` → a resumed session delivers before its first turn; shell / vim / canonical / editor / recycled pid / `claude doctor` after a kill still withhold. Keep the recording-side tests (`agents/turn_owner_tests.rs`, `owner_identity_tests.rs`, `pty_turn_owner_tests.rs`, `hooks/hook_identity_tests.rs:129`) and add `SessionStart` and OSC-query cases.

### G5 — Requeue from per-owner notes
- `agents/state.rs` `LivePty`: add `consumed: Vec<(OwnerKey, Vec<String>)>`, `OwnerKey` = leader `(pid, start_time)` or the no-group marker. All of the following run inside one `live_ptys` entry update:
  - `note_consumed(session, owner_key, ids) -> bool`: append only when `owner_key` is the current owner; else `false`.
  - Each note gets a monotonic sequence number; `mark_turn_start(session, owner_key)` stores the current sequence at `UserPromptSubmit` and at the root status Working transition.
  - `clear_owner_notes(session, owner_key)`: on a top-level `Stop` (before the drain: `record_stop_marker` 1456 / `drain_idle` 1581) and on a root status turn end; clears only notes with a sequence below the stored turn start. Not on `agent_completed`.
  - No owner: notes go under `OwnerKey::None`; recording any owner, or `mark_dead_if`, returns them for requeue.
  - Same-leader record: keep the union of `agent_pids` (OSC record stores only the leader, `pty.rs:383`; walk stores the group, `hooks/server.rs:639`).
  - Recording a different owner returns the replaced owner's notes for requeue.
  - `end_owner(session, sender_ancestors) -> Vec<String>`: on a disarming `SessionEnd` (`disarms_on_session_end`, `hooks/events.rs:32-34`; not `clear`/`resume`) whose walk ancestors contain the owner leader pid (Linux; elsewhere as today), clears the owner and returns its notes; otherwise a late event, no-op.
  - `mark_dead_if` (`agents/state.rs:458-467`, `live_ptys.remove_if`) returns the removed `LivePty`, whose notes are requeued.
  - `stale_owner_notes() -> Vec<(session, Vec<String>)>`: owners whose leader pid no longer has the recorded start time (`start_time_of`, `platform_proc.rs:646`); called from the 60 s deadline sweeper (`messaging.rs:782-806`).
- `SessionDelivery::ready_for_wake` (`delivery.rs:42`, returns `bool` today) returns the `OwnerKey` it decided for; update every implementation and fake (`AppBridge`, `NoopDelivery`, `test_support`) and the callers in `worktree_sessions.rs:544,574` and `deliver_rename` (322).
- The wake captures the `OwnerKey` with its readiness decision (`ready_for_wake`, `delivery.rs:127-145`) and carries it through `paste_to_session` (`delivery.rs:101`) to the settle callback (`SettleCallback`, `delivery.rs:24`, today `FnOnce(bool)`). In `on_settled(true)` (103-113, 424-447): DB mark, then `note_consumed`; on `false` requeue at once. `read_messages` (`messaging.rs:692-700`) captures the caller's current `OwnerKey` before its DB mark and does the same.
- Requeue = `requeue_cross_session_messages(&ids)` + emit `crossmsg:agent-consumed`, in `std::thread::spawn` when triggered on the PTY reader thread (`apply_program_reports`, `pty.rs:538-540, 569`) or the EOF path (the reader must never take `SharedDb`, `pty.rs:300-301`), and always after the map and `session_ptys` locks are released (kill path `pty.rs:2452-2456` holds `session_ptys`; requeue after it, like the instance reap at 2460-2466).
- Add `proptest` as a dev-dependency (approved) for the invariant test.

### G6 — Frontend
- `crossSession.ts`: `crossSessionActiveThreadMapAtom = sessionScopedMapAtom<string>()`; a derived read/write atom bound to `activeSessionIdAtom`; `crossSessionMessagesAtom` becomes `{ threadId: string | null, messages }`, and a fetch result is stored only if its thread is still the active session's open thread. The `crossmsg:new` auto-select (`crossSession.ts:135-140`) writes the thread id only into the entries of the event's `from` and `to` sessions (payload already carries them, `messaging.rs:594-597`). Add `crossmsg:thread-summarized` to the refresh listeners. Type: drop `msg_budget`, add `summary`, `summarized_at`, `opened_at`.
- `CrossSessionPanel.tsx`: use the derived atom; no visual change.

## Builder coordination

- Groups run in order on one branch. G2, G3 and G4 all edit `mcp/messaging.rs`: G2 owns the send path above the delivery decision, G4 owns the delivery decision (618-675) and the poll, G3 only adds the call inside `close_thread`.
- `db/cross_session.rs` belongs to G1; later groups only call its functions.
- Known trap: a migration file not added to `migrate()` silently does nothing (memory GOTCHA). The version test checks array → version only.
- The 1800 → 3600 mapping runs on every load, so nothing needs to persist it.

## Per-phase risk

| Phase | Risk | Mitigation |
|---|---|---|
| G1 | Migration not registered | Test that `summary` is selectable after `migrate()` on a fresh DB |
| G1 | Legacy rewrite loops or clobbers | Rewrite only exactly 1800; unit test 1800 → 3600 and 900 stays 900 |
| G2 | Sweeper closes a thread a send just extended | The sweeper lists under one lock and closes under another (`messaging.rs:790-799`), so the close is conditional SQL; test the interleaving |
| G2 | Two first sends create two threads | `record_cross_session_send` is one transaction; concurrency test |
| G2 | Dedup suppresses a repeated short body forever | Dedup bounded by `opened_at`; scenario test |
| G3 | Summary blocks the send or sweeper | Spawned task; tests assert close returns before the summarizer completes |
| G3 | Summary sent without consent | Gate on `effective_summary_backend` for every participant's project; test with backend `Off` |
| G3 | Trait change alters session summaries | `summarize_transcript` passes the old instruction and label; existing summary tests stay green |
| G4 | Recording the owner at start changes rename/worktree-outcome delivery | They share `ready_for_wake`; run their existing tests (`delivery_launch_rename*`, `worktree_sessions_*`) |
| G4 | A resume dialog or Codex prompt receives a paste | Task 7.6 on the installed build; a gap becomes a test + fix |
| G4 | A `SessionStart` walk misses the agent group (fast exit, probe race) | Owner still recorded at the first turn end, today's behavior |
| G5 | An agent dies silently (SIGKILL, crash, lost hook) | Owner change and the sweep's start-time check requeue its notes; property test over random interleavings |
| G5 | Requeue under `session_ptys` stalls input | Requeue after the locks are released |
| G6 | Auto-select from other sessions' traffic overwrites the open thread | Participant-only write; scenario test |
| G6 | Map entry leaks after close | `sessionScopedMapAtom` prune covers it |

## Revision 1 — review fixes (group 7)

Verified facts (post-merge tree):
- Clear/turn-start wiring today: top-level `Stop` clears at `hooks/server.rs:1482` (before the drain), `UserPromptSubmit` marks the turn start at `hooks/server.rs:1494`; the root status Working transition marks and its turn end clears at `pty.rs:640-642`. Notes and the turn-start sequence live in `agents/state.rs` (`note_consumed` at 464).
- Relay: `store_relayed_message` `mcp/messaging.rs:379` calls `record_cross_session_send` and treats `DuplicateSuppressed` as success; dedup query `cross_session_dedup_exists` `db/cross_session.rs:114`, bounded by `opened_at`.
- Tool descriptions: `send_to_session` `mcp/mod.rs:267`, `list_threads` ~292, `request_session_resume` ~334. Worktree-gate toast `src/stores/worktreeGate.ts:98`.

Plan:
- 7.3: add a `skip_dedup: bool` to `CrossSessionSendInput`; the relay sets it; the send path does not.
- 7.4: per owner, a turn counter advanced only by the agent kind's stream (Claude Code: hooks; Codex: root status); the other stream's start/end calls become no-ops for that session. Wake notes store `clear_after = counter at decision + 1` (captured with the readiness decision in `drain_idle`); `read_messages` stores the current counter. A turn end of T clears notes with `clear_after <= T`. Locked group 5 tests that encode the old "before the turn started" rule are revised by the test-writer and re-locked, with rulings in `evidence.md`.
- 7.6: summary cap at 280 characters (one sentence asked for ≤ 140; the cap guards a model that ignores it).

## Revision 3 — walk B1 fix (group 7, tasks 7.9–7.10)

Verified facts:
- `drain_idle` `src-tauri/src/mcp/delivery.rs:457` calls `reserve_wake_turn` at line 469, before `try_mark_in_flight` (472) and before the empty-pending return (484). The settle callback notes the ids with that turn (514).
- `AgentRuntimeState::reserve_wake_turn` `src-tauri/src/agents/state.rs:510` stores `max(reserved_turn, turns_started) + 1`; `release_notes` (233) resets both counters.

Plan:
- Move the reservation after the in-flight mark and the non-empty check.
- Add `AgentRuntimeState::release_wake_turn(session, owner, turn)`: when the owner matches and `reserved_turn == turn`, set it to `turn - 1`.
- Add `ReleaseHandle` and `SessionDelivery::wake_turn_release_handle` (default no-op; `AppBridge` calls `release_wake_turn`). `drain_idle` calls it on a paste `Err` and on `on_settled(false)`.
