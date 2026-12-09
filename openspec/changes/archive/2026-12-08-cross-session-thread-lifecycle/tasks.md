Read `implementation.md` first: it holds the verified facts, execution order and Builder coordination.

## 1. DB and config

- [x] 1.1 Test (Red): migration 036 adds `summary`, `summarized_at` and `opened_at` (selectable after `migrate()` on a fresh DB); `latest_pair_thread` returns the newest two-party thread for {A,B} and ignores a three-party thread; reopen sets `active`, `opened_at` and the new `deadline_at`; the conditional close changes an expired active thread and returns its newest message time, and changes nothing for an extended or closed thread; dedup ignores messages before `opened_at`; `requeue_cross_session_messages(ids)` clears only those ids; config load maps a persisted `deadline_secs` 1800 to 3600 and keeps 900, the read-only loader never writes, and a file with `msg_budget` still loads.
- [x] 1.2 Create `src-tauri/migrations/036_cross_session_thread_summary.sql` (`summary TEXT NULL`, `summarized_at INTEGER NULL`, `opened_at INTEGER NULL` on `cross_session_threads`) and register it at the end of `migrate()` in `src-tauri/src/db/mod.rs`.
- [x] 1.3 Update `CrossSessionThread` (drop `msg_budget`, add `summary`, `summarized_at`, `opened_at`), `CROSS_THREAD_COLS`, the row mapper and the insert (`msg_budget` NULL, `opened_at = created_at`).
- [x] 1.4 Add in `src-tauri/src/db/cross_session.rs`: `latest_pair_thread`, `reopen_cross_session_thread`, `close_cross_session_thread_if_expired`, the `opened_at` dedup bound, `cross_session_messages_between`, `set_cross_session_thread_summary`, `requeue_cross_session_messages`, and the transactional `record_cross_session_send`.
- [x] 1.5 `config.rs`: remove `msg_budget`, default `deadline_secs` 3600, map a persisted 1800 to 3600 on every load (no write in the read-only loader); remove `router::budget_exhausted`.

## 2. Thread lifecycle

- [x] 2.1 Test (Red): spec scenarios "Budget exhausted", "Each message moves the deadline", "Deadline closes an idle thread via active sweep", "The same pair reopens its closed thread", "The same body after a reopen is delivered", "An active pair thread is reused", "A first message between a pair creates a thread", "Concurrent first messages create one thread", "A three-party thread is not reused by pair lookup", "The send path closes an expired thread before it reopens it", "A reply by thread_id to a closed thread reopens it", "A three-party thread reopens by thread_id", "A pending relay keeps its thread open", "A sweep does not close a thread a send just extended"; a relayed message reuses the pair thread and keeps the 7-day fallback until consumed; `list_threads` returns `summary` (null when never closed).
- [x] 2.2 Add `close_thread` (conditional close; emit and summary request only on a changed row) and use it in `run_deadline_sweeper`.
- [x] 2.3 Route the send path (pair and explicit `thread_id`) through `record_cross_session_send` with `max(deadline_at, now + deadline_secs)`; reopen a closed thread for a participant; emit the close and request the summary when the send closed an expired thread; remove the budget close, `delivered_thread_closed` and the participant `thread_closed` result.
- [x] 2.4 Route `store_relayed_message` through the pair lookup with `deadline_at = max(deadline_at, now + RELAY_FALLBACK_SECS)`.
- [x] 2.5 Add `summary` to the `list_threads` output.

## 3. Thread summary

- [x] 3.1 Test (Red): spec scenarios "First close summarizes all messages", "A reopened thread summarizes only new messages", "A message recorded after the close is left for the next summary", "A failed summary is retried on the next close", "Summaries respect the summary opt-in", "Summaries are off with the feature"; the close returns before the summarizer finishes (fake backend); existing session-summary tests stay green.
- [x] 3.2 Change the `Summarizer` trait and both backends to take an instruction and a content label; `summarize_transcript` passes today's values; add public `summarize_text`.
- [x] 3.3 Add the thread summary runner (single-flight per thread, shared semaphore, feature and opt-in gates, `<name>: <body>` lines up to the close bound, 48 KB tail, one sentence ≤ 140 chars), store the result and emit `crossmsg:thread-summarized`; call it from `close_thread`.

## 4. Agent owner recorded at start

