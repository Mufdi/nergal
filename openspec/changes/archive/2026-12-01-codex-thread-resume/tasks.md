## 1. Session probe

- [x] 1.1 Test (Red): `platform_proc::held_files` on the test process returns `Held` with a temp file it holds open (Linux-gated) and `Unsupported` off Linux; the `AgentRuntimeState` probe reports `is_live` from `live_ptys` and `held_files` `Unavailable` on Linux when the shell pid is unknown; `bootstrap` installs the probe on the Codex adapter.
- [x] 1.2 Implement `HeldFiles` and `held_files` (`cfg(target_os = "linux")` plus stub), the `SessionProbe` trait and `AgentAdapter::install_session_probe` in `src-tauri/src/agents/mod.rs`, the probe over the `AgentRuntimeState` maps and its installation in `bootstrap`. (src-tauri/src/platform_proc.rs:99, src-tauri/src/agents/mod.rs:595, src-tauri/src/agents/state.rs:203)

## 2. Rollout selection

- [x] 2.1 Test (Red): in `src-tauri/src/agents/codex/rollout_resolver.rs`, pure tests for `parse_utc_timestamp_secs` (`2026-12-01T10:00:01.123Z`, a leap day, malformed input → `None`), the `session_meta` first-line parse (root vs `parent_thread_id`, missing `timestamp`), and `select_rollout` for every scenario of "Nergal stores the Codex thread id from the rollout session_meta" and "The rollout of a session is selected by launch kind": fresh with a late file and timestamp T+1 s → bound; older timestamp T-3600 s → none; subagent → none; with `Held([...])` a same-cwd rollout created at T+600 s that is not held → none; with `Unavailable` a matching candidate → none; with `Unsupported` two fresh candidates → closest timestamp; id taken by another session → skipped; `ById` picks `U` over a newer same-cwd rollout; `Modified` picks the newest held root rollout modified after the spawn (the continued-session scenario).
- [x] 2.2 Implement `read_first_line`, `SessionMetaInfo`, `parse_utc_timestamp_secs`, `RolloutTarget` and `select_rollout`; `rollout_cwd_matches` reads only the first line. (src-tauri/src/agents/codex/rollout_resolver.rs:33, :68, :118)

## 3. Tail loop and adapter lifecycle

- [x] 3.1 Test (Red): in `src-tauri/src/agents/codex/rollout_tail.rs`, with a short real `PollSchedule` and a fake probe over a tempdir: a rollout that appears after the fast window is still attached; the sink receives `AgentThreadId { session_id, thread_id }` exactly once before any `AgentStatus`; a probe that turns not-live stops an unresolved tail within one slow interval with no report; cancel before resolution returns without a report.
- [x] 3.2 Test (Red): in `src-tauri/src/agents/codex/adapter.rs`, without `codex` on PATH (through `record_launch`, never skipped), the launch kind recorded for `resume_from` = `None`, `continue`, `resume_pick` and a UUID maps to `Fresh`, `Modified`, `Modified` and `ById`; a second `record_launch` then `start_event_pump` replaces the earlier tail and its target, while a repeated `start_event_pump` for the same launch is a no-op; `taken_ids` lists ids bound by other sessions' running tails only.
- [x] 3.3 Implement the resolve loop (each attempt in `spawn_blocking`; injected schedule, liveness stop in the resolve and attached phases, held-file read per attempt, name and mtime prefilter, info log for an unheld match, one-time report), `record_launch` and the adapter generation, tail replacement and `bound_threads`. (src-tauri/src/agents/codex/rollout_tail.rs:163, src-tauri/src/agents/codex/adapter.rs:137, :396)

## 4. Persist the thread id

- [x] 4.1 Test (Red): `HookEvent::AgentThreadId` cannot be parsed from `{"hook_event_name":"AgentThreadId","session_id":"s","thread_id":"0199a1b2-0000-7000-8000-000000000001"}`; `record_agent_thread_id` writes a valid UUID for a `codex` row, skips `../x`, skips a `claude-code` row, skips an id stored on another row (both rows unchanged), and is a no-op when the value is already stored; `Database::session_id_for_internal_id` returns the owning row.
- [x] 4.2 Add the variant (`skip_deserializing`, `mcp_mode` `None`, `session_id` arm, explicit no-op arms in the `FrontendHookEvent` conversion and the `process_event` emit match), `Database::session_id_for_internal_id` in `src-tauri/src/db/sessions.rs`, `record_agent_thread_id` in `src-tauri/src/hooks/server.rs`, and the interception in `spawn_adapter_event_consumer` before `process_event`. (src-tauri/src/hooks/events.rs:276, src-tauri/src/hooks/server.rs:876, :1325, src-tauri/src/db/sessions.rs:125)

## 5. Resume traits

- [x] 5.1 Test (Red): the default `resume_traits()` is `{ takes_launch_prompt: true, agent_revive_needs_stored_id: false }`, the Codex adapter returns `{ false, true }`, and `AgentRuntimeState::resume_traits_for` falls back to the default for an unknown agent.
- [x] 5.2 Implement `ResumeTraits`, the trait method in `src-tauri/src/agents/mod.rs`, the Codex override and the state helper. (src-tauri/src/agents/mod.rs:601, src-tauri/src/agents/codex/adapter.rs:485, src-tauri/src/agents/state.rs:367)

## 6. send_to_session revivable and the relay thread

