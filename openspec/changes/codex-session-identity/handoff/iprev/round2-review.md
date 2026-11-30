1. **High. D5 and D7 leave Codex's directory-trust screen open to a wake paste.**
   - **Where.** The D7 Limit says trusted hooks mean "its startup review already passed". That covers only the hooks review.
   - **The other screen.** Codex 0.172 also has a directory-trust screen: `tui/src/onboarding/trust_directory` (see the snapshots in `tree2.txt`). It appears for any directory Codex has not seen, including new Nergal worktrees.
   - **Failure.** A fresh Codex with trusted hooks starts `idle`, and Codex holds the foreground. A send is then pasted, followed by Enter. The relayed message picks the highlighted trust option.
   - **Fix.** Seed `idle` only when the session cwd is also trusted by Codex. Otherwise stay `running`. Add a Red case.

2. **High. "Trusted" does not mean "will run". Round-1 finding 2 returns through `classify`.**
   - **`enabled` is ignored.** `HookMetadata` has an `enabled` field (`HookMetadata.ts`). The plan reads only `trustStatus`. A trusted but disabled `Stop` hook classifies as `trusted`. The session then looks `idle` forever, and messages are pasted mid-turn.
   - **Missing hooks pass.** "All Nergal entries trusted" also passes when the user removed the `Stop` or `UserPromptSubmit` entry.
   - **Feature flag.** The hooks tests turn on `Feature::CodexHooks` explicitly. The plan never checks that the feature is on.
   - **Fix.** Return `trusted` only when the busy-signal set is present, trusted and `enabled`. That set is `UserPromptSubmit`, `PreToolUse` and `Stop`. Treat a disabled hooks feature as `unknown`. Add fixtures for each case.

3. **Medium. Foreground is not the same as ready for input.**
   - D7 checks only the foreground process group. Codex and Claude Code switch to raw mode and bracketed paste some time after exec.
   - Before that, the tty is in canonical mode with echo and ICRNL. The paste is echoed onto the screen. The submit `\r` becomes `\n`, which a TUI may read as a newline, not a submit.
   - G7 adds this exposure. Today the first paste comes only after a `Stop`, when the TUI is surely up.
   - **Fix.** Also require non-canonical mode: `tcgetattr` on the master, with `ICANON` clear. Add a Red case.

4. **Medium. Bounded retries strand a `delivered` message.**
   - G6 retries 5 times, every 2 s. An embedded app-server with MCP servers, plus the first-run screens, can take longer.
   - After the retries, the spec waits for the "next drain trigger". The triggers are `Stop`, OSC 7501 and `agent_completed`. A fresh idle session sends none until the user types.
   - The sender was already told `delivered`. The scenario "retries run out → left queued" pins this gap.
   - **Fix.** Keep checking readiness while the session is live, idle and has queued messages. Use a backoff, and drain on the first ready check.

5. **Medium. G4 does not say the ack waits for the walk.**
   - G4 says "after reading the event line, write an ack line". An implementer could ack first and walk later, which brings back the exit race.
   - The server reads with a `BufReader` that owns the stream (`S/hooks/server.rs:370-372`). It needs a split stream to write the ack.
   - **Fix.** State the order: read, walk, ack, then process. Test that a peer that exits right after the ack still passes.

6. **Low. Pid reuse is pinned for the peer, not for the shell pid.**
   - The cache keeps the ancestor list and checks only the peer's start time.
   - **Failure.** A shim outlives S's shell and stays connected. Its cached list still holds S's old shell pid. If a new session's shell reuses that pid, the shim binds to the new session.
   - **Fix.** Walk again on every frame; it costs microseconds. Or store the shell's start time in `live_ptys` and compare it.

7. **Low. D5 changes frozen agents.**
   - "Any agent other than Codex" includes OpenCode and Pi. Both get their busy signal from the event pump, and the plan never checks that signal.
   - Frozen agents should behave as today.
   - **Fix.** Seed `idle` only for Claude Code and for Codex with trusted hooks.

8. **Low. Sessions restored at startup race the probe.**
   - Codex sessions restored at app start spawn before the first hook-trust probe finishes. They see `unknown` and stay `running`.
   - A later `trusted` result never moves them to `idle`. Write this into the design, or re-check sessions that have had no turn when the probe finishes.

9. **Low. Late events from a killed session are rejected without notice.**
   - After `mark_dead`, a dying `claude` still sends `SessionEnd`. D3 rejects it, so `session:end` is never emitted.
   - `finalize_session_obsidian` still runs on EOF (`S/pty.rs:961`). The frontend event is lost.
   - **Fix.** State the intended behavior in the spec and pin it with a test.

Round-1 items 3, 4, 5, 6, 8, 9, 10 and 11 are resolved. Items 1 and 2 are only partly resolved; findings 1 to 4 above cover what remains. Item 7 is accepted as a fail-closed trade-off.

VERDICT: REVISE