- [x] 4.1 Test (Red): spec scenarios "Shell in the foreground", "Terminal still canonical", "Agent ready", "A resumed session receives a message before its first turn", "A resumed session at a startup dialog withholds the wake", "Another program in the foreground", "A claude command after the agent was killed is not the owner", "A suspended and resumed agent still receives wakes", "An editor opened by the agent holds the terminal", "A recycled leader pid is not the agent", "Unreadable proc withholds the wake", "A queued send schedules the poll", "An agent relaunched in the same PTY", "The shell's group never becomes the turn owner", "A first idle report is not a turn", "A Claude Code run without the OSC query still gets an owner", "A first idle report records no turn owner" (Codex).
- [x] 4.2 Record the owner on a top-level `SessionStart` (same peer walk as `Stop`; add `SessionStart` to `line_may_end_turn`) and when the Claude OSC 7501 query is seen.
- [x] 4.3 Remove the turn-owner branch at `send_to_session` and schedule the readiness poll for a `queued`, not busy target.
- [x] 4.4 Rewrite the first-turn tests (list in `implementation.md`) and add `SessionStart` / OSC-query cases to the recording-side tests; the rename and worktree-outcome delivery tests stay green.

## 5. Requeue from per-owner notes

- [x] 5.1 Test (Red): spec scenarios "Session dies before acting on a wake", "A processed message stays consumed", "A drain in the same second as Stop is still tracked", "An agent killed with SIGKILL and relaunched receives the message again", "A dead owner is found by the sweep", "A background agent completion is not a turn end", "A wake decided before SessionEnd and settled after it is requeued", "History from before this PTY is never requeued", "A note taken after the turn started is kept by a late turn end", "A consumption before any owner is recorded", "A late SessionEnd does not end the new owner", "A clear does not requeue", "The requeued message is delivered after resume"; a test that the PTY reader thread never takes `SharedDb` when an owner is replaced; a proptest over random interleavings of decide/paste/settle, `read_messages`, turn end, owner change (with and without a prior end), `SessionEnd`, EOF and sweep asserts the invariant "no message consumed after its owner's last turn end stays consumed once that owner is gone".
- [x] 5.2 Add `proptest` as a dev-dependency of `src-tauri` (approved 2026-12-03).
- [x] 5.3 Add per-owner notes to `LivePty` (`note_consumed`, `clear_owner_notes`, owner replacement returning old notes, `end_owner`, `stale_owner_notes`) inside single `live_ptys` entry updates; make `mark_dead_if` return the removed `LivePty`.
- [x] 5.4 Change `SessionDelivery::ready_for_wake` to return the `OwnerKey` (update `AppBridge`, `NoopDelivery`, `test_support`, `worktree_sessions.rs` callers, `deliver_rename`); capture the `OwnerKey` with the readiness decision and carry it through `paste_to_session` to the settle callback; mark then note, requeue at once on refusal; same for `read_messages` (owner captured before the mark).
- [x] 5.5 (revised by 7.4) Turn-scoped clearing: `begin_turn` / `end_turn` on the agent's own turn stream (hooks for Claude Code, root status for Codex), notes with their processing turn (`note_consumed_at`); no-owner notes; same-leader pid union; `SessionEnd` ends the owner only when its walk contains the owner leader; requeue on owner replacement, `mark_dead_if_notes`, disarming `SessionEnd` and stale owners found by the deadline sweep, after the locks are released and off the PTY reader thread; emit `crossmsg:requeued`.

## 6. Frontend: per-session open thread

- [x] 6.1 Test (Red): vitest for "Switching tabs restores each session's thread", "A session without an open thread shows the list", "Traffic between other sessions does not change the open thread", "A late fetch for another thread is dropped".
- [x] 6.2 Replace the global `crossSessionActiveThreadAtom` with a `sessionScopedMapAtom` plus a derived atom bound to the active session; make `crossSessionMessagesAtom` carry its thread id and drop stale results; restrict auto-select to the participants' entries; add the `crossmsg:thread-summarized` listener; update the TS thread type.
- [x] 6.3 Point `CrossSessionPanel.tsx` at the derived atom with no visual change.

## 7. Review fixes (Revision 1)