- [x] 6.1 Test (Red): in `src-tauri/src/mcp/messaging.rs`, the three scenarios of "send_to_session says whether an inactive target can be revived" (Codex without id → `revivable` false, hint with `no recorded Codex thread` and `create_worktree_session`, no message stored; Codex with id → true with `request_session_resume`; Claude Code → true); `store_relayed_message` creates one thread with participants `[R, S]`, `msg_count` 1, a deadline of now + 7 days, and one undelivered message from R with depth 1.
- [x] 6.2 Test (Red): in `src-tauri/src/db/cross_session.rs`, consuming a relay message at time 3600 sets its thread's deadline to 3600 + `deadline_secs` and leaves a normal thread's deadline unchanged; the deadline sweeper does not close the relay thread at 1800 s before consumption, and closes it after the 7-day fallback; a reply from S in that thread after consumption is accepted by `send_to_session`.
- [x] 6.3 Add `revivable` to the inactive branch; extract the new-thread and message builders and add `store_relayed_message`; extend `mark_cross_session_agent_consumed` with the consume-time deadline and update its two callers. Existing `send_to_session` and delivery tests stay green. (src-tauri/src/mcp/messaging.rs:423, src-tauri/src/db/cross_session.rs:142)

## 7. Resume request and approval

- [x] 7.1 Test (Red): in `src-tauri/src/mcp/worktree_sessions.rs`, `request_session_resume` returns `not_revivable` for a Codex row without id (gate empty), `cross_session_disabled` for a Codex row with id and a message when cross-session is off (gate empty), `pending` for the same row without a message, and `pending` for a Codex row with id and cross-session on.
- [x] 7.2 Test (Red): `resume_delivery` refuses a Codex target without id and a Codex message when cross-session is off (nothing stored), stores the message for a Codex target (edited text wins, no `[nergal]` prefix) and returns `Stored`, returns the prefixed launch text and stores nothing for Claude Code, returns `Nothing` for a blank body, and returns an error when the store fails; a second approval of the same sender, target and body reuses the undelivered message and its thread, and the retried approval pastes exactly one wake note after the first turn.
- [x] 7.3 Test (Red): the revived Codex session's stored message is not pasted while it has no turn owner (`send_to_session` to it reports `queued`), and the first completed turn's drain pastes one wake note naming R and the body, then marks it consumed (reuse the FRI-632 delivery test doubles).
- [x] 7.4 Implement the request checks (`cross_session_enabled` from the dispatch in `src-tauri/src/mcp/mod.rs`), `resume_message_body`, `resume_delivery`, the approval order (`resume_delivery` before `resume_session`; `queue_session_prompt` only for launch text; `crossmsg:new` for a stored message), and the two tool descriptions. (src-tauri/src/mcp/worktree_sessions.rs:383, :1078, :1086, :1125, src-tauri/src/mcp/mod.rs)

## 8. Approval toast

- [x] 8.1 Test (Red): `approveWorktreeRequest` for a resumed Codex session shows the description that the message arrives after the first completed turn; a Claude Code resume keeps today's text.
- [x] 8.2 Implement the branch in `src/stores/worktreeGate.ts`. (src/stores/worktreeGate.ts)

## 9. Verification

- [x] 9.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && cargo fmt --check`, `npx tsc --noEmit` and `pnpm test` all green. (evidence in handoff/evidence.md)
- [x] 9.2 Comment audit on the diff (`git diff -U0 <base> | grep -nE '^\+\s*(#|//|/\*|\*|\{/\*)'`): WHY-only; no real machine paths in versioned files. (diff audited; no machine paths)
- [x] 9.3 Walk setup: `pnpm tauri build --bundles deb`, `sudo dpkg -i`, restart Nergal; enable cross-session messaging and agent-spawned worktrees.
- [x] 9.4 Walk: new Codex session C, wait a minute, then run one turn; the session row now stores a UUID thread id (`get_session`), the rollout `session_meta.timestamp` is within seconds of the launch, not of the first turn, and `ls -l /proc/<codex pid>/fd` lists the rollout right after the turn and again after a minute idle.
- [x] 9.5 Walk: close C. From a Claude Code session, `send_to_session` to C returns `inactive_target` with `revivable` true; `request_session_resume` with a message opens the popup; approve it. C opens its own conversation (not the newest one of the cwd); nothing is typed into it. Run one turn in C: the relayed message arrives once, naming the Claude Code session, and C can reply with `send_to_session` in that thread.
- [x] 9.6 Walk: a Codex session that never completed a turn, closed: `send_to_session` returns `revivable` false with the explanation, and `request_session_resume` returns `not_revivable` with no popup.

## 10. Codex sessions in the session directory (walk 2 fix)

- [x] 10.1 Test (Red): `codex_turn_marker` yields the bound rollout only for a Codex turn that ends with a rollout bound; the directory lists a closed Codex session with `is_live` false and never spawns a summary for it, while Claude Code still does. (src-tauri/src/pty_codex_marker_tests.rs, src-tauri/src/mcp/directory_codex_tests.rs)
- [x] 10.2 Implement the adapter's bound rollout path, `codex_turn_marker` with its write in `apply_program_reports`, and the summary skip for Codex in `describe_session`. (src-tauri/src/agents/codex/adapter.rs, src-tauri/src/agents/mod.rs, src-tauri/src/pty.rs, src-tauri/src/mcp/directory.rs)
- [x] 10.3 Walk: close a Codex session after one completed turn; from another session, `list_sessions` lists it with `is_live` false and `get_session` returns it with a null summary.
