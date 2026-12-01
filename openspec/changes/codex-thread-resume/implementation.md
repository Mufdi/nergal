# Implementation Plan: codex-thread-resume

> Grounded in the worktree branch `mufdidev/fri-635-codex-resume` (base: the integration branch with FRI-632 merged, `cd9adbe1`), symbols verified 2026-12-01. Codex facts from openai/codex tag `rust-v0.172.0`, read from source (codex was not run). `S/` = `src-tauri/src/`.

## Verified codebase facts (do not re-assume)

### Codex launch and resume
- `codex_args(resume_from, preset, version)` (`S/agents/codex/adapter.rs:96-139`): `--no-daemon` first when supported (102-104); `Some("continue")` → `resume --last` (111-114); `Some("resume_pick")` → `resume` (115); `Some(id)` → `resume <id>` (116-119); presets only on a fresh launch (124-137).
- `CodexAdapter::spawn` (`adapter.rs:220-254`) stores the spawn cwd in `session_cwds` (221-222) and drops the launch prompt on every resume (236-245, `ctx.resume_from.is_none()`).
- `start_event_pump` (`adapter.rs:276-298`) returns early when `tails` already holds the session (285-287), else starts one tail with `started_at = now` (289-292) and the stored cwd (293). `stop_event_pump` (300-306) cancels it and forgets the cwd. Its only production caller is `delete_session` (`S/commands/workspaces_sessions.rs:634`); `kill_session_pty_inner` (`S/pty.rs:2216-2248`) and `on_agent_pty_eof` (`S/pty.rs:1317-1323`) only call `mark_dead_if`. So today a tail outlives its PTY, and a relaunch after a close reuses the old tail.
- Liveness: `AgentRuntimeState::mark_live` (`S/agents/state.rs:261`) at PTY reservation, `mark_dead_if` (366-369), `live_session_ids` (468); the shell pid of the agent PTY is `shell_pid(session_id)` (333), set by `set_shell_pid` (279). `platform_proc::descendants(root)` (`S/platform_proc.rs:66-94`, sysinfo, all platforms) lists a pid's descendants. Adapters are registered in `register_supplementary_adapters` (`S/agents/registry.rs:110-115`), called from `AgentRuntimeState::bootstrap` (`S/agents/state.rs:207-230`).
- `pty.rs` resolves the resume argument for non-Claude agents (`S/pty.rs:1510-1521`): `continue` → the stored `agent_internal_session_id`, else the literal `continue`; any other value passes through. Pending launch prompts are popped from `state.pending_prompts` (1525-1529). A 6 s poller persists `adapter.agent_internal_session_id()` (1638-1664); the trait default returns `None` (`S/agents/mod.rs:726-728`) and Codex does not override it.
- Manual reopen (`src/components/layout/Sidebar.tsx:601-608`) and gate approval (`src/stores/worktreeGate.ts:91-95`) both activate the session in "continue" mode without the fresh mark.

### Codex rollout tail and resolver
- `start_rollout_tail(sessions_root, cwd, session_id, started_at, sink)` (`S/agents/codex/rollout_tail.rs:143-228`) resolves once inside its task: `find_rollout_for_cwd(.., 20 s)` when the cwd is known, else `find_rollout_after_spawn(.., 20 s)` (156-168). On failure it logs and returns (176-179): no retry.
- `find_rollout_for_cwd` (`S/agents/codex/rollout_resolver.rs:38-62`) walks every rollout (`collect_rollouts` 82-108), sorts newest mtime first, and returns the first whose first line has `payload.cwd == cwd`. `rollout_cwd_matches` (66-80) reads the whole file with `read_to_string` to get the first line.
- `extract_uuid_from_filename` (`rollout_resolver.rs:112-116`) strips only `rollout-` and `.jsonl`; for a real name it returns `<timestamp>-<uuid>`. It has no production caller (grep: only its tests).
- `StatusAcc::ingest` (`rollout_tail.rs:83-113`) ignores `session_meta` (test `unrelated_records_yield_nothing`, 467-478).
- `EventSink` = `UnboundedSender<HookEvent>` (`S/agents/mod.rs:593`). Adapter events are drained by `spawn_adapter_event_consumer` (`S/hooks/server.rs:858-879`), which calls `process_event(.., Some(&csid), true)` for each.

