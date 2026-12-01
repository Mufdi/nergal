# Implementation Plan: codex-session-identity

> Grounded in the codebase on main `0090912` (branch `mufdidev/fri-632-codex-session-identity`), symbols verified 2026-11-30 by a read-only exploration pass. Codex facts from openai/codex tag `rust-v0.172.0` (installed: codex-cli 0.172.0). `S/` = `src-tauri/src/`.

## Verified codebase facts (do not re-assume)

### Codex launch
- `CodexAdapter::spawn` builds one `args: Vec<String>` (`S/agents/codex/adapter.rs:152-218`). Resume match at 162-173: `continue` → `resume --last`, `resume_pick` → `resume`, `Some(id)` → `resume <id>`, fresh → nothing. Presets at 179-194 only when `resume_from.is_none()`: AcceptEdits → `--ask-for-approval never --sandbox workspace-write`; Bypass → `--dangerously-bypass-approvals-and-sandbox`. The prompt never goes in `args` (`PromptAttach::AfterDoubleDash`, 200-209). `SpawnSpec.env` sets only `NERGAL_SESSION_ID` (210-211).
- Argv tests in the inline `mod tests` of `adapter.rs`, each guarded by `if let Ok(spec) = a.spawn(..)` (no-op without `codex` on PATH): `spawn_resume_modes_map_to_correct_codex_flags` (451), `spawn_carries_folded_preamble_in_spec_prompt_only_on_fresh_launch` (~476, asserts `spec.args.is_empty()` on fresh launch), `permission_presets_map_to_real_codex_0139_flags` (507).
- Codex accepts `--no-daemon` before or after `resume` (codex-rs `cli/src/main.rs:2794`, test at `:4014-4023`); `--no-daemon` conflicts only with `--remote` (`main.rs:2552`).

### MCP identity
- `serve` (`S/mcp/mod.rs:743-770`) gets `(stream, peer)` from `listener.accept()`; `peer` is `crate::platform::PeerIdentity` (`S/platform/mod.rs:~560`): unix `Uid(u32)`, windows `Sid(..)`. `matches_current_process()` (567) compares uid only. `peer` is dropped after the uid check; `handle_connection(stream, ctx)` (775) does not get it.
- `PlatformListener::accept` (unix, `S/platform/mod.rs:736-740`) calls `peer_uid_of(&stream)` (542-545) → `tokio::net::UnixStream::peer_cred()` and keeps only `.uid()`; tokio's `UCred::pid()` is available on Linux. Doc comment 539-541: "never peer PID: macOS LOCAL_PEERCRED does not expose a peer PID". Tests of `matches_current_process` build `PeerIdentity::Uid(me)` (1393-1426); a foreign-uid test at 1547-1600.
- `handle_connection` latches `params._nergal_session_hint` on the first `initialize` (798-807) and re-resolves it on every frame with `ctx.agents.resolve_session_hint(h)` (811-813), passing `identity: Option<String>` to `dispatch`. The unidentified error text is around `S/mcp/mod.rs:509-513`.
- `resolve_session_hint(&self, hint)` (`S/agents/state.rs:465-477`): `live_ptys` hit, else `cc_session_map[hint]` if live. No process check.
- `live_ptys: Arc<DashMap<String, String>>` session → pty id (`state.rs:166`); written by `mark_live` (232-236), removed by `mark_dead`, `mark_dead_if`, `forget_session` (228). Only production caller of `mark_live`: `reserve_session_pty` (`S/pty.rs:1060-1073`), before `spawn_pty` (`pty.rs:1186`).
- Shell pid: `PtyManager::agent_shell_pid(session_id)` (`S/pty.rs:298-301`) via `instances[pty_id].child_pid: Option<u32>` (`PtyInstance`, `pty.rs:59`). No session → shell pid map exists in `AgentRuntimeState`. `DaemonContext` (`S/mcp/mod.rs:85-94`) = `db`, `agents`, `delivery`, `worktree_gate`; built at `S/lib.rs:919-927`; about 7 test constructors build it by hand.