- [x] 7.1 Test (Red): frontend regression "Switching tabs restores each session's thread" with messages (`src/stores/crossSessionThreadSwitch.test.ts`); fix in `crossSession.ts` (reload on active-session change) and the reviewer's nits.
- [x] 7.2 Test (Red): "A body the session already consumed is relayed again" (agent-spawned-worktrees); "A wake processed by the turn its prompt started stays consumed", "A message read during a turn stays consumed after that turn ends", "A Codex wake clears at its own turn end", the revised "A note taken after the turn started is kept by a late turn end"; a property that a message whose processing turn ended stays consumed after the owner is gone; the THEN of "A queued send schedules the poll" (a poll is scheduled, through an injectable enabled flag).
- [x] 7.3 Relay skips the dedup check in `record_cross_session_send` (input flag); the undelivered-relay lookup keeps retries idempotent.
- [x] 7.4 Implement the revised clear rule (D8): one ordered turn stream per agent kind; notes record their processing turn (`clear_after`); a turn end of T clears notes with `clear_after <= T`; the other stream's ends and `agent_completed` clear nothing.
- [x] 7.5 Update the `send_to_session`, `list_threads` and `request_session_resume` tool descriptions and the worktree-gate toast (`src/stores/worktreeGate.ts`) to the new behavior.
- [x] 7.6 Adversarial nits: cap the stored summary length and mark it advisory in `list_threads`; remove the dead DB helpers; fix the stale doc comments (config deadline, "budget"); load workspaces once per summary run outside the DB mutex; give a requeue its own refresh event (`crossmsg:requeued`, added to the frontend listeners) instead of `crossmsg:agent-consumed`.
- [x] 7.7 Security review: the agent-CLI summarizer runs with no built-in tools and no MCP servers (claude: `--tools ""`, `--strict-mcp-config`, `--no-session-persistence`; codex: read-only sandbox), in an empty temp working dir, for both session and thread summaries; newlines in a message body are flattened before the `<name>: <body>` lines so a body cannot forge another session's line. Test (Red) first: the spawned argument list and working dir, and the flattened input.
- [x] 7.8 Re-review fixes. Test (Red) first: a thread summary with agent command `codex` or any non-`claude` command runs no summarizer (user decision 2026-12-03: skip, keep the previous summary); a session summary through Codex runs with `--ignore-user-config`, `--ephemeral`, `--sandbox read-only` and `--cd` on the empty temp dir; two wakes decided before the first one's turn starts get distinct processing turns, so the earlier turn's end never clears the later message; a requeue on a live session schedules the readiness poll; `flatten_lines` also flattens U+2028, U+2029 and U+0085.
- [x] 7.9 Test (Red): walk B1 regression (2026-12-08): after empty drains, a not-ready drain or a drain skipped while a wake is in flight, a message processed by the next turn stays consumed after the tab closes (Claude Code and Codex); a failed paste and a failed submit give their reserved turn back; a property over any mix of empty drains, not-ready drains and turns.
- [x] 7.10 `drain_idle` reserves the processing turn only when it pastes (after the in-flight mark and a non-empty pending list); a failed paste or submit releases it through `AgentRuntimeState::release_wake_turn`.

- [x] 7.11 Test (Red): walk B1 second regression (2026-12-08): setup adds an async `nergal hook send user-prompt` under `UserPromptSubmit` beside `inject-edits`, idempotently and in the wrapper form; the hook status reports not registered until then; a Claude Code `UserPromptSubmit` payload parses.
- [x] 7.12 Restore `nergal hook send user-prompt` in `HOOKS` (async) and drop it from `OBSOLETE_HOOKS`, so the Claude Code turn counter advances.

## 8. Verification

- [x] 8.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && cargo fmt --check`
- [x] 8.2 `npx tsc --noEmit && pnpm test`
- [x] 8.3 `~/.claude/skills/work/scripts/work-gates.sh <base> cross-session-thread-lifecycle`
- [x] 8.4 Manual walk (installed `.deb`): resume a Claude Code session by hand, send it a message from another session without typing in it, and confirm it arrives.
- [x] 8.5 Manual walk: two sessions exchange messages, wait past the deadline (temporarily lower `deadline_secs`), send again, and confirm the same thread reopens and `list_threads` shows a summary (summary backend on).
- [x] 8.6 Installed-build check before the walk: send a message to a Claude Code session sitting at its resume dialog and to a Codex session at a startup prompt; record the root status each reports and confirm nothing is pasted. Blocking (security review): a gap becomes a regression test and a fix in group 4 before the walk.