### Session id persistence
- `HookEvent` derives `Deserialize` with `#[serde(tag = "hook_event_name")]` (`S/hooks/events.rs:57-59`), so every variant is parseable from hook-socket JSON unless marked otherwise. Exhaustive matches over it: `mcp_mode` (`events.rs:281-304`), `session_id` (350-371), the `FrontendHookEvent` conversion (`S/hooks/server.rs:45-205`), and the emit arms in `process_event` (`server.rs:1859-1930`).
- `record_cc_conversation_id` (`S/hooks/server.rs:1279-1305`) writes `agent_internal_session_id` only for `SessionStart` of a `claude-code` row, after `is_valid_conversation_id` (`S/agents/claude_code/conversation.rs:12-16`). Called at `server.rs:1367-1372`.
- `Database::update_agent_internal_session_id(id, internal_id)` (`S/db/sessions.rs:117-124`). No query finds a session by internal id today.
- `uuid = { version = "1", features = ["v4"] }` (`src-tauri/Cargo.toml:42`); `Uuid::parse_str` is available. No date crate (`chrono`/`time`) is a dependency.

### Inactive target and revive
- `send_to_session` (`S/mcp/messaging.rs:380-...`): the inactive branch (402-408) returns `{status: "inactive_target", hint}` and stores nothing. A new thread is built at 413-428 (`originator_session`, `participants: [sender]`, `max_hops`, `msg_budget`, `deadline_at`); the message at 486-497 (`depth` from `router::reach_depth`, `dedup_key`); insert at 498, participants update at 500-508, `crossmsg:new` emit at 511-514. A target without a turn owner gets `queued` (535-538).
- `request_session_resume(ctx, cfg, requesting_session, session_id, message)` (`S/mcp/worktree_sessions.rs:381-455`): disabled (387-392), `unknown_session` (394-403), `already_live` (404-414), pending cap (415-423), enqueue with `prompt` = trimmed message and `agent` = the row's agent (431-451). Dispatch in `S/mcp/mod.rs:566-588` passes only `Config::load().agent_spawned_worktrees`.
- `approve_worktree_request` (`worktree_sessions.rs:732-872`): `take_pending`, kill-switch re-check (756-778), `resume_blocked_reason` (779-799), `resume_session` (812-819), then `queue_session_prompt(pty, session.id, text)` when the text is not blank (820-827), then `Approved` (829-845) or `Failed` (847-870).
- `resume_session` (`worktree_sessions.rs:1039-1096`) registers the agent, marks the target `running` (1079), and returns the prefixed, sanitized text `[nergal] Relayed from session … (advisory …):\n{msg}` (1083-1094), where `msg` prefers the human edit (1081-1086).
- Consumption: the wake completion marks messages consumed at `S/mcp/delivery.rs:364`, `read_messages` at `S/mcp/messaging.rs:611`, both through `Database::mark_cross_session_agent_consumed` (`S/db/cross_session.rs:139-150`). The deadline sweeper query skips threads whose `deadline_at` is NULL (`S/db/cross_session.rs:255-258`); `send_to_session` sets `deadline_at: Some(now + cfg.deadline_secs)` (`S/mcp/messaging.rs:426`).
- `drain_idle` (`S/mcp/delivery.rs:316-345`) returns 0 when cross-session is disabled (322); it reads `cross_session_undelivered_for` (`S/db/cross_session.rs:218-231`: `to_session = ? AND agent_consumed_at IS NULL`).
- Tool descriptions: `send_to_session` (`S/mcp/mod.rs:267`), `request_session_resume` (333-343).
- Test contexts: `messaging.rs` `ctx()` (796-810) and `add_live_session` (812-...); `worktree_sessions.rs` `test_ctx()` (1236-1246) and `resume_disabled_and_unknown_session` (1285-1306). `AgentRuntimeState::bootstrap()` registers the Codex adapter.

### Codex source (rust-v0.172.0)
- Fresh threads defer the rollout file until the first user turn (`codex-rs/rollout/src/recorder.rs` `deferred_creation`, ~1022; `codex-rs/core/src/session/mod.rs:6197` `ensure_rollout_materialized` after the user message).
- `session_meta.timestamp` is the thread creation time, UTC, format `YYYY-MM-DDTHH:MM:SS.mmmZ` (`recorder.rs:975-981`). `SessionMeta` carries `session_id`, `id`, `parent_thread_id`, `cwd` (`codex-rs/protocol/src/protocol.rs:3543-3568`); `SessionMetaLine` flattens it into `payload` (3663-3668).
- File name `rollout-<local timestamp>-<thread id>[_<rollout id>].jsonl` (`codex-rs/rollout/src/rollout_file_name.rs`); date directories use local time (`recorder.rs:1707-1713`).