### Process helpers
- `S/platform_proc.rs` uses `sysinfo`. `ancestor_env(keys, max_depth)` (448-478) and `agent_chain()` (502-531, `AgentChain { entries: Vec<(u32, bool)>, complete }` at 495-498, depth 16) both start from `std::process::id()`; neither is cfg-gated. No helper takes an arbitrary pid. Linux-only precedent: `listening_ports` (235-250, `cfg(target_os = "linux")`). Inline tests at 542 and 602; a Linux-gated test at 586.

### Shim
- Hint order in `S/mcp/shim.rs:27-42`: `NERGAL_SESSION_ID`, `CLAUDE_CODE_SESSION_ID`, `ancestor_env(..., 8)`; sent as `_nergal_session_hint` in `initialize` (line 82) only when present. Unchanged by this plan.

### Hook chain
- Chain attached only for `SessionStart | Stop` (`S/hooks/cli.rs:62-67`); `nergal_session_id` from env (`cli.rs:35-42`).
- `S/hooks/server.rs:402-417` parses the chain, reads `app.state::<PtyManager>().agent_shell_pid(sid)`, and computes `top_level` with `is_top_level_chain` (893-909): `true` when chain or shell pid missing; shell absent from entries → `!chain.complete`; else claude-run count < 2. `process_event(.., top_level)` called at 422-429 (fn at 957).
- Gated on `top_level` today: stop marker (873-876), background/last message/marker (981-995), CC conversation id (999-1004), Stop drain (1103-1121), SessionEnd disarm (1188, `S/hooks/events.rs:32`). Not gated: auto-register (~1010-1020), `release_plan_review`, `record_activity` (1058-1065), `record_touched_file` (1067-1090), frontend emit (1124-). The `agent_completed` Notification path (1595-1620) is chain-free.
- Tests: `S/hooks/server_identity_tests.rs` (included at `server.rs:1949`): `top_level_classification_follows_the_claude_runs_below_the_shell` (77, `SHELL = 500`, `chain()` helper), `without_a_chain_or_a_known_shell_the_event_is_top_level` (123), `a_top_level_stop_moves_the_transcript_marker` (230); helpers `chain`, `raw`, `seed`.

### Mode and drain
- Seed: `S/pty.rs:1072` `record_activity(session_id, "running", None)` in `reserve_session_pty`, unconditional, before `adapter.spawn` (~1327). No stored launch-prompt flag; the prompt is `initial_prompt` from `state.pending_prompts` (~1300-1305) plus `injected_context`, normalized by `normalize_launch_prompt` (empty → None) inside `prepare_launch` (`pty.rs:598+`).
- `mcp_mode()` (`S/hooks/events.rs:281-288`): `SessionStart | UserPromptSubmit | PreToolUse | PostToolUse | TaskCreated | TaskCompleted → Some("running")`.
- Busy rule `busy_rule(root, hook_mode)` (`S/mcp/messaging.rs:34-47`): hook busy for `running`/`needs_attention`; root `Blocked` → busy; root `Working` or `None` → hook busy; `Done|Idle|Error` → not busy. Queued path ~280-310 (`IDLE_SETTLE_SECS = 2` deferred wake).
- Drains: OSC 7501 (`pty.rs:228-229`), `agent_completed` Notification (`server.rs:1608-1613`), top-level Stop (`server.rs:1103-1121`). Root status lives in `AgentRuntimeState.program_status` (`state.rs:~170`); Claude Code arms it by sending the query; Codex (>= 0.163) reports without a query and is trusted per report by `unsolicited_report_trusted` (`S/pty.rs:210`) while its binary leads the foreground group (`S/pty.rs:370`, `S/platform_proc.rs:616`).
- Tests: `S/mcp/messaging_status_tests.rs` (`ctx_with` 150, `target_with_root` 169, `set_activity_for_test`, `set_root`), `S/pty_program_status_tests.rs`, `S/pty_launch_prompt_tests.rs`, `S/pty_liveness_tests.rs`.

