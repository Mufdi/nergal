---
type: evidence
feature: cross-session-thread-lifecycle
---

# Evidence — cross-session-thread-lifecycle (FRI-658)

> Append-only, one section per task group or session. Never paste secret values.

## Planning (2026-12-03)

- iprev (opus): R1–R5 REVISE, every finding applied. Round 4 hit the convergence rule on the requeue mechanism; it was redesigned around the agent owner and round 5 confirmed the redesign holds. Reviews in `handoff/iprev/`.
- `openspec validate`: green (two warnings for requirements over 500 characters, non-blocking).

## Baseline (2026-12-03)

Branch `fri-658-thread-lifecycle` from `67e3a60f` (main).

- CI on main (`c6174f6e`, the last code commit; `67e3a60f` is docs only): clippy and `cargo test` green, the Windows and macOS compile gates green. Only `cargo fmt --check` failed: module order in `src-tauri/src/agents/codex/mod.rs`.
- Fixed before the build in its own commit `3e481075` (one line, rustfmt order). Local `cargo fmt --check` now clean.
- No other pre-existing failure recorded.

## Lanes (2026-12-03)

Two Rust lanes so their builds do not collide: DB (groups 1→2→3) on `fri-658-thread-lifecycle`; agent owner (groups 4→5) on branch `fri-658-owner` in a separate worktree, merged back before the reviewers. Group 6 (TypeScript only) on the main branch.

## Group 6 — frontend (2026-12-03)

- Red (sonnet): `src/stores/crossSessionThreadScope.test.ts`, 4 tests, all failing on assertions; `tsc` clean. Stub: `crossSessionActiveThreadMapAtom`.
- Green (sonnet): `src/stores/crossSession.ts` (per-session map + derived atom, `{threadId, messages}`, stale-fetch drop, participant-only auto-select, `crossmsg:thread-summarized` listener, type update), `CrossSessionPanel.tsx`, `src/lib/types.ts` and `McpSection.tsx` (`msg_budget` removed; `deadline_secs` fallback 3600 to match the backend default).
- `npx tsc --noEmit`: exit 0. `pnpm test`: 144 files, 1547 tests passed. Lock hash unchanged.
- UI brief skipped: no visual change in this group (the panel redesign is FRI-657).
- Commit `d298cd67`.

## Group 1 — DB and config (2026-12-03)

- Red (sonnet): `db/cross_session_thread_lifecycle_tests.rs` (21), `config_cross_session_deadline_tests.rs` (4). 19 failed on assertions or the missing column, 6 guards passed. Stubs for the new `Database` functions and the send input/outcome types.
- Green (sonnet): migration 036 registered last in `migrate()`; `CrossSessionThread` without `msg_budget`, with `summary`, `summarized_at`, `opened_at`; the new queries and the transactional `record_cross_session_send`; config default 3600 and the in-memory 1800 → 3600 mapping on both loaders; `router::budget_exhausted` removed; minimal `messaging.rs` edit (budget branch and `delivered_thread_closed` removed). Deleted tests: `router::tests::budget_exhausts_at_cap`, `messaging::tests::budget_exhaustion_closes_thread` (removed rule only).
- Locked-test conflict, ruling (orchestrator): the helper `recorded()` hard-coded `depth: 1`. The spec's depth rule adds 1 only for a new participant, and `router::sender_level` / `reach_depth` implement that. Test wrong: the test-writer made the helper take the depth (0 for replies between existing participants) and the file was re-locked. No other assertion changed.
- rustfmt on the two locked test files (formatting only), re-locked.
- `cargo clippy --all-targets -- -D warnings`: clean (only the pre-existing unused `pulldown-cmark` manifest note). `cargo test --lib`: 2272 passed, 0 failed, 5 ignored. `cargo fmt --check`: clean.

## Group 2 — thread lifecycle (2026-12-03)