## Execution order

1. `S/platform_proc.rs` + `S/agents/mod.rs` + `S/agents/state.rs`: `held_files` helper, `SessionProbe`, install at bootstrap.
2. `S/agents/codex/rollout_resolver.rs`: first-line reader, `session_meta` parse, UTC timestamp parse, selection by launch kind with the held-file filter.
3. `S/agents/codex/rollout_tail.rs`: resolve loop with an injected schedule and liveness stop; report the thread id once.
4. `S/agents/codex/adapter.rs`: launch kind, spawn time and generation per session; tail replacement; bound ids.
5. `S/hooks/events.rs` + `S/hooks/server.rs` + `S/db/sessions.rs`: internal `AgentThreadId` event, consumer-side persist with the one-session-per-id rule.
6. `S/agents/mod.rs` + `adapter.rs`: `ResumeTraits` with the Codex override.
7. `S/db/cross_session.rs` + `S/mcp/messaging.rs` + `S/mcp/delivery.rs`: `revivable` on `inactive_target`; shared new-thread + message builder; deadline at consume.
8. `S/mcp/worktree_sessions.rs` + `S/mcp/mod.rs`: request checks, `resume_delivery`, approval wiring, tool descriptions.
9. `src/stores/worktreeGate.ts`: Codex toast text.

## Plan

### Group 0. Session probe
- `pub enum HeldFiles { Unsupported, Unavailable, Held(Vec<PathBuf>) }`. `platform_proc::held_files(pids: &[u32]) -> HeldFiles`: Linux reads `readlink /proc/<pid>/fd/*` for each pid (a process that exited is skipped; any other read error → `Unavailable`); other targets return `Unsupported`.
- `pub trait SessionProbe: Send + Sync { fn is_live(&self, session: &str) -> bool; fn held_files(&self, session: &str) -> HeldFiles; }` in `S/agents/mod.rs`, and an `AgentAdapter::install_session_probe(&self, probe: Arc<dyn SessionProbe>)` defaulting to a no-op.
- `AgentRuntimeState` implements it over its own maps: `is_live` = `live_ptys` holds the session; `held_files` = `shell_pid` → `descendants` → `platform_proc::held_files` (`Unavailable` on Linux when the shell pid is unknown). `bootstrap` installs it on every registered adapter after registration. The probe holds clones of the `Arc` maps, not the whole state, to avoid a cycle.

### Group 1. Rollout selection (resolver)
- Add `read_first_line(path) -> Option<String>` that reads at most the first line through a `BufReader` (replaces `read_to_string` in `rollout_cwd_matches`).
- Add `SessionMetaInfo { id, cwd, created_at_secs: Option<u64>, is_root }` parsed from a first line: `type == "session_meta"`, `payload.id`, `payload.cwd`, `payload.timestamp`, root = `payload.parent_thread_id` absent.
- Add `parse_utc_timestamp_secs("2026-12-01T10:00:01.123Z") -> Option<u64>` (days-from-civil, no new crate). Unit-test leap years and the `Z` suffix.
- Add `RolloutTarget { Fresh { cwd, spawned_at }, ById { thread_id }, Modified { cwd, spawned_at } }` and `select_rollout(candidates, target, taken_ids, held: &HeldFiles) -> Option<(PathBuf, SessionMetaInfo)>`, pure over `(path, mtime, first_line)` tuples so tests need no filesystem. Rules per the codex-adapter spec. `Held(list)`: `Fresh`/`Modified` candidates must be in the list (compare canonical paths); `Unavailable`: no `Fresh`/`Modified` selection on this attempt; `Unsupported` (off Linux only): no filter, closest-timestamp tie-break for `Fresh`. A candidate that matches cwd and timestamp but is not held is logged at debug level, for the walk. `taken_ids` excludes ids bound to other sessions with a running tail.
- `ById` matches `payload.id`; it may prefilter on the file name ending `-<id>.jsonl` or `_…` but must confirm with `session_meta`.
- Remove `extract_uuid_from_filename` and its tests (dead and wrong for real names), or leave it untouched; do not use it.

