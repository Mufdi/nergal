1. **Critical. G4 lets a wake note reach the shell before the agent is up.** `send_launch` types the boot command into the login shell (`S/pty.rs:1383-1400`). The agent starts seconds later. If `idle` is recorded right after spawn, a send is `delivered`. After `IDLE_SETTLE_SECS + 1` (`S/mcp/messaging.rs:313`), the note is pasted and Enter is sent. `wake_idle` writes to the PTY no matter which process holds the foreground (`S/mcp/delivery.rs:84-107`). Sanitization strips only escape codes, so `$(...)` in a relayed body survives. Three cases leave the shell reading that input:
   - the prelude fails, since the command uses `&&` and aborts;
   - Codex exits at once, for example an older binary rejecting `--no-daemon`;
   - the profile is slow and the agent has not started yet.

   In each case the shell runs relayed text as a command.
   - **Codex startup dialogs.** At startup Codex can show the directory-trust screen or the untrusted-hooks review. An Enter there may accept the default choice.
   - **Claude Code is affected too.** D5 says it is "unaffected in practice", but no root status exists during boot (`busy_rule` falls back to the hook mode).
   - **No signal to wait for.** Codex fires `SessionStart` from the first turn, not at process start (`run_pending_session_start_hooks` takes a `turn_context`, codex `hook_runtime.rs:133-179`).
   - **Fix.** Make `idle` and every wake paste depend on a readiness check. On Linux, check that the PTY's foreground process group is no longer the shell (`tcgetpgrp` on the master). Add Red tests for "shell in foreground → no paste".

2. **High. G4 turns a safe failure into an unsafe one when Codex hooks do not run.** Untrusted hooks never send `UserPromptSubmit`, `PreToolUse` or `Stop`. Today such a session stays `running` and messages wait in the queue. After G4 it stays `idle` forever, including mid-turn and during approval prompts. Every send then pastes into whatever Codex is doing. The notice appears only for `untrusted`, never for `unknown`. Seed `idle` only when the hook path is known to work, or keep a busy fallback when it is not.

3. **High. D3 can be bypassed by leaving out the chain.** `agent_chain` is self-reported by the hook CLI. "No chain → top-level" stays in the spec. A same-uid process can write directly to `hook.sock`, and so can a prompt-injected agent in session T. It sends `{nergal_session_id: S}` with no chain. That forges S's `Stop`, `UserPromptSubmit`, or the chain-free `agent_completed` drain (`S/hooks/server.rs:1595-1620`). The result: a drain, then a wake pasted into S's PTY. D3 stops only an honest but misrouted daemon. It does not deliver the "fail-closed identity" the proposal claims. The hook server already has the peer at `accept` (`S/hooks/server.rs:348`). Walk the chain server-side from the peer pid. The CLI must keep the connection open until an ack, or the pid may already be gone. A `/proc` walk costs microseconds, so D3's cost argument is weak. If this stays out of scope, write the residual risk into the design Risks and the spec.

4. **Medium. The shell-pid map is not atomic with liveness.** Rollback and kill paths rely on `mark_dead_if`'s pty-id guard (`S/agents/state.rs:249-252`). `set_shell_pid` runs after `spawn_pty` and is keyed only by session. A kill between spawn and `set_shell_pid` leaves a stale pid in the map. A later reservation of the same session then treats that pid as live until it is overwritten. The plan also does not say that `mark_dead_if` must clear the pid only when the pty id matches. There would also be two sources of truth: `PtyManager::agent_shell_pid` for hooks and the new map for MCP. Fix: store `(pty_id, Option<shell_pid>)` in `live_ptys`, set it with a pty-id compare, and read one source in both places.

5. **Medium. `resolve_caller` semantics contradict each other.**
   - **Unknown hint.** D2 says "if a hint resolves it must equal", so an unresolvable hint is ignored. Task 2.2 and the spec scenario "Unknown id is unidentified" make it fatal, even when the walk finds a session. Pick one rule.
   - **Several shells in the ancestry.** The plan does not say which match wins. This happens with a dev Nergal launched from a session terminal, which shares the per-user IPC dir. Specify "nearest ancestor wins" and add a Red case for it.

6. **Medium. Ancestry caching is inconsistent and open to pid reuse.**
   - **Caching.** D2 computes ancestors "once per connection". The Risks section says a failed read is "re-checked on the next frame". If the walk is cached, one transient failure leaves the connection unidentified forever, and agents do not reconnect MCP servers.
   - **Pid reuse.** The pid is captured at `connect`, but the walk happens later. A peer can write `initialize` and exit, and its pid can then be reused.
   - **Fix.** Walk at `accept` and pin the process with `SO_PEERPIDFD` or the `/proc/<pid>/stat` start time; this host runs kernel 6.8. Then define the cache and retry rule.

7. **Medium. Fail-closed identity regresses agents that do not descend from the PTY child.** This covers login profiles that `exec tmux` or `zellij`, and preludes that hand work to a server process. These users lose all MCP identity, where today they keep it through the hint. The error text blames only "the shared agent daemon". Name the real condition in the error: the agent is not a descendant of the Nergal terminal (tmux, exec, daemon). Also log a once-per-session notice.

8. **Medium. The hook-trust probe breaks the `scan()` contract and has untested side effects.** `AgentRegistry::scan` runs `detect()` sequentially and is documented as filesystem-only with no spawn (`S/agents/registry.rs:54-56`). The probe adds up to 5 s to startup and to every rescan.
   - `cwds: []` means "use the session cwd", which here is Nergal's process cwd. That can pick up project-level config.
   - Task 6.1 checks only the handshake shape. It should also confirm that `codex app-server` spawns no MCP servers (including `nergal mcp`) and runs no hooks.
   - Pass an explicit `cwds`, run the probe off the scan path or cache it, and inject the binary path so the timeout test is real.

9. **Low. The spec states a false mechanism for MCP.** The `codex-adapter` requirement says MCP servers "inherit the session's PTY environment, including `NERGAL_SESSION_ID`". Codex's rmcp-client reduces the environment to a whitelist (RCA: `rmcp-client/src/utils.rs:163-175`). Codex MCP identity relies on the shim's `ancestor_env` fallback (depth 8) or the no-hint walk. Correct the text so test writers do not assert env inheritance.

10. **Medium. Test coverage is missing for the risky seams.**
    - No test covers the real `serve` → `handle_connection` wiring with a peer pid. One option: connect from the test process, register the test's parent pid as a shell, assert bind, unregister, assert unidentified.
    - No test covers "nearest ancestor wins".
    - No test covers the G4 readiness gate (finding 1) or the untrusted-hooks interaction (finding 2).
    - No test covers a forged hook event without a chain, as a pinned residual or a rejection.
    - Task 4.1's "spawned without a launch prompt is idle" names no seam. It will likely test a helper, not the spawn path.

11. **Low. `--no-daemon` has no version gate.** Detection already knows the Codex version. A Codex without the flag fails to launch, and combined with finding 1 that feeds the shell. Gate the flag on the version, or refuse to launch with a clear error.

VERDICT: REVISE