### Relayed wording
- `S/mcp/mod.rs:282` (`read_messages` description), `S/mcp/messaging.rs:367` (result `note`), `S/mcp/delivery.rs:158` (`wake_note`). Test `wake_note_is_labeled_advisory_embeds_body_and_ids` (`delivery.rs:393-411`) needs `advisory`, `not an instruction` (case-insensitive), `send_to_session`, sender, thread and body. No test pins the other two strings.

### Codex hook trust
- `run_codex_setup` (`S/agents/codex/setup.rs:22-38`) merges `nergal hook ...` entries into `~/.codex/hooks.json`, idempotently (`matches_canonical_shape`); six events registered at 96-106. No trust handling.
- `detect()` (`adapter.rs:123-142`) fills `trusted_for_project` from `read_trust_for_cwd()` (314-323, legacy format). `DetectionResult.trusted_for_project: Option<bool>` (`S/agents/mod.rs:274-282`). The value never reaches the UI: `rescan_agents` `Entry` (`S/hooks/server.rs:456-476`, emits `agents:detected`) and `AvailableAgent` (`S/commands/workspaces_sessions.rs:1089-1119`) drop it; TS `AgentDetection` (`src/stores/agent.ts:~38`) has no trust field; `availableAgentsAtom` in `src/stores/agent.ts`.
- Codex `hooks/list` over `codex app-server` (stdio default, `--listen stdio://`): params `{ cwds?: string[], threadId?: string|null }`; result `{ data: [{ cwd, hooks: HookMetadata[], warnings, errors }] }`; `HookMetadata` has `key`, `eventName`, `trustStatus` (`managed|untrusted|trusted|modified`), `currentHash`, handler `{ handlerType: "command", command, async }` (codex-rs `app-server-protocol/src/protocol/common.rs:983-987`, TUI caller `tui/src/hooks_rpc.rs:31-50`, test `app-server/tests/suite/v2/hooks_list.rs`). The `initialize`/`initialized` handshake shape is from source, not exercised.

### Facts added after plan review round 1
- `nergal hook send` writes its event and a newline, then exits without reading (`S/hooks/cli.rs:26-56`); the hook server gets `(stream, peer)` from `listener.accept()` (`S/hooks/server.rs:348`).
- `portable_pty::MasterPty::process_group_leader() -> Option<libc::pid_t>` exists in portable-pty 0.9 (`lib.rs:107`, unix impl `unix.rs:374`): the PTY foreground process group (`tcgetpgrp`).
- `AgentRegistry::scan` runs `detect()` sequentially and documents it as filesystem-only, no spawn (`S/agents/registry.rs:54-56`). Codex `refresh_version` spawns `codex --version` separately (`S/agents/codex/adapter.rs:144-147`).
- Codex fires `SessionStart` with the first turn, not at process start (codex-rs `hook_runtime.rs:133-179`). Codex MCP servers get a whitelisted env without `NERGAL_SESSION_ID` (codex-rs `rmcp-client/src/utils.rs:163-175`).
- `wake_idle` (app bridge, `S/mcp/delivery.rs:84-107`) pastes into the session PTY whatever process holds the foreground.

## Execution order

1. G1 Codex launch: `--no-daemon` with a version gate.
2. G2 Shell pid single source + process identity core (`/proc` walk, start time, nearest ancestor, `resolve_caller`).
3. G3 MCP daemon identity (peer pid and start time at accept, walk every frame).
4. G4 Hook server identity (read, walk, ack, process; live sessions only).
5. G5 Hook trust probe (backend, background task, cache, event).
6. G6 First-turn flag and readiness gate on wake paste, with the readiness poll.
7. G7 Relayed wording.
8. G8 Hook trust notice (frontend).
9. Gates, reviewers, deb, user walk.

## Plan

