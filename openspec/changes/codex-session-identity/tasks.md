## 1. Codex launches without the shared daemon

- [x] 1.1 Find the first openai/codex release that ships `--no-daemon` (tags and `tui/src/cli.rs` history) and record it in `handoff/evidence.md`.
- [x] 1.2 Test (Red): update `spawn_resume_modes_map_to_correct_codex_flags`, `spawn_carries_folded_preamble_in_spec_prompt_only_on_fresh_launch` and `permission_presets_map_to_real_codex_0139_flags` in `src-tauri/src/agents/codex/adapter.rs` to the scenarios of "Codex runs without the shared app-server daemon", and add the older-version case (no `--no-daemon`). Make the argv builder testable without `codex` on PATH, so the tests are not silent no-ops.
- [x] 1.3 `CodexAdapter::spawn` pushes `--no-daemon` first on every path, gated on the cached version.

## 2. Shell pid single source and process identity core

- [x] 2.1 Test (Red): `/proc/<pid>/stat` parsing (comm with spaces and `)`, parent field, start time field); `ancestors_of` and `start_time_of` on the test process (Linux-gated); non-Linux stubs.
- [x] 2.2 Test (Red): `AgentRuntimeState` shell pid set with a pty-id compare (stale pty id ignored), cleared by `mark_dead`, `mark_dead_if` and `forget_session`; `resolve_caller` covers every scenario of "Cooperative identity from the env hint" over fake maps, including nearest-ancestor-wins, a Claude Code chain (shim → claude → shell), a Codex chain (shim → codex → shell) and a deep chain (shim → codex-native → node → prelude → shell) within the 16-level walk.
- [x] 2.3 `src-tauri/src/platform_proc.rs` helpers with `cfg(target_os = "linux")` and stubs.
- [x] 2.4 `live_ptys` value `{ pty_id, shell_pid, turn_owner }`, `set_shell_pid`, `shell_pid`, `resolve_caller` in `src-tauri/src/agents/state.rs`; `src-tauri/src/pty.rs` registers the shell pid after `spawn_pty`; the hook server's top-level check reads `shell_pid` from the agent state.

## 3. MCP daemon identity on Linux

- [x] 3.1 Test (Red): a wiring test drives `handle_connection` (or the smallest seam that receives the peer pid) with the test process as peer: its parent registered as a live session's shell → bound; unregistered → unidentified with the "not inside a Nergal session terminal" text; a changed start time → unidentified for the rest of the connection; an unregistered shell that is registered later → bound on the next frame; a shell pid that changes owner between frames → follows the live map, never the old session.
- [x] 3.2 Linux `PlatformListener::accept` returns the peer pid beside `PeerIdentity`; other targets `None`.
- [x] 3.3 `src-tauri/src/mcp/mod.rs`: start time at accept, walk and `resolve_caller` on every frame on Linux, hint elsewhere; one warning per connection.

## 4. Hook server identity on Linux

- [x] 4.1 Test (Red): the scenarios of "Hook events are bound to the sending process's session": a daemon-hosted `Stop` is rejected (mode stays `running`, nothing drained); a forged chain-less `Stop` from another session's tree is rejected; a `PreToolUse` from the session's own tree is processed; the `agent_completed` Notification path applies the same check; a late `SessionEnd` for a dead session from a peer with no live session shell is processed and emits `session:end`; a forged `SessionStart` naming an ended session from inside another live session's tree, and one from a peer reparented to `systemd --user` (no live session in its walk), are both rejected and the ended session's conversation id is unchanged; the server acks on every target (non-Linux path covered by a `cfg` test or the review); the order is read, walk, ack, process (a peer that exits right after the ack is still processed); the CLI waits for the ack and exits after a 250 ms timeout without one; a `rescan_agents` control message is acked too; a `Stop` whose foreground group at the walk is the shell's records no turn owner, and one whose foreground group belongs to the peer's ancestors records it. Existing top-level/nested tests keep passing.
- [x] 4.2 `src-tauri/src/hooks/server.rs`: split stream, read, walk, ack, then process; rejection only for events naming a live session; `src-tauri/src/hooks/cli.rs` waits for the ack on every path that writes an event, without breaking blocking hooks that already read a reply.