### Group 2. Tail loop and report
- `start_rollout_tail` takes the `RolloutTarget`, a `taken_ids` snapshot function, the `SessionProbe` (optional) and a `PollSchedule { fast: Duration, fast_for: Duration, slow: Duration }` (production 200 ms / 20 s / 2 s) instead of the bare cwd. Each attempt runs inside `spawn_blocking` (sysinfo refresh, `/proc` reads, directory walk and first-line reads are synchronous): stop if the probe says not live; read `held_files` once; walk; select. `Fresh`/`Modified` open only files whose mtime is at or after `spawned_at` minus 5 s; `ById` matches the file name suffix first and confirms with `session_meta`.
- After attaching, send `HookEvent::AgentThreadId { session_id, thread_id }` once on the sink, before the first `read_appended`.
- Keep the existing `read_appended` and `StatusAcc` behaviour.

### Group 3. Adapter launch kind
- `record_launch(session, resume_from, now)` records `(launch kind, spawn time, generation)` per session next to `session_cwds`; `CodexAdapter::spawn` calls it before `which::which`, so tests reach it without `codex` on PATH: `None` → `Fresh`, `Some("continue" | "resume_pick")` → `Modified`, `Some(id)` → `ById`; the generation increments on every `spawn`.
- `tails` stores the generation with the handle. `start_event_pump`: same generation → no-op (today's idempotence); older generation → cancel the old handle, start a new tail. `stop_event_pump` keeps its behaviour.
- A `bound_threads: DashMap<session, thread id>` filled when the tail reports and removed when that tail ends or is replaced; `taken_ids` for a session = the values of the other entries.

### Group 4. Persist
- `HookEvent::AgentThreadId { session_id, thread_id }` with `#[serde(skip_deserializing)]`, so hook-socket JSON cannot produce it. `mcp_mode` → `None`; `session_id` arm; the `FrontendHookEvent` conversion and the `process_event` emit match get explicit no-op arms (never `unreachable!()`), although the consumer intercepts the variant first.
- `spawn_adapter_event_consumer` intercepts it before `process_event` and calls `record_agent_thread_id(&db, csid, thread_id)`.
- `record_agent_thread_id`: row exists, `agent_id == "codex"`, `Uuid::parse_str` ok, stored value differs, and `Database::session_id_for_internal_id(thread_id)` (new, `SELECT id FROM sessions WHERE agent_internal_session_id = ?1 LIMIT 1`) returns none or this session. Else log at debug and skip. Keep `record_cc_conversation_id` unchanged.

### Group 5. Resume traits
- `pub struct ResumeTraits { pub takes_launch_prompt: bool, pub agent_revive_needs_stored_id: bool }` in `S/agents/mod.rs`; trait method `fn resume_traits(&self) -> ResumeTraits` defaulting to `{ true, false }`. `CodexAdapter` returns `{ false, true }`.
- Helper `AgentRuntimeState::resume_traits_for(agent_id: &str) -> ResumeTraits` (registry lookup, default on miss).

### Group 6. Messaging and relay deadline
- In the inactive branch of `send_to_session`, read the target row; `revivable = !(traits.agent_revive_needs_stored_id && row.agent_internal_session_id.is_none())`. Add `revivable` to the JSON; the `false` hint contains `no recorded Codex thread` and `create_worktree_session`. Unknown rows keep today's hint with `revivable: true`.
- Extract `new_thread(cfg, originator, now)` and `new_message(thread, sender, to, body, depth, now)` used by `send_to_session`; add `store_relayed_message(db, cfg, sender, to, body, now) -> Result<String>` (new thread with participants `[sender, to]`, `msg_count` 1, a fallback `deadline_at` of `now + 7 days`, one message with depth 1, returns the thread id). The fallback closes the thread if the target never consumes it (for example, the session is deleted).
- `mark_cross_session_agent_consumed(ids, now, deadline_secs)`: in the same transaction, set `deadline_at = now + deadline_secs` on relay threads of those messages whose deadline is still the fallback (`deadline_at > now + deadline_secs`), so a relay thread gets the normal window from its first consumption. Update both callers (`delivery.rs:364`, `messaging.rs:611`) to pass `Config::load().cross_session.deadline_secs` (the callers already have the config or load it).

### Group 7. Resume request and approval
- `request_session_resume` gains `cross_session_enabled: bool` (dispatch passes `Config::load().cross_session.enabled`). After `already_live`: when `traits.agent_revive_needs_stored_id` and the row has no internal id → `{status: "not_revivable", hint}`; when `!traits.takes_launch_prompt`, the message is not blank and cross-session is off → `{status: "cross_session_disabled", hint}`. Both enqueue nothing.
- Pure seam `resume_delivery(db: &Database, cross: &CrossSessionConfig, traits: ResumeTraits, target: &Session, requester: &str, body: &str, now) -> Result<ResumeDelivery, String>` with `ResumeDelivery { LaunchText(String) | Stored { thread_id } | Nothing }`. It refuses a target that needs a stored id and has none, refuses a non-blank body for a non-prompt agent when cross-session is off, stores the message for a non-prompt agent, and returns the prefixed, sanitized launch text otherwise (today's format from `resume_session`).
- Approval order in the `Resume` branch: `resume_blocked_reason` → load the target row → `resume_delivery` (fails into the existing `Failed` path before anything is registered) → `resume_session` (registers, marks `running`) → `queue_session_prompt` only for `LaunchText` → emit `crossmsg:new` for `Stored`. `resume_session` stops building the text; `resume_message_body(req, edited)` picks the human edit, else the request prompt, trimmed.
- When a step after `Stored` fails (`resume_session`, the PTY queue), the `Failed` path deletes the stored thread and its message (`Database::delete_cross_session_thread`, new), so a retried request does not deliver twice.
- Keep the Claude Code path's observable result identical (same launch text, nothing stored).
- Tool descriptions: `send_to_session` mentions `revivable`; `request_session_resume` lists `not_revivable` and `cross_session_disabled`, and says a Codex message arrives after the revived session's first completed turn.

### Group 8. Frontend toast
- `approveWorktreeRequest`: when `isResume && session.agent_id === "codex"`, the description says the relayed message arrives after the session's first completed turn.

### Group 9. Codex sessions in the session directory (walk 2 fix)
- `CodexAdapter` records the rollout path next to `bound_threads` (`bound_rollouts`), resolved by thread id with `load_candidates` and guarded by the same generation check; cleared with the thread binding. `AgentAdapter::bound_rollout_path` (default `None`) exposes it.
- `pty.rs`: `codex_turn_marker` (pure) and `persist_codex_turn_marker`, called in `apply_program_reports` after `record_osc_turn_owner`; the write runs on a short thread so the PTY reader never waits on the DB mutex.
- `mcp/directory.rs` `describe_session` skips `maybe_spawn` for `agent_id == "codex"`.

## Per-phase risk

- [Group 0: `/proc/<pid>/fd` of a process owned by another user or exiting mid-read] → exited processes are skipped; any other error makes `held_files` `None` for that attempt, and the tail waits for the next poll instead of falling back to the unfiltered rule on Linux (`Unavailable` is never treated as `Unsupported`).
- [Group 1-3: polling cost on a large sessions tree] → mtime prefilter before opening files; first line only; 2 s interval after 20 s; the tail stops when the PTY is gone.
- [Group 3: a tail replaced while it reports] → the report carries the generation; the adapter drops a `bound_threads` write from an old generation.
- [Group 1: Codex writes `session_meta` without `timestamp` in some version] → `created_at_secs: None` fails the `Fresh` rule; the id stays empty and revives are refused with a reason (fail-safe).
- [Group 4: report for a missing row] → every launch path writes the session row before the spawn (`create_session`, `build_worktree_session`); the consumer's missing-row skip is only a guard.
- [Group 4: a new `HookEvent` variant becomes forgeable from the socket] → `skip_deserializing` plus a test that the JSON tag is rejected.
- [Group 7: approval stores the message but the frontend launch fails] → the message stays pending; the next manual reopen and first turn deliver it. Acceptable.
- [Group 6: the consume-time deadline changes `mark_cross_session_agent_consumed` for every thread] → the update only shortens a deadline that is later than `now + deadline_secs`, which only a relay thread's fallback is; normal threads already end earlier.
- [Group 7: Claude Code regression] → the existing resume tests and a new test that the Claude Code approval still queues the launch prompt and stores no cross-session message.

## Builder coordination

One builder is recommended (the groups share `adapter.rs` and `agents/mod.rs`). If split: Builder A takes Groups 0-4 (`S/platform_proc.rs`, the probe in `S/agents/mod.rs` and `S/agents/state.rs`, `S/agents/codex/rollout_*.rs`, the launch-kind part of `adapter.rs`, `S/hooks/*`, `S/db/sessions.rs`); Builder B takes Groups 5-8 (`ResumeTraits` in `S/agents/mod.rs`, the `resume_traits` override in `adapter.rs`, `S/db/cross_session.rs`, `S/mcp/*`, `src/stores/worktreeGate.ts`). Merge A first; B rebases and resolves `adapter.rs` by keeping both additions.

## Verification

- `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && cargo fmt --check`, `npx tsc --noEmit`, `pnpm test`.
- Walk (deb build, Nergal restarted): see tasks.md group 9.