- **G1** `S/agents/codex/adapter.rs` `spawn`: push `--no-daemon` first on every path when the cached Codex version is at least the first release with the flag (task 1.1 pins it from the openai/codex tags) or unknown. The Red test-writer updates the three argv tests and adds an old-version case.
- **G2**
  - `S/agents/state.rs`: `live_ptys` value becomes a struct `{ pty_id, shell_pid: Option<u32> }`; `set_shell_pid(session, pty_id, pid)` sets it only when the session still maps to `pty_id`; `mark_dead`, `mark_dead_if`, `forget_session` clear it with the entry; `shell_pid(session)`; `resolve_caller(hint, ancestors) -> Result<String, CallerError>`: nearest ancestor that is a live session's shell; a present hint must resolve to it.
  - `S/platform_proc.rs`: Linux `ancestors_of(pid, max_depth) -> Vec<u32>` (callers pass 16) and `start_time_of(pid) -> Option<u64>` from `/proc/<pid>/stat` (parse after the last `)`; parent is field 4, start time field 22); pure stat-line parser unit-tested; `cfg(not(target_os = "linux"))` stubs.
  - `S/pty.rs`: register the shell pid with the pty id once `spawn_pty` knows `child_pid`. `S/hooks/server.rs` top-level check reads `agents.shell_pid` instead of `PtyManager::agent_shell_pid`.