- Red (sonnet): `mcp/messaging_thread_lifecycle_tests.rs`, 16 tests; 14 failed on assertions, 2 guards. Seams added as stubs: `SessionDelivery::request_thread_summary` (default no-op, group 3 implements it in `AppBridge`), `messaging::close_thread`, `messaging::sweep_expired_threads`.
- Green (sonnet): `send_to_session` and `store_relayed_message` go through `record_cross_session_send`; `close_thread` / `sweep_expired_threads` / `announce_close`; `run_deadline_sweeper` calls the sweep; `list_threads` returns `summary`; `new_thread` / `new_message` removed (no callers); `db/mod.rs` re-exports the send input/outcome types.
- Changed test: `messaging_resume_tests.rs` `two_relayed_messages_get_separate_threads` → `two_relayed_messages_share_the_pair_thread` (D1 removes one thread per relay).
- Accepted deviation: a relay that closes an expired thread before reopening it emits no close event and requests no summary (`store_relayed_message` has no delivery handle). The next close summarizes from `summarized_at`, so no message is left out.
- Locks unchanged. `cargo clippy --all-targets -- -D warnings`: clean (pre-existing `pulldown-cmark` note). `cargo test --lib`: 2288 passed, 5 ignored. `cargo fmt --check`: clean.

## Group 3 — thread summary (2026-12-03)

- Red (sonnet): `mcp/summary/thread_tests.rs`, 9 tests; 7 failed on assertions, 2 guards (opt-in and feature gates). Stubs: `THREAD_INSTRUCTION`, `ThreadSummaryOutcome`, `ThreadSummaryEnv`, `run_thread_summary`, `spawn_thread_summary`, `summarize_text`.
- Green (sonnet): `Summarizer` takes instruction + label (`summarize_transcript` passes the old instruction and `SESSION TRANSCRIPT`, so its prompt is byte-identical; the API-key backend uses the instruction as system message, as before); `summarize_text`; `summary/thread.rs` runner (single-flight per thread, shared semaphore, feature + per-participant opt-in gates, previous summary + `<name>: <body>` lines, 48 KB tail by whole lines, store + `crossmsg:thread-summarized`); `AppBridge::request_thread_summary` spawns it and returns at once.
- Deviations (accepted): a close that arrives while the same thread is being summarized is dropped, not queued; the next close covers the gap through `summarized_at`. An empty model answer counts as a failure and stores nothing. The real env resolves session name and project through `get_workspaces()` on the managed DB.
- Orchestrator: module doc no longer names the issue.
- Locks unchanged. `cargo clippy --all-targets -- -D warnings`: clean (pre-existing `pulldown-cmark` note). `cargo test --lib`: 2297 passed, 5 ignored. `cargo fmt --check`: clean.

## Group 4 — agent owner recorded at start (2026-12-03, branch `fri-658-owner`)

- Red (sonnet): `hooks/agent_owner_tests.rs`, `mcp/messaging_agent_owner_tests.rs`, `mcp/delivery_agent_owner_tests.rs`, `pty_agent_owner_tests.rs`; 12 tests, 7 failed on assertions, 5 guards. Editor, recycled pid and unreadable proc stay covered by `delivery_foreign_reader_tests.rs`. Stub: `record_query_owner`.
- Green (sonnet): owner recorded on a top-level `SessionStart` (`record_turn_end_owner`, `line_may_end_turn` probes before the ack) and at the Claude OSC 7501 query (`record_query_owner`, shell group excluded); Codex leader recorded on a first `idle` report with no owner; same owner keeps the identity and the pid union; the send path's turn-owner branch removed (a not-busy, not-ready target is `queued` and polled).
- Changed tests (task 4.4): `messaging_wake_gate_tests.rs` (first-turn test → a not-ready target is queued and nothing pasted; new: a ready target without a completed turn is pasted), `worktree_sessions_resume_tests.rs` (a revived ready session is pasted into before its first turn), `pty_unsolicited_status_tests.rs` (renamed; same assertion), `pty_reader_lock_tests.rs` (dropped the `(None, Idle)` row: it forbade probing on the first idle report, which the locked Codex first-idle test requires).
- Orchestrator: removed a WHAT doc comment on `record_query_owner`, rewrapped two long doc lines.
- `cargo clippy --all-targets -- -D warnings`: clean. `cargo test --lib`: 2262 passed, 5 ignored. Commit `18940a33`.

