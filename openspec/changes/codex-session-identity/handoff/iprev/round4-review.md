1. **Medium. A process can still forge identity events by leaving its own process tree.**
   - **Where.** D3 and the session-continuity requirement. If the walk finds no live session, an event naming an ended session "follows today's path".
   - **Failure.** A prompt-injected agent in T runs `setsid -f env NERGAL_SESSION_ID=S nergal hook send`.
   - The process is reparented to `systemd --user`. The walk then finds no live session shell.
   - A forged `SessionStart` for ended session S reaches `record_cc_conversation_id` (`S/hooks/server.rs:999-1004`, `:911-937`). S's stored conversation id changes.
   - The round-3 fix only blocks forgers that stay inside another live tree. The spec scenario passes only because its test peer stays under shell 600.
   - **Fix.** When the walk finds no live session, accept only `SessionEnd` for a non-live session. Reject every other event.
   - Only `SessionStart` writes the conversation id, so allowing `SessionEnd` writes no identity. Add a Red case for a reparented peer.

2. **Medium. Windows never wakes a session after this change.**
   - **Where.** D5, D7, and the `wake_ready` table in task 6.1.
   - `process_group_leader()` and `get_termios()` exist only under `cfg(unix)` (portable-pty 0.9, `lib.rs:107-122`). On Windows the turn owner can never be recorded.
   - The table returns true only for "owner A, foreground A". With "owner none" and "foreground unreadable", Windows reports `queued` and never pastes.
   - D7's sentence "unreadable keeps today's behavior" does not cover the turn owner in D5. Frozen platforms must keep working as today.
   - **Fix.** On targets without a process group, record a "turn completed" marker without a group. Let `wake_ready` accept it there.
   - Add the case to the table. Gate the portable-pty calls with `cfg(unix)`.

3. **Medium. The turn owner is read after the ack, and nothing ties it to the agent.**
   - **Where.** D5 and G6. The `Stop` setter runs inside `process_event`, which D3 places after the ack.
   - **Failure.** The ack releases the hook. The agent returns, and the user can quit it right away.
   - If the shell is in the foreground when processing reads `tcgetpgrp`, the shell's group becomes the turn owner.
   - The readiness poll then pastes into the shell. Readline and ZLE clear `ICANON` at the prompt (see item 4), so the terminal-mode check does not stop it.
   - The plan never requires the recorded group to belong to the agent that sent `Stop`.
   - **Fix.** Read the foreground group during the walk, before the ack. Record it only if an ancestor of the hook peer has that process group id.
   - Otherwise record nothing. Add a Red case where the foreground at `Stop` is the shell's group.

4. **Low. D7's reason for the terminal-mode check is wrong.**
   - D7 says the tty is canonical after the agent exits to the shell. That is false for interactive shells.
   - bash readline and zsh ZLE clear `ICANON` while they wait at a prompt.
   - Only the process-group comparison keeps text out of the shell.
   - **Fix.** Correct the design text. Make the Red "shell in the foreground" case use raw mode, so it tests the group check alone.

5. **Low. The OSC 7501 setter is anchored at the wrong place.**
   - G6 names "the `pty.rs:228-229` path". That is `ready_transition`, which already fires when Claude Code first reports idle at startup.
   - Hooking the setter there gives a fresh session a turn owner before any turn. That breaks the user's invariant.
   - The spec wording ("working to done or idle") is right. The code anchor is not.
   - **Fix.** Record the owner only on a root-status change from `Working` to `Done` or `Idle`.
   - Add a Red test through `apply_program_reports` where the first report is `Idle`. Expect no owner.

6. **Low. Any process can start unlimited hook-trust probes.**
   - **Where.** D4 refreshes the probe on every rescan. Any same-uid process can trigger a rescan with `nergal rescan-agents` (`S/hooks/cli.rs:13-23`).
   - A prompt-injected agent can loop this call. Each call spawns a `codex app-server` that lives up to 5 s.
   - **Fix.** Allow one probe at a time, and fold requests that arrive meanwhile into one rerun. Add a test.

7. **Low. A hung GUI adds 2 s to every hook.**
   - **Where.** G4 sets an ack timeout of about 2 s on every CLI path, including `PreToolUse` and the statusline.
   - If the GUI hangs, `connect` still succeeds through the socket backlog. Every tool call then waits the full 2 s.
   - Today the write returns at once.
   - **Fix.** The walk takes microseconds, so a timeout of about 250 ms is enough. Pin the value in the spec.

Round-3 status:
- Items 3, 4, 5, 6, 7 and 8 are resolved.
- Item 1 is resolved for relaunched agents and other programs in the foreground. Items 3 and 5 above leave gaps in how the turn owner is recorded.
- Item 2 is resolved only for peers that stay inside another live tree. Item 1 above shows the bypass.

VERDICT: REVISE
