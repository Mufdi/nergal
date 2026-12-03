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