## Group 5 — requeue from per-owner notes (2026-12-03, branch `fri-658-owner`)

- Red (sonnet): `db/cross_session_requeue_tests.rs` (contract header + the proptest for the invariant "no message consumed after its owner's last turn end stays consumed once that owner is gone"), `mcp/messaging_requeue_tests.rs`, `pty_requeue_reader_tests.rs`; 20 tests, 16 failed on assertions, 4 guards. `proptest = "1"` added as a dev-dependency (approved 2026-12-03). Commit `c5640e95`; branch `fri-658-thread-lifecycle` merged in at `8361c3dd` for `requeue_cross_session_messages`.
- Green (sonnet): `OwnerKey`, sequence-numbered per-owner notes in `LivePty`, `note_consumed` / `mark_turn_start` / `clear_owner_notes` / `end_owner` (by walk ancestors) / `stale_owner_notes` (Linux; empty stub elsewhere because `start_time_of` has no value there) / `mark_dead_if_notes`; `ready_for_wake` returns `Option<OwnerKey>`; `SessionDelivery::note_handle()`; `drain_idle` captures the owner at the decision and, on settle, marks then notes, requeuing at once when the note is refused; `read_messages` does the same; requeue off the PTY reader thread (`requeue_off_reader`) and after `session_ptys` is released on kill; the sweeper requeues stale owners.
- Deviations (accepted): the settle callback keeps `FnOnce(bool)`; the owner key travels in the `drain_idle` closure and the note goes through `note_handle()`. No-owner notes are not cleared by a turn end (the proptest found the loss case); they are released when an owner is recorded or the PTY ends. `mark_dead_if` keeps `()`; `mark_dead_if_notes` returns the notes.
- Changed tests: the `ready_for_wake` fakes in `outcome_inflight_tests.rs`, `worktree_sessions_resume_tests.rs`, `worktree_sessions_resume_review_tests.rs` (trait signature).
- `cargo test --lib`: 2303 passed, 5 ignored; clippy and fmt clean. Commit `2ec0298a`.

## Merge of the two lanes (2026-12-03)

- `fri-658-owner` merged into `fri-658-thread-lifecycle`. Conflicts: `run_deadline_sweeper` (kept group 2's `sweep_expired_threads` and added group 5's stale-owner requeue), the test `mod` lines, `.red-tests`.
- Locked-test adjustment (orchestrator, mechanical): the `Recorder` fake in `messaging_thread_lifecycle_tests.rs` returned `bool` from `ready_for_wake`; the trait now returns `Option<OwnerKey>`. Changed to `Some(OwnerKey::NoOwner)` (same meaning: ready) and re-locked. No assertion changed.
- `cargo clippy --all-targets -- -D warnings`: clean (pre-existing `pulldown-cmark` note). `cargo test --lib`: 2328 passed, 0 failed, 5 ignored. `cargo fmt --check`: clean. `npx tsc --noEmit`: exit 0. `pnpm test`: 144 files, 1547 tests passed.

## Gates on the merged branch (2026-12-03)

`~/.claude/skills/work/scripts/work-gates.sh 67e3a60f cross-session-thread-lifecycle`:

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | WARN | `Cargo.toml` / `Cargo.lock` changed: only the `proptest` dev-dependency (approved); no runtime dependency added |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| 2. Red locks | PASS | 12 locked files unchanged |

Gates 1–3 (clippy, tests, fmt, tsc, vitest) in the merge section above.

## Reviewers (2026-12-03)

