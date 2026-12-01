# Evidence: codex-session-identity (FRI-632)

## Plan review

- Root cause: Codex 0.172 shared `codex app-server` daemon hosts hooks and MCP servers with the first session's environment (analysis in the project work folder `codex-messaging`).
- iprev (opus, risk critical): R1 REVISE (1 critical: wake into the shell), R2 REVISE (2 high; convergence rule on the fresh-session wake mechanism → user invariant: never paste before a session's first completed turn), R3 REVISE (1 high: stale turn flag → turn owner = foreground process group), R4 REVISE (mediums), R5 APPROVED (4 lows fixed). Reviews in `handoff/iprev/`.

## Baseline

Main CI green on `0090912` (the branch base; `17c12bc` is docs-only and skipped by the CI path filter). No local baseline run needed.

## Groups 1-2 Red (2026-11-30)

- Task 1.1: first Codex release with `--no-daemon` is `rust-v0.156.0` (openai/codex commit 787823cf95, PR #46088, 2026-09-17; `no_daemon` absent from `codex-rs/tui/src/cli.rs` at `rust-v0.155.1`, present at `rust-v0.156.0`). Installed: codex-cli 0.172.0.
- Test-writer (sonnet) added Red tests and compiling stubs: `codex_args(resume_from, preset, version)` in `src-tauri/src/agents/codex/adapter.rs` (today's argv, no flag); `ProcStat`, `parse_proc_stat`, `ancestors_of`, `start_time_of` in `src-tauri/src/platform_proc.rs` (None/empty); `CallerError`, `set_shell_pid`, `shell_pid`, `resolve_caller` in `src-tauri/src/agents/state.rs` (no-op / None / hint echo).
- Red run: `cargo test` 1634 passed, 21 failed (all new, on assertions), 5 ignored; clippy clean.
- Locked: `src-tauri/src/agents/caller_identity_tests.rs`. The adapter and platform_proc tests are inline in production files: the Builder must not change their `mod tests` blocks (checked by diff after Green).

## Groups 1-2 Green (2026-11-30)

- Builder (sonnet): `codex_args` with `supports_no_daemon` (>= 0.156.0 or unknown) and a version cache filled by `refresh_version`; Linux `/proc` helpers with non-Linux stubs; `live_ptys` value `LivePty { pty_id, shell_pid, turn_owner }`, `TurnOwner { Group, Completed }`, `set_shell_pid` (pty-id compare), `shell_pid`, `resolve_caller`; `spawn_pty` registers the agent shell pid; the hook top-level check reads `shell_pid` from the agent state.
- Deviation: nothing called `refresh_version`, so the version cache stays empty and every launch gets `--no-daemon` (correct for installed 0.172). Ruling: the group-5 background task also runs `refresh_version` (task 5.3 updated); the scan stays spawn-free.
- Locks unchanged; the inline Red `mod tests` blocks in `adapter.rs` and `platform_proc.rs` are byte-identical to `b739b5e`.
- Gates: `cargo test` exit 0 (lib 1655 passed, 0 failed, 5 ignored); `cargo clippy --all-targets -- -D warnings` exit 0; `cargo fmt --check` exit 0; work gates 6a/6c/6d PASS, Red locks PASS.
- 6b WARN justified: `#[allow(dead_code)]` on `LivePty.turn_owner` and `cfg_attr(not(test), allow(dead_code))` on the `/proc` helpers, each with a WHY comment; groups 3 and 6 wire them and must remove the allows.

## Groups 3-4 Red (2026-11-30)

- Test-writer (sonnet): `src-tauri/src/mcp/peer_identity_tests.rs` (`ConnIdentity`), `src-tauri/src/hooks/hook_identity_tests.rs` (`bind_hook_event` table, `turn_owner_for_stop` table, ack via `serve_hook_connection` for event and `rescan_agents` lines), `src-tauri/src/hooks/cli_ack_tests.rs` (250 ms ack wait, unix).
- Stubs to replace: `ConnIdentity` in `src-tauri/src/mcp/mod.rs` (resolve → None, old error text); `HookBinding`, `bind_hook_event` (→ Accept), `turn_owner_for_stop` (→ None), `serve_hook_connection` (no ack) in `src-tauri/src/hooks/server.rs`; `write_event_and_wait_ack` (no wait) in `src-tauri/src/hooks/cli.rs`.
- Red run: `cargo test` 1656 passed, 11 failed (all new, on assertions), 5 ignored; clippy clean.
- Not unit-covered (manual walk / review): `process_event` conversation-id write behind `Reject` (needs an AppHandle; the Builder must call `bind_hook_event` before `process_event`), the real accept loop with `PlatformListener::accept` returning the pid, the non-Linux ack path (CI cross-checks).

## Groups 3-4 Green (2026-11-30)

- Builder (sonnet): Linux `accept` returns the peer pid (`UCred::pid()`), other targets `None`; `ConnIdentity` (start time pinned, walk + `resolve_caller` every frame, hint fallback elsewhere) wired in `handle_connection`; shared `UNIDENTIFIED_MESSAGE` for every dispatch site; `AgentRuntimeState::is_live`; `bind_hook_event` before `process_event` (covers `agent_completed`), rate-limited rejection; `serve_hook_connection_with(stream, identify, handler)` in the real accept loop (read, walk, ack, process) for events and control lines.
- Deviations: (1) `serve_hook_connection_with` added because the locked test signature has no slot for the walk; the test-only `serve_hook_connection` wraps it. (2) Every CLI sender that writes to the hook socket now waits up to 250 ms for the ack (`send_hook_event`, `send_rescan_agents`, plan review, notification, ask-user, statusline), because a sender that exits before the walk would be rejected on Linux; plan review keeps blocking on its decision FIFO afterwards. (3) The ack wait is a no-op on non-unix (the named-pipe handle has no read timeout); the server still writes the ack and ignores write errors. Ruling: accepted, consistent with D3.
- Locks unchanged (4 files). Gates: `cargo test` exit 0 (lib 1667 passed, 0 failed, 5 ignored); clippy exit 0; `cargo fmt --check` exit 0; 6a/6c/6d PASS.
- 6b WARN justified: remaining `allow(dead_code)` markers each carry a WHY comment (`turn_owner_for_stop` and `LivePty.turn_owner` until group 6; non-Linux-only allows on `HookBinding`, `bind_hook_event`, `unidentified_message`, the non-Linux `ancestors_of` stub and `ProcStat` helpers, where only the Linux path calls them).
- Not runnable here: `macos-cross-check` and `windows-check` (run in CI on the PR/push).

## Groups 5-7 Red (2026-11-30)

- Task 5.1 (installed codex-cli 0.172.0): handshake `initialize` (`clientInfo.name` + `version`) → `initialized` notification → `hooks/list {"cwds":[home]}`; responses must be matched by `id` (server notifications interleave). Hook fields are flattened (`eventName` camelCase, `command`, `enabled`, `trustStatus`, `currentHash`, `source`, ...), not nested under `handler`. Feature state: `experimentalFeature/list` returns `{"name":"hooks","enabled":true,"stage":"stable"}`; `config/read` does not report it. The call starts no MCP server and runs no hook; `app-server` creates or updates its sqlite state files in `CODEX_HOME` (no config write). The real home lists 0 hooks: Nergal's Codex hook entries are not installed on this machine, so Codex never sent `Stop` to Nergal (walk precondition: run Nergal's Codex setup, then approve the hooks in `/hooks`).
- Red (test-writer, sonnet): new locked files `src-tauri/src/agents/codex/hook_trust_tests.rs`, `src-tauri/src/agents/turn_owner_tests.rs`, `src-tauri/src/mcp/delivery_wake_ready_tests.rs`, `src-tauri/src/mcp/messaging_wake_gate_tests.rs`, `src-tauri/src/mcp/relay_wording_tests.rs`, `src-tauri/src/pty_turn_owner_tests.rs`.
- Stubs: `hook_trust.rs` (`HookStatus`, `classify`, `hooks_feature_enabled`, `classify_with_feature`, `probe`, `ProbeRunner`); `AgentRuntimeState::record_turn_owner` (no-op) and `turn_owner`; `SessionDelivery::ready_for_wake`, `wake_ready`, `MockDelivery::set_ready/ready_checks`; `messaging::readiness_poll`; `pty::osc_turn_owner`.
- Existing test helpers changed (ruling: accepted, forced by the new gate): `outcome_inflight_tests.rs` `ProbeDelivery::ready_for_wake` → true; `messaging.rs` inline `add_live_session` and `messaging_status_tests.rs` `target_with_root` record `TurnOwner::Group(4242)`, so pre-existing "delivered" tests model a session that completed a turn.
- Red run: lib 1674 passed, 18 failed (all new, on assertions), 5 ignored; clippy exit 0.
- Not unit-covered: turn-owner recording in the hook `Stop`/`agent_completed` path (needs an AppHandle; manual walk) and the macOS hook case (no seam; review).

## Groups 5-7 Green (2026-11-30)

- Builder (sonnet): `hook_trust.rs` (classify, feature state, probe over `codex app-server` stdio, single-flight `ProbeRunner`), `request_refresh` at startup and on `rescan_agents` (runs `refresh_version` then the probe off the scan path), cached `codex_hook_status`, event `agents:hook-trust` `{agent, status}`, `hook_status` on the rescan entry and `AvailableAgent` (Codex only); `record_turn_owner` (pty-id compare), `wake_ready`, `AppBridge::ready_for_wake` via `PtyManager::foreground_probe` (`process_group_leader` + `get_termios` ICANON, `cfg(unix)`), gate in `drain_idle`, `queued` without a turn owner, `readiness_poll` (1 s → 15 s backoff, one per session); turn-owner setters: hook `Stop`/`agent_completed` in `hooks/server.rs` (foreground read in `walk_peer` before the ack; Linux ancestor-pgrp tie via `platform_proc::pgrp_of`, macOS foreground without the tie, non-unix `Completed`), OSC 7501 in `apply_program_reports`; "You may reply with send_to_session" in the three texts.
- Deviations / rulings: `NoopDelivery::ready_for_wake` → true (Noop never pastes; keeps the existing inline test); the gate lives in `drain_idle` plus the bridge; `PeerWalk` became a struct. Found: worktree outcome wakes (`worktree_sessions.rs` ~522, ~558) bypass the gate, which breaks the user invariant → tasks 6.3/6.4 added. G8 needs a Tauri rescan command → task 8.2 extended.
- Locks: 10 files unchanged. Gates: `cargo test` exit 0 (lib 1694 passed, 5 ignored); clippy exit 0; `cargo fmt --check` exit 0; 6a/6b/6c/6d PASS. macOS/Windows paths checked by reading only (CI cross-checks pending).

## Tasks 6.3 and 8.1 Red (2026-11-30)

- Test-writer (sonnet): `src-tauri/src/mcp/worktree_sessions_readiness_tests.rs` (outcome wakes withheld while not ready, delivered by the ready drain once ready) and `src/stores/codexHookNotice.test.ts` (store and selector: `agents:hook-trust` updates the status, rescan `hook_status` refreshes it, Rescan invokes `refresh_agents`, visibility only for a Codex session with `needs_attention`). Locked.
- Stubs in `src/stores/agent.ts`: `HookStatus`, `hook_status?` on `AgentDetection`, `codexHookStatusAtom`, `codexHookNoticeVisibleAtom` (→ false), `refreshAgents` (no-op).
- Red run: Rust 3 failed (new), vitest 4 failed (new), tsc clean, clippy clean.
- Limits: the repo has no component-test setup (vitest node, no jsdom), so the rendered notice and its copy are covered by the walk and the frontend review. `readiness_poll` watches only queued cross-session messages; 6.4 must also make it cover pending worktree outcomes.

## Group 6.3/6.4 + 8 (Green)

- Worktree outcome wakes now pass `ready_for_wake`; a withheld outcome is re-tried by `readiness_poll_with_outcomes` (poll stays alive while `has_outcomes`). Tauri command `refresh_agents` reruns the agent rescan and the Codex hook-trust probe; `CodexHookNotice` renders in the Codex session view on `needs_attention`.
- 6b: the Builder's `#[allow(clippy::too_many_arguments)]` was replaced by a `PollBackoff { first, max }` struct; the stale `cfg_attr(not(test), allow(dead_code))` on `ProcStat`/`parse_proc_stat` became `cfg_attr(not(target_os = "linux"), ...)` and the unused non-Linux `ancestors_of` stub was removed (every caller is Linux-gated). Gate 6b now PASS.
- Locks: 12 locked files unchanged. `cargo test`: 1695 passed, 0 failed, 5 ignored (before the 6b cleanup); after it `cargo clippy --all-targets -D warnings` clean and `cargo test mcp::` 138 passed.
- Gates: 6a PASS, 6b PASS, 6c PASS (gitleaks clean), 6d PASS, Red locks PASS.

## Review fixes

| Finding | Change | Test |
|---|---|---|
| Adversarial 1: reader thread took `instances` (deadlock with a blocking paste) | `ForegroundHandle` in `pty.rs`: a dup of the master fd captured at spawn and held by the reader thread; `tcgetpgrp`/`tcgetattr` run on it, only on a root `Working` to `Done`/`Idle` change (`record_osc_turn_owner`). `PtyManager::writer_for` clones the writer `Arc` so `write_session_data`, `paste_to_session`, `submit_to_session` and the user paste in `paste_to_terminal` write without holding `instances`. Not changed: the aux-shell launch write and the per-key write (tiny writes, they read other instance fields under the lock) | `pty_reader_lock_tests`: the OSC owner is recorded on a real pty while another thread holds `instances` (5 s timeout); the probe is lazy |
| Adversarial 2: `walk_peer` order and blocking probe | Ancestors and pgrps read first; foreground read with `try_foreground_probe` (`try_lock`) | `pty_reader_lock_tests::the_nonblocking_probe_gives_up_while_the_instances_lock_is_held` |
| Adversarial 3: stale `enabled` in the poll | `EnabledSource` seam; `readiness_poll_source`, `ready_drain_with`, `schedule_readiness_poll_source`; production schedulers re-read `Config::load().cross_session.enabled` each iteration; the bool-signature functions stay as wrappers over a constant source | `messaging_poll_review_tests::the_poll_re_reads_the_kill_switch_before_it_pastes` |
| Adversarial 4: poll set dropped gated requests | Every scheduler passes the gate: `ready_drain_with`, `send_to_session` (both paths, `ctx.worktree_gate`), `schedule_readiness_poll_for_app` | `messaging_poll_review_tests::the_poll_scheduled_by_a_ready_drain_carries_the_worktree_gate` (fails with the gate dropped, verified) |
| Adversarial 5: non-Linux test used the removed stub | Removed the `ancestors_of` assertion from `without_proc_the_helpers_report_nothing` | compile-only; `cargo check` for other targets is the CI gate |
| Adversarial 6: D7 vs code | design.md D7 and the delta spec: Linux and macOS withhold on an unreadable value, only Windows falls back to the marker; `openspec instructions design` followed, `openspec validate codex-session-identity` valid | none (docs) |
| Frontend 1 | Rescan failure shows an error toast (`toastsAtom`) with neutral Spanish copy, plus the console warning | store test: command failure clears busy and rethrows |
| Frontend 2, 3, 8 | Yellow warning palette, `Button variant="outline" size="xs"` with `focus:ring-1 focus:ring-inset focus:ring-primary`, `rounded-lg` | none (visual) |
| Frontend 4 | `rescanCodexHooks` keeps `codexRescanBusyAtom` until the next codex `agents:hook-trust` event or 10 s | `codexHookNoticeReview.test.ts`: busy until event, timeout, other agent ignored |
| Frontend 5 | `role="alert"` | none |
| Frontend 6 | A codex entry without `hook_status` sets the status to `null` | `codexHookNoticeReview.test.ts` |
| Frontend 7 | `list_available_agents` failure logged; response dropped when a hook-trust event arrived after the request started | `codexHookNoticeReview.test.ts` (stale drop, apply, log) |
| Frontend 9 | `activeSessionAtom.agent_id` path covered in `.test.ts` (component render test left out: vitest only includes `src/**/*.test.ts`) | `codexHookNoticeReview.test.ts` |

Verify: `cargo clippy --all-targets -- -D warnings` clean; `cargo test`: 1702 passed, 5 ignored; `cargo fmt --check` clean; `npx tsc --noEmit` clean; `pnpm test`: 792 passed; red locks unchanged; `work-gates.sh main codex-session-identity`: 6a-6d and locks PASS.

## Security review fixes

| Finding | Change | Test |
|---|---|---|
| 1 (important): a wake pasted into an `$EDITOR` child of the agent | `AppBridge::ready_for_wake` adds `terminal_clear_of_foreign_readers` on Linux: the group leader keeps the start time recorded with the turn owner, and no process of the foreground group outside the recorded agent pids has `/proc/<pid>/fd/0` on the shell's PTY slave; any unreadable value withholds. `platform_proc`: `GroupMember`, pure `foreign_tty_reader`, Linux `read_group_members`/`stdin_target_of`. Scan runs only when the wake is evaluated. Design D7 and the delta specs updated via `openspec instructions` | `delivery_foreign_reader_tests` (editor child, recycled leader, unreadable state), `platform_proc_group_tests` (pure core and a real process group) |
| 2 (important): a rejected `PlanReview` hung the CLI | The binding verdict is computed before the reply: the server answers `ack` or `reject` (`serve_hook_connection_with`, `line_is_accepted`); `cli.rs` parses it (`AckVerdict`), `plan_review` returns at once on `reject`, other senders ignore it. 250 ms timeout path unchanged; non-Linux always `ack` | `hook_reject_tests` (server verdicts), `cli_reject_tests` (reply parsing, reject reported at once, timeout still ~250 ms) |
| 3 (nit): owner without start time, not cleared on exit | `OwnerIdentity { leader_start, agent_pids }` stored beside `TurnOwner` in `LivePty` (set on hook and OSC paths, reset by a newer `record_turn_owner`), compared in the wake gate; `clear_turn_owner` on a top-level `SessionEnd` | `owner_identity_tests`, `foreign_reader_gate` leader start case |
| 4 (nit): hook server did not pin the peer start time | Start time read at accept; a line is rejected when the pid now has a different start time (`peer_pid_reused`) | `hook_reject_tests::only_a_changed_start_time_marks_the_peer_pid_as_reused` |
| 5 (nit): non-UTF-8 `comm` broke the walk | `read_proc_stat` reads bytes and `parse_proc_stat_bytes` parses after the last `)` | `platform_proc_group_tests::a_non_utf8_comm_does_not_break_the_stat_parse` |
| 6 (nit): missing peer pid fell back to the hint on Linux | `ConnIdentity::resolve` returns `None` without a pid on Linux | `conn_identity_no_pid_tests` (Linux: a hint without a pid resolves to nothing) |
| 7 (nit): the probe leaked the native app-server | `process_group(0)`, `kill(-pgid, SIGKILL)` plus `wait` on exit, `current_dir` set to the home directory (`dirs::home_dir()`); non-unix keeps `child.kill()` | `hook_trust_group_kill_tests::a_timed_out_probe_kills_the_whole_process_group` |

Deviations: the locked tests fix `TurnOwner::Group(i32)` and `wake_ready`'s five-argument signature, so the leader start time and agent pids live in a separate `OwnerIdentity` instead of inside the enum. The agent pids are every hook ancestor inside the owning group (not a single pid), so the npm Codex wrapper (node leader plus native child, both on the terminal) is not mistaken for a foreign reader; on the OSC path it is the leader. `current_dir` uses `dirs::home_dir()` because the locked probe tests pass a nonexistent `home` argument.

Verify: `cargo clippy --all-targets -- -D warnings`: 0 errors (only the existing unused `pulldown-cmark` manifest warning); `cargo test`: 1721 passed, 0 failed, 5 ignored (one earlier full run showed the locked `a_silent_binary_is_killed_at_the_timeout...` test failing on a missing pid file while the same test passed alone and in the next full run; the fake script runs under parallel process spawns); `cargo fmt --check` clean; `npx tsc --noEmit` clean; `pnpm test`: 792 passed; the 12 red locks are unchanged; `openspec validate codex-session-identity`: valid (length warnings pre-existing).

## Flaky probe test

`a_silent_binary_is_killed_at_the_timeout_and_the_probe_returns_unknown` failed in parallel runs with "the probe never started the binary". Cause: ETXTBSY (candidate a), not the timeout (candidate b). The failing runs of the module finished in 0.60 s, far below the 400 ms-timeout-plus-startup budget of a slow shell, and `probe` maps a failed `spawn` to `Unknown` silently. A concurrent test's fork inherits the fd that `write_script` used to write the script until that child execs; exec of the script in that window fails with "Text file busy". A temp-name write plus `rename` was tried first and still failed 2 of 20 loops, because rename keeps the same inode and the inherited write handle still refers to it.

Change (test file only): `write_script` now runs the freshly written script once with `NERGAL_EXEC_PROBE=1` (the script exits immediately in that mode) and retries while exec reports ETXTBSY, so the probe under test never sees a spawn failure. The silent-binary test also uses a 2 s timeout and a 6 s elapsed bound so a loaded machine cannot kill the shell before `echo $$`; the assertions (returns `Unknown`, returns promptly, started child is dead) are unchanged.

Results: `cargo test --lib hook_trust` 40 consecutive runs while two full `cargo test` runs executed in parallel, 0 failures; both full runs 1722 passed, 0 failed.

## Final checks

The spec requirements were split and tightened (implementation detail left to implementation.md and design.md) to clear the length warnings, with no behavior change; `openspec validate codex-session-identity` is valid with no warnings.

`cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && cargo fmt --check` (exit 0):

```
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.26s
test result: ok. 1722 passed; 0 failed; 5 ignored; 0 measured; 0 filtered out; finished in 45.72s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

`npx tsc --noEmit` (exit 0, output empty)

`pnpm test` (exit 0):

```
Test Files  66 passed (66)
Tests  792 passed (792)
```

`work-gates.sh main codex-session-identity` (exit 0):

```
| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| 2. Red locks | PASS | 12 locked file(s) unchanged |
```

## Codex unsolicited OSC 7501 status (walk finding)

Codex >= 0.163 reports root status without sending the `ESC]7501;?` query, so the armed-only gate never applied its reports. `unsolicited_report_trusted` now trusts a report per body when the session is Codex and the foreground leader is not the shell and is named `codex` or `codex-*`; nothing is armed.

- Authorised arity-only edit: `src-tauri/src/pty_review_tests.rs` line 12 now passes `false` as the third `reports_apply` argument.
- `pty.rs` declares the locked test module with `#[allow(clippy::type_complexity)]` because the locked file trips that lint and cannot be edited.
- `git hash-object src-tauri/src/pty_unsolicited_status_tests.rs` = `7dbafa42a95de9ca161629865e5b62b7ed1beccf` (unchanged).
- Frontend: `session:program-status` feeds `programStatusMapAtom` for any session id (`src/stores/hooks.ts:239`); no agent filter, no change needed.

```
cargo clippy --all-targets -- -D warnings   -> 0 errors (one pre-existing manifest warning: unused dependency pulldown-cmark)
cargo test   -> test result: ok. 1731 passed; 0 failed; 5 ignored
rustfmt --edition 2024 --config skip_children=true --check pty.rs platform_proc.rs pty_review_tests.rs terminal/session.rs -> clean
openspec validate codex-session-identity -> valid
```

## Walk record (2026-12-01)

The user walked the reduced review table (walk 1 on the 2026-11-30 integration build, walk 2 on the follow-up builds) and approved it. The manual steps the reduced table left out (edge cases and obvious checks) were closed on the user's explicit decision of 2026-12-01 that the automated tests cover them; they were not walked.