## 5. Codex hook trust probe (backend)

- [x] 5.1 Check against the installed binary: the `codex app-server` stdio handshake (initialize → initialized → `hooks/list` with `cwds: [home]`), that the call starts no MCP server and runs no hook, and which app-server call (if any) reports the effective hooks feature state. Print only event names, `enabled` and trust statuses of entries whose command starts with `nergal hook`. Record request and response shapes in `handoff/evidence.md`.
- [x] 5.2 Test (Red): `classify()` fixtures: busy-signal hooks present, trusted and enabled → `ok`; one Nergal hook `untrusted` or `modified`, a busy-signal hook disabled, or the `stop` hook missing → `needs_attention`; managed-only, empty, malformed, or no Nergal entry → `unknown`; non-Nergal hooks ignored. `probe()` with an injected fake binary: missing → unknown, error exit → unknown, silent past the timeout → unknown and the child killed; the scan completes without waiting; no Codex config write.
- [x] 5.3 New `src-tauri/src/agents/codex/hook_trust.rs`; single-flight background task after startup and every rescan (it also runs `CodexAdapter::refresh_version`, so the `--no-daemon` version gate sees the installed version; until it runs, an unknown version gets the flag) (concurrent requests fold into one rerun, covered by a test in 5.2); cache in the agent state; event to the frontend; `list_available_agents` reads the cache.

## 6. No wake before the first turn; wake only into a ready agent

- [x] 6.1 Test (Red): exhaustive table test of `wake_ready` over turn owner (none, group A, completed marker without group) × foreground (shell, group A, other group B, unreadable) × terminal mode (canonical, raw, unreadable) × session mode (idle, running): on unix, true only for owner A / foreground A / raw / idle (the user's invariant); the marker without group is accepted only on non-unix with an unreadable foreground (today's behavior). A `cfg(target_os = "macos")` case: a hook `Stop` records the foreground group without the ancestor check, never the shell's. The "shell in the foreground" case uses raw mode, so it tests the group check alone. Plus: the turn owner is recorded by a top-level `Stop` and by `agent_completed` (task 4.1 covers the walk tie), and by OSC 7501 only on a root change `Working` → `Done`/`Idle` through `apply_program_reports` (a first report `Idle` records nothing); it is cleared with the live entry; a fresh Codex session and a fresh Claude Code session (root status idle) get `queued` from `send_to_session` with nothing written; an agent relaunched in the same PTY and a raw-mode program (`vim`) in the foreground after the agent exited get nothing written; the first completed turn drains the queue; the readiness poll pastes once the agent is ready and stops when the session is not live, not idle, or has no queued message.
- [x] 6.2 `turn_owner` in the agent state and its three setters; `send_to_session` reports `queued` without a matching turn owner; `wake_ready`; the app bridge reads `process_group_leader()` and `get_termios()` (ICANON) for the agent PTY; `SessionDelivery` readiness query (Noop/Mock implement it); the readiness poll with backoff.

- [x] 6.3 Test (Red): the worktree outcome wakes (`src-tauri/src/mcp/worktree_sessions.rs` ~522 and ~558, which call `wake_idle` directly) go through the same readiness gate: a target without a matching turn owner, with the shell in the foreground, or in canonical mode gets nothing pasted and the outcome stays pending until a ready drain.
- [x] 6.4 Route the worktree outcome wakes through the readiness gate (`ready_for_wake`) and the readiness poll.

## 7. Relayed label permits a reply

- [x] 7.1 Test (Red): the wake note, the `read_messages` result note and the `read_messages` tool description each contain `advisory`, `not an instruction`, `send_to_session`, and a sentence that the agent may reply.
- [x] 7.2 Reword `src-tauri/src/mcp/mod.rs:282`, `src-tauri/src/mcp/messaging.rs:367`, `src-tauri/src/mcp/delivery.rs:158`.

