# Round 4 review: requeue (D8/G5) and agent identification and arming (D6/G4)

## Round-3 fixes that hold

- **`mark_dead_if` returns the removed `LivePty`.** Its `remove_if` (`agents/state.rs:458-467`) and the `get_mut` that `note_consumed` will use take the same DashMap shard lock. A note therefore lands either in the taken list or is refused. Round-3 item 1 is closed.
- **The generation is read under the `session_ptys` lock.** The lock order is `session_ptys` → `live_ptys` shard, the same as the kill path (`pty.rs:2452-2456`). There is no inversion.
- **The leader binding works for Ctrl+Z / `fg`.** The pid stays the same, and the poll keeps retrying while the job is suspended.
- **Arming is not sticky.** `take_query_seen` (`terminal/session.rs:310`) is per chunk, so the plan's "record the leader at arm time" is sound.

## Issues

1. **High: a new agent process inherits the consumed list of a dead one, and its first turn end erases it.**
   - Run boundaries are only EOF, kill and a disarming `SessionEnd`. Agent processes can also die with none of these while the PTY stays up:
     - SIGKILL
     - a crash or OOM
     - a `SessionEnd` hook that never reached the socket
   - The plan's own scenario "A killed agent does not leave the PTY armed" names this case.
   - Sequence:
     1. A wake consumes M, and M is listed in run R1.
     2. Claude Code is killed. No `SessionEnd` arrives, so the list keeps M and `run_gen` does not change.
     3. The user types `claude --resume` in the same shell. The new process lands in the same `LivePty` and generation.
     4. Its first `Stop`, or an OSC Working→Done turn end, clears the list. M stays consumed for good. This breaks the invariant.
   - The same hole is reached a second way. `run_gen` is read at paste time (G5), not when readiness is checked:
     1. A drain passes `ready_for_wake`.
     2. A `SessionEnd` then runs `end_run`, which bumps the generation and disarms.
     3. The paste captures the new generation.
     4. The note is accepted into the empty post-run list, and the next launch clears it.
   - **Fix:**
     - Make every agent start a run boundary. A top-level `SessionStart` (every source except `compact`) runs `end_run` and requeues. For Claude, arming by a leader `(pid, start_time)` that differs from the recorded one does the same.
     - Capture `(pty_id, run_gen)` together with the readiness decision and carry it to the note.
     - Add these scenarios:
       - "An agent killed with SIGKILL and relaunched in the same shell receives M again"
       - "A wake checked before `SessionEnd` and pasted after it is requeued"
     - The proptest model must include "agent start without a prior end".

2. **Medium: `agent_completed` clears the list, but it is not a turn end of the agent that received M.**
   - It is the background-agent completion notification: `hooks/server.rs:2058-2070` emits `agent:background-completed`.
   - `busy_rule` (`mcp/messaging.rs:31-40`) deliberately lets a wake land while a background agent runs (root `working`, hook mode `idle`).
   - Sequence:
     1. A background agent is running.
     2. A wake consumes M, and the main turn on M starts.
     3. The background agent finishes, and `agent_completed` clears the list.
     4. The agent is killed or exits before M's turn ends. M stays consumed.
   - **Fix:** clear only on a top-level `Stop` and on the OSC Working→Done/Idle turn end. Drop `agent_completed` from G5's "Clear at turn end" list, and add a scenario for it.

3. **Medium: arming is now required for every Claude wake, but arming depends on Claude Code sending the OSC 7501 query.**
   - `session.rs:307-309`: "only Claude Code with the protocol on sends one". The terminal-wezterm spec (line 794) says Claude Code treats the protocol as unsupported when its DA1 answer arrives first.
   - Some runs never query:
     - an older Claude Code version
     - the protocol turned off
     - `claude` started inside tmux or screen in the Nergal PTY
     - a failed support detection
   - Those runs never get a wake. Today they are delivered through the Stop-hook turn owner (`hooks/server.rs:573-617`), which never needs arming. This change silently regresses them.
   - Neither Risks nor task 7.6 mentions it.
   - **Fix:** also record the run's leader `(pid, start_time)` from the top-level `SessionStart` hook's peer walk.
     - `walk_peer` already collects `ancestor_groups` (`server.rs:529-532`). Pick the ancestor that leads a group that is not the shell's, the same logic as `turn_owner_for_stop` (435-443).
     - Accept either source as the identity.
     - This gives issue 1 its boundary for free.
     - If you keep arming as mandatory, add it as an explicit Risk and a test that shows the behavior.

4. **Low: a binary replaced on disk breaks the executable rule.**
   - `exe_file_name_of` (`platform_proc.rs:656-659`) returns the raw `readlink` name. After Claude Code's native updater or an npm global update replaces the binary, the name reads `claude (deleted)` or `codex (deleted)`.
   - Both fail the file-name rules, so every wake is withheld for the rest of that run. Long sessions span updates.
   - **Fix:** strip a trailing ` (deleted)` before matching. For the versioned rule, match on the parent path components, not the file name. Add a test.

5. **Low: the plan does not say when `read_messages` reads the caller's generation.**
   - It says only "with the caller's live PTY and generation" (`messaging.rs:692-700`).
   - If the generation is read after the DB mark, a `SessionEnd` in between gives the bumped generation. The note is accepted into the post-run list, which leads into issue 1.
   - **Fix:** capture `(pty_id, run_gen)` before the mark, and say so in G5.

6. **Low: the kill path's requeue would run while `session_ptys` is held.**
   - `mark_dead_if` runs inside the `session_ptys` lock (`pty.rs:2452-2456`). Calling `requeue_cross_session_messages` there takes the DB mutex under `session_ptys`.
   - The DB mutex can be held across slow writes (comment at `pty.rs:300`), so every paste and input would stall behind it. It also risks a lock-order inversion with any path that holds the DB and then takes `session_ptys`.
   - **Fix:** return the list out of the locked block and requeue after the lock is released, as the instance reap already does at 2460-2466.

## Note (not a defect)

D8's claim that "hook events carry no PTY id, so a late `SessionEnd` cannot be told apart" overlooks the Linux peer walk.
- `bind_hook_event` (`server.rs:415-429`) already rejects a `SessionEnd` whose sender has no live shell above it while the session has a newer live PTY.
- The "accepted duplicate" fallback is safe either way.

Issue 1 breaks the plan's own invariant through realistic paths (SIGKILL, a crash, a hook that never arrives). Issue 3 is a silent delivery regression.

VERDICT: REVISE
