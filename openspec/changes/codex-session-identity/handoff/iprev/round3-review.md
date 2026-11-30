1. **High. The `turn_completed` flag goes stale when the program in the PTY changes.**
   - **Where.** D5 keeps the flag "per live PTY", cleared only with the live entry. D7 checks only "foreground is not the shell" and "`ICANON` clear".
   - **Failure A.** Codex exits back to the shell, and its mode stays `idle`. The user runs `vim` or `less`, which are raw-mode foreground programs. The readiness poll pastes the wake note into the editor, then sends Enter.
   - **Failure B.** The user types `claude` or `codex` again in the same agent PTY. The fresh agent sits on its directory-trust or hooks-review screen, yet the flag is still true. For Claude Code, the startup OSC 7501 idle starts a ready drain (`S/pty.rs:228-229`). The relayed Enter can then accept the trust prompt.
   - This breaks the user's invariant: text reaches an agent that has not completed a turn.
   - **Fix.** When a turn completes, record the PTY's foreground process group with the flag. A paste requires the current foreground group to equal that recorded group. This also covers the shell check. Add Red cases for "agent relaunched in the same PTY" and "other raw-mode program in the foreground".

2. **Medium. Forged events for non-live sessions still write identity.**
   - **Where.** D3 and the session-continuity spec say an event naming a non-live session "SHALL follow today's path".
   - **Today's path.** Without a chain, an event counts as top-level. It then runs `record_cc_conversation_id` (`S/hooks/server.rs:999-1004`) and the auto-register (`:1010-1019`).
   - **Failure.** A prompt-injected agent in live session T runs `nergal hook send` with `NERGAL_SESSION_ID=S`, where S has ended. It sends a forged `SessionStart`. S's stored conversation id now points where T chose. Resuming S later loads that conversation.
   - **Fix.** Reject the event when the peer's nearest live session shell belongs to another session. The legitimate dying-agent `SessionEnd` has no live shell among its ancestors, so it still passes. Add a Red case.

3. **Medium. The hook ack can stall every hook on macOS and Windows.**
   - G4 says "Other targets unchanged" for the server. G4 and task 4.2 make the CLI wait for the ack, with no `cfg` gate.
   - If only the Linux server writes the ack, every hook waits the full timeout of about 2 s on frozen platforms. That is a regression, not "keeps working as today".
   - **Fix.** Make the server ack on every target, and walk only on Linux. Or gate the CLI wait with the same `cfg`. Pin this with a non-Linux test, or an explicit `cfg` check in review.

4. **Medium. The fallback for a disabled hooks feature contradicts itself.**
   - D4 says: "if it cannot be told apart, it maps to `unknown`". If `hooks/list` looks the same with the feature on and off, `classify` cannot detect the case.
   - It then returns `ok` while no hook runs. No notice appears, and Codex sessions never wake.
   - **Fix.** In the same probe, read the effective feature state through a separate app-server RPC, such as config read or feature list. If no source exists, say that `ok` means "trusted, feature not verified". Do not claim an `unknown` mapping that cannot be computed.

5. **Low. The sender's delivery status is not pinned for sessions with no completed turn.**
   - Today `send_to_session` reports a wake for idle or unknown targets (`S/mcp/messaging.rs:270-310`). A fresh Claude Code session whose root status is idle takes that path.
   - Under D5 the message waits until the user's first turn. The sender should see `queued`, not a wake.
   - **Fix.** Add a cross-session-messaging scenario, a Red test, and the condition in `send_to_session`.

6. **Low. The pid can be reused between connect and accept.**
   - `SO_PEERCRED` captures the pid at `connect()`. D2 reads the start time only at accept.
   - A peer can hand its socket to a child and exit. If the pid is reused in S's tree before accept, the recorded start time belongs to the impostor.
   - **Fix.** On Linux 6.5 and later, use `SO_PEERPIDFD` and read the pid through the pidfd. Otherwise document the residual window.

7. **Low. The ancestor walk depth is not specified.**
   - An npm-installed `codex` adds a node wrapper above the native binary. Preludes (`mise`, `direnv`, `nix develop`) add more levels. `ancestor_env` uses 8.
   - A walk that stops too early fails closed for legitimate callers.
   - **Fix.** Set the depth to at least 16. Add a Red chain shim → codex-native → node → prelude → shell.

8. **Low. Some task references are wrong.**
   - D4 and the G5 per-phase risk say "task 6.1" checks that the probe starts no MCP server and runs no hook. Task 6.1 is the `wake_ready` table; the check is task 5.1.

Round-2 status:
- Findings 2, 3, 5 and 6 are resolved; finding 2's feature-flag part remains as item 4.
- Finding 4 is resolved by the readiness poll, but item 1 shows the poll can paste into the wrong program.
- Finding 9 is resolved for `SessionEnd`, but its "today's path" wording opens item 2.
- Findings 1, 7 and 8 no longer apply under the first-turn invariant.

VERDICT: REVISE