## 8. Hook trust notice (frontend)

- [x] 8.1 Test (Red): the notice renders for a Codex session when the cached hook status is `needs_attention`, not for `ok`, `unknown` or a non-Codex session; Rescan calls the rescan command.
- [x] 8.2 A Tauri command that triggers the agent rescan and the Codex hook-status refresh (today only the CLI `rescan_agents` control message and startup do it); TS types and the `agents:hook-trust` event listener (payload `{ agent, status }`, `hook_status` on available agents) in `src/stores/agent.ts`; the notice in the Codex session view, neutral Spanish copy: approve and enable Nergal's hooks with `/hooks` in Codex, then Rescan.

## 8b. Security review fixes

- [x] 8b.1 Test (Red): a wake is withheld while a non-agent process of the foreground group reads the session terminal, or the leader start time changed, or `/proc` is unreadable (`foreign_reader_gate`, `foreign_tty_reader`, `read_group_members`).
- [x] 8b.2 Record the owner identity (leader start time, agent pids) with the turn owner on the hook and OSC paths; clear the owner on a top-level `SessionEnd`; check it in `AppBridge::ready_for_wake`.
- [x] 8b.3 Test (Red): the hook server answers `reject` for an unbound event, `ack` otherwise, rejects a reused peer pid; the CLI maps the reply to a verdict and `plan_review` exits silently on `reject`.
- [x] 8b.4 Verdict before the ack in `src-tauri/src/hooks/server.rs`; `src-tauri/src/hooks/cli.rs` reads it.
- [x] 8b.5 Byte-based `/proc/<pid>/stat` parse; MCP identity unidentified without a peer pid on Linux; the Codex probe runs in its own process group, killed as a group on timeout.

## 8c. Codex unsolicited root status

- [x] 8c.1 Test (Red): `unsolicited_report_trusted` trusts only a Codex session whose foreground leader is not the shell and is named `codex` or `codex-*`; `reports_apply` takes armed or trusted; a Codex stream yields done and blocked without a query; a `Working` to `Done` change records the Codex group as turn owner and a first `Idle` records none (`src-tauri/src/pty_unsolicited_status_tests.rs`).
- [x] 8c.2 `unsolicited_report_trusted` and the per-report check in `apply_program_reports` (`src-tauri/src/pty.rs:204-226`, `pty.rs:370-382`); `exe_file_name_of` with a non-Linux stub (`src-tauri/src/platform_proc.rs:616-623`).

## 9. Verification

- [x] 9.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && cargo fmt --check`, `npx tsc --noEmit`, and `pnpm test` all green.
- [x] 9.2 The /work gates script (base `main`, slug `codex-session-identity`) passes, including gate 6d.
- [ ] 9.3 Manual walk setup: install the deb (`pnpm tauri build --bundles deb`, `sudo dpkg -i`), restart Nergal, close every running Codex session so the old shared daemon is not used; check `/hooks` in Codex shows Nergal's hooks trusted.
- [ ] 9.4 Manual walk: two new Codex sessions (one Accept edits, one default) and one Claude Code session, each after one completed turn. `whoami` names each session correctly; a message from Claude Code wakes each Codex session automatically and the reply arrives from the right sender; a message between the two Codex sessions arrives and wakes the target.
- [ ] 9.5 Manual walk: a message to a session that has not had a turn waits, and is delivered right after its first turn; a session whose agent exited back to the shell gets no text typed into the shell.
- [ ] 9.6 Manual walk: revoke one Nergal hook in Codex's `/hooks`, Rescan: the notice appears; approve it again and Rescan: the notice disappears.
- [ ] 9.7 Manual walk: a Claude Code session still sends, receives and wakes as before after its first turn; an inactive target is revived through the approval popup.