- **G3** `S/platform/mod.rs`: Linux `accept` also returns the peer pid (`UCred::pid()`), other targets `None`; keep `PeerIdentity::Uid(u32)`. `S/mcp/mod.rs`: `handle_connection` gets the peer pid; on Linux it records the peer's start time at accept and, on every frame, checks the start time, walks the ancestors again and resolves with `resolve_caller` (no cached walk); elsewhere `resolve_session_hint`. Unidentified error text per spec; one warning per connection.
- **G4** `S/hooks/server.rs`: on Linux, per connection and in this order: read the event line, walk from the peer pid, write the ack line, then process. When the walk finds a live session, the event's `nergal_session_id` must equal it (checked before `process_event` and before the `agent_completed` Notification path), or the event is rejected with a rate-limited warning. When the walk finds none: only a `SessionEnd` naming a non-live session follows today's path (`session:end` is emitted only there, `S/hooks/server.rs:1197`); every other event is rejected. The ack is written on every target and for every line, including control messages handled by `process_control_message` (`S/hooks/server.rs:387-390`), so `send_rescan_agents` (`S/hooks/cli.rs:13-23`) also gets it; the walk runs only on Linux. The read side is a `BufReader` owning the stream (`server.rs:370-372`); split the stream to write the ack. `S/hooks/cli.rs` `send_hook_event` (and the inject-edits path if it uses the same socket) waits for the ack with a 250 ms timeout after writing. Other targets unchanged.
- **G5** new `S/agents/codex/hook_trust.rs`: `probe(codex_bin, home, timeout) -> HookStatus` spawning `codex app-server` with piped stdio and `cwds: [home]`, newline-delimited JSON-RPC `initialize` → `initialized` → `hooks/list`, child killed on timeout; pure `classify(json) -> HookStatus { Ok, NeedsAttention, Unknown }` per D4 (busy-signal set `UserPromptSubmit`, `PreToolUse`, `Stop` present, `trusted` and `enabled`). A single-flight background task after each scan (`rescan_agents` and startup; concurrent requests fold into one rerun) stores the result in the agent state and emits it; `list_available_agents` reads the cache. `detect()` does not spawn.
- **G6** `S/agents/state.rs`: a per-live-PTY `turn_owner: Option<i32>` (the foreground process group read when a turn completed) in the `live_ptys` value, set by the hook server for a top-level `Stop` and for `agent_completed` (foreground group read before the ack; on Linux during the identity walk and recorded only if the peer or an ancestor has that pgid, with ancestor pgids from `/proc/<pid>/stat` field 5; on macOS recorded without the ancestor check; never the shell's group), and by the OSC 7501 path only on a root change `Working` → `Done`/`Idle` inside `apply_program_reports` (not at `ready_transition`, `pty.rs:228-229`, which also fires on the first startup report); cleared with the entry. On non-unix targets `turn_owner` is a marker without a group (`TurnOwner::Completed`), and `wake_ready` accepts it with an unreadable foreground. `process_group_leader()`/`get_termios()` calls are `cfg(unix)`. A pure `wake_ready(turn_owner, foreground, canonical, mode) -> bool` decides the paste: foreground must equal `turn_owner`. `send_to_session` reports `queued` while `turn_owner` is `None` or differs from the current foreground. `S/mcp/delivery.rs` app bridge: before `wake_idle` pastes, read `master.process_group_leader()` and `master.get_termios()` (ICANON) for the session's agent PTY and compare the group with `turn_owner`; any failed check, or an unreadable value on Linux, withholds the paste and keeps the queue. A readiness poll (backoff, for example 1 s doubling to 15 s) runs while the session is live, idle and has queued messages, and drains on the first ready check. `SessionDelivery` gets a readiness query; `NoopDelivery`/`MockDelivery` implement it. `SessionStart` mapping and the reservation seed stay as today.
- **G7** the three strings in `S/mcp/mod.rs:282`, `S/mcp/messaging.rs:367`, `S/mcp/delivery.rs:158`.
- **G8** `src/stores/agent.ts` types and listener for the hook-trust event; the notice in the Codex session view with a Rescan action calling the existing rescan command; neutral Spanish copy.

## Builder coordination

| Group | Files | Shared with |
|---|---|---|
| G1 | `S/agents/codex/adapter.rs` | G5 |
| G2 | `S/agents/state.rs`, `S/platform_proc.rs`, `S/pty.rs`, `S/hooks/server.rs` (shell pid read) | G3, G4, G7 |
| G3 | `S/platform/mod.rs`, `S/mcp/mod.rs` | G4 (`platform` accept), G8 (`mod.rs`) |
| G4 | `S/hooks/server.rs`, `S/hooks/cli.rs` | G2, G5 (`Entry`) |
| G5 | new `S/agents/codex/hook_trust.rs`, `S/agents/codex/adapter.rs`, `S/agents/state.rs` (cache), `S/hooks/server.rs`, `S/commands/workspaces_sessions.rs` | G1, G2, G4 |
| G6 | `S/agents/state.rs` (turn flag), `S/mcp/delivery.rs`, `S/mcp/messaging.rs` (poll), `S/hooks/server.rs` and `S/pty.rs` (flag setters) | G2, G4, G7 |
| G7 | `S/mcp/mod.rs`, `S/mcp/messaging.rs`, `S/mcp/delivery.rs` | G3, G6 |
| G8 | `src/stores/agent.ts`, a session-view component | none |

Groups run in order (one Builder at a time); each Builder reads `handoff/evidence.md` for earlier deviations.

Known traps:
- `--no-daemon` must not land in the prompt or after `--`.
- `PeerIdentity` variant shape is pinned by platform tests; return the pid beside it.
- `/proc/<pid>/stat` field 2 (comm) may contain spaces and `)`: parse from the last `)`.
- `set_shell_pid` must compare the pty id, or a kill between spawn and registration leaves a stale pid.
- The hook ack must not block blocking hooks (plan review, ask-user) that already read a reply: check every CLI path that writes to the hook socket.
- `cfg` gates: every new Linux-only item gets a `cfg(not(target_os = "linux"))` stub; `macos-cross-check` and `windows-check` must stay green.
- The hook trust probe must never run inside `detect()` and must kill its child on timeout.

## Per-phase risk

- G1: [an argv test asserted empty args] → Red updates the expectations first.
- G2/G3: [a Claude Code caller becomes unidentified] → Red covers a CC chain and a Codex chain; a wiring test connects from the test process with its parent registered as a shell.
- G4: [the ack adds latency or breaks a blocking hook] → short timeout; tests for each CLI path.
- G5: [handshake mismatch or the probe starts MCP servers] → task 5.1 checks both against the installed binary; `unknown` on any failure.
- G6: [a delivered message stranded] → readiness poll while live, idle and queued; exhaustive `wake_ready` table test for the invariant.
- G8: [notice noise] → only `needs_attention` renders it.

## Verification

- `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && cargo fmt --check`, `npx tsc --noEmit`, `pnpm test`.
- The /work deterministic gates script, run with base `main` and slug `codex-session-identity` (gate 6d included).
- Manual walk per tasks group 9.