- Frontend (sonnet): 3 Important (detail view empty after a session switch and for a background participant; no test for it), 4 Nits. Fixed: regression test `src/stores/crossSessionThreadSwitch.test.ts` (4 tests, Red then locked) and the reload on active-session change in `crossSession.ts`; 3 nits fixed (mark-seen gated on the loaded thread, comment style, one `DEFAULT_THREAD_DEADLINE_SECS` constant); the setter no-op without an active session kept (intended). `pnpm test`: 145 files, 1551 passed. Commit `c54d1f5b`.
- Adversarial (opus): 5 Important, 5 Nits (see `REVIEW.md`). Accepted all; Revision 1 in `design.md`, spec deltas updated (new requirement "A note clears when the turn that processed it ends"; new delta for agent-spawned-worktrees), tasks 7.2–7.6. Commit `d41ddbe3`.
- Security (opus): FAIL, 2 Important (summarizer runs with default tools in the app's cwd; dialogs exposed without the first-turn rule), 2 Nits. Task 7.7 added; task 8.6 marked blocking.

## Group 7 — Red (2026-12-03)

- Test-writer (sonnet): `db/cross_session_turn_clear_tests.rs` (new clear rule + the duplicate-side proptest), `mcp/messaging_relay_review_tests.rs` (relay of an already consumed body), `mcp/messaging_poll_scheduled_tests.rs` (a poll is scheduled, through an injected enabled flag), `mcp/summary/isolation_tests.rs` (summarizer argument list, empty temp working dir, flattened newlines).
- Locked-test revision, ruling (orchestrator): the revised spec wins over the group-5 tests that encoded "clear only notes taken before the turn started". In `db/cross_session_requeue_tests.rs` the helpers `consume` / `turn()` moved to `note_consumed_at` / `begin_turn` / `end_turn(Hooks)`, `a_note_taken_after_the_turn_started_is_kept_by_a_late_turn_end` became `…_of_the_other_stream` (same assertion), and the loss-side proptest oracle now uses the processing turn. No assertion was weakened. File re-locked.
- Stubs: `TurnStream`, `begin_turn`, `end_turn`, `current_turn`, `note_consumed_at` (`agents/state.rs`); `send_to_session_with` with an `EnabledSource` (`mcp/messaging.rs`); `SpawnPlan` / `spawn_plan` (`mcp/summary/agent_cli.rs`).
- Run: `cargo test --lib -- requeue turn_clear_tests relay_review_tests poll_scheduled_tests isolation_tests` → 24 passed, 14 failed, all on missing behavior.

## Group 7 — Green (2026-12-03)

- Builder (sonnet): relay skips dedup (`record_cross_session_send_checked(input, dedup)`, relay passes `false`); revised clear rule (`TurnStream` per agent kind — Codex `RootStatus`, others `Hooks`; `begin_turn` / `end_turn` / `current_turn` / `note_consumed_at`; `drain_idle` captures `current_turn + 1` with the readiness decision; `read_messages` notes at the current turn; old `mark_turn_start` / `clear_owner_notes` removed); tool descriptions and the worktree-gate toast; summary cap 280 chars in `run_thread_summary`, advisory wording in `list_threads`, dead DB helpers removed (`update_cross_session_thread`, `set_cross_session_thread_status`), stale docs fixed, workspaces read once per run, `crossmsg:requeued` event (frontend listener added); summarizer isolation (`spawn_plan`: claude `--tools "" --strict-mcp-config --no-session-persistence`, codex `--sandbox read-only --skip-git-repo-check`, prompt last, fresh empty temp dir per run removed on drop, also for session summaries; newline flattening); injected `EnabledSource` honored by both poll calls.
- Deviations (accepted): the dedup switch is a parameter, not a `CrossSessionSendInput` field (a locked test builds that struct); `spawn_plan` creates the temp dir when planning, so the isolation tests leave empty temp dirs; `SessionDelivery::current_turn` defaults to 0 so locked fakes compile.
- Changed test: `src/stores/worktreeGateResumeToast.test.ts` (not locked) pinned the old toast text.
- Orchestrator: the reader-path requeue (`pty.rs` `requeue_off_reader`) also emits `crossmsg:requeued`; its locked test expected the old event name: updated (event name only) and re-locked. Removed three WHAT doc comments.
- `cargo clippy --all-targets -- -D warnings`: clean (pre-existing `pulldown-cmark` note). `cargo test --lib`: 2345 passed, 0 failed, 5 ignored. `cargo fmt --check`: clean. `npx tsc --noEmit`: exit 0. `pnpm test`: 145 files, 1551 passed.
- `work-gates.sh 67e3a60f`: 6a/6b/6c/6d PASS, 17 locked files unchanged, deps WARN (proptest dev-dependency only).

## Adversarial re-review and group 7.8 Red (2026-12-03)

- Re-review (opus): the 5 earlier Important FIXED; Security 1 fixed for Claude Code, not for Codex; 2 new Important (Codex summarizer still has a shell; task 5.5 text stale) and 5 Nits (two wakes before one turn could share a processing turn → loss; a live-session requeue schedules no drain; non-`claude` agent command gets no isolation; Unicode line separators not flattened).
- User decision (2026-12-03): thread summaries run only on a tool-free backend (Claude Code CLI or API key); with Codex or any other command the thread closes without a new summary. Revision 2 in `design.md`; task 7.8; task 5.5 rewritten.
- Red (sonnet): `mcp/summary/thread_rereview_tests.rs`, `mcp/summary/codex_isolation_tests.rs`, `db/cross_session_wake_reserve_tests.rs`, `pty_requeue_poll_tests.rs`; 21 tests, 14 failing on assertions, 7 guards. Stubs: `ThreadSummaryEnv::agent_cli_binary`, `AgentRuntimeState::reserve_wake_turn`, `pty::requeue_off_reader_then`. Possible flake noted by the test-writer (2 s wait in `pty_requeue_poll_tests` under compile load); watched in Green.
- The `.deb` build started before this Red step was stopped (the tree changed under it); it is rebuilt after Green.

## Group 7.8 — Green (2026-12-03)

- Builder (sonnet): `reserve_wake_turn` (`max(reserved, current) + 1`, reset with the owner's notes) used by `drain_idle`; `requeue_off_reader_then` schedules the readiness poll after a requeue while the session still has a PTY, used by every requeue path (refused note, `read_messages` refusal, owner replacement, sweeper); `run_thread_summary` skips the agent-CLI backend unless the binary is `claude` (`ThreadSummaryEnv::agent_cli_binary`); Codex plan adds `--ignore-user-config`, `--ephemeral`, `--cd <temp dir>`; `flatten_lines` covers U+2028, U+2029, U+0085.
- Flake check: `pty_requeue_poll_tests` passed 5 of 5 runs.
- Locked-test conflict, ruling (orchestrator, lint only): unused `use crate::config::SummaryConfig;` in `thread_rereview_tests.rs` broke `clippy --all-targets -D warnings`; removed and re-locked. No assertion changed.
- `cargo clippy --all-targets -- -D warnings`: clean (pre-existing `pulldown-cmark` note). `cargo test --lib`: 2366 passed, 0 failed, 5 ignored. `cargo fmt --check`: clean. Frontend untouched in this step (`pnpm test` 1551 passed per the Builder).

## Walk B1 regression — tasks 7.9–7.10 (2026-12-08)

- Walk result: A1 PASS, A2 PASS, B1 FAIL. A message already processed was pasted again after the tab or the app closed and the session was opened again (Claude Code first, then Codex). C1 and C2 not run yet.
- Root cause: `drain_idle` reserved the processing turn before the in-flight check and the empty-pending return. It runs on every idle transition, readiness poll and turn end, so empty drains pushed `reserved_turn` ahead; a real wake's `clear_after` landed past the turn that processed it, its note never cleared, and the PTY end requeued it. A failed paste or submit leaked its reservation the same way.
- Red (test-writer, sonnet): `src-tauri/src/mcp/delivery_wake_reserve_drain_tests.rs`, 10 tests including a proptest over empty drains, not-ready drains and turns; locked (`4d940984`). Against signature stubs: 7 failed on the pending assertion, 3 passed (not-ready drain already returns before the reservation; the two "release does nothing" cases are trivially true on a no-op).
- Fix (orchestrator, main thread, S): reservation moved after the in-flight mark and the non-empty check; `AgentRuntimeState::release_wake_turn` gives the turn back only while it is the latest reservation; `SessionDelivery::wake_turn_release_handle` (default no-op, `AppBridge` real) called on a paste `Err` and on `on_settled(false)`.
- Gates: `cargo test --lib`: 2376 passed, 5 ignored. `cargo clippy --all-targets -- -D warnings`: clean (pre-existing `pulldown-cmark` note). `cargo fmt --check`: clean. `work-gates.sh main`: 6a/6b/6c/6d PASS, 22 locks unchanged, deps WARN (proptest dev-dependency only). Frontend untouched.

## Walk B1 second regression — tasks 7.11–7.12 (2026-12-08)

- Walk 3: D1–D3 (FRI-669) PASS. B1 FAIL again for Claude Code only: a processed message came back once the session really died (toast expired, or app closed); with the toast cancelled the PTY lived and nothing repeated.
- Root cause: no installed hook forwards `UserPromptSubmit`. `nergal hook send user-prompt` had been in `OBSOLETE_HOOKS` since 2026-06-11 (send-gate removal); the only entry left, `inject-edits`, sends nothing. Evidence on the user's machine: the `UserPromptSubmit` hooks list holds only the wrapper `inject-edits` command. The Claude Code turn counter stayed at 0, so wake notes (`clear_after >= 1`) never cleared. Notes from `read_messages` (`clear_after = 0`) did clear, which matches the session that did not repeat. Codex unaffected (root-status stream).
- Why earlier tests missed it: the clear-rule tests call `begin_turn` directly; none checked that the installed hook set produces the event.
- User decision: restore the async hook (alternatives in design Revision 4).
- Red (test-writer, sonnet): 4 tests appended to `src-tauri/src/setup_status_tests.rs` (add beside `inject-edits`, idempotent, status unregistered until setup, wrapper form) fail today; 1 pin in `src-tauri/src/hooks/events_review_tests.rs` (a full Claude Code payload parses) passes. Locked.
- Locked-test ruling (orchestrator, formatting only): `cargo fmt` reflowed one assertion in `setup_status_tests.rs`; re-locked, no assertion changed.
- Fix: `nergal hook send user-prompt` (async) back in `HOOKS`, removed from `OBSOLETE_HOOKS`.
- Gates: `cargo test --lib` 2381 passed, 5 ignored; clippy clean (pre-existing `pulldown-cmark` note); fmt clean; `work-gates.sh main`: 6a–6d PASS, 24 locks unchanged.
- Upgrade path: the startup dialog "Connect Nergal to Claude Code" appears because the hook status compares the settings with `HOOKS`; the user picks Configure.
- Locked-test ruling (orchestrator, fixture literal only): a pre-existing test in `setup_status_tests.rs` held a real home path in an unasserted fixture command; the git path hook blocked the commit. Rewritten to the file's `/home/u/` placeholder; re-locked.

## Walk complete (2026-12-08)

- Installed `.deb` from `1e138962`. A1, A2 (8.6) PASS; E1 hook setup prompt PASS; B1, B2, B3 (Claude Code and Codex, tab close and app close) PASS; C1, C2 (deadline lowered to 30 s, restored to 3600 s afterwards) PASS.
- Final gates on this tree: `cargo test --lib` 2381 passed, clippy and fmt clean, `npx tsc --noEmit` clean, `pnpm test` 1574 passed, `work-gates.sh` PASS.
