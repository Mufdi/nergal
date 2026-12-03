# Round 5 review: agent owner (D6/G4) and per-owner requeue (D8/G5)

## What holds (checked against the code)

- **Owner recording at SessionStart.**
  - `turn_owner_for_stop` (`hooks/server.rs:435-443`) and `owner_identity_of_walk` (620-636) work unchanged for a top-level `SessionStart`. The hook CLI's ancestors include the agent, and the agent leads the foreground group from fork.
  - `is_top_level_chain` (1315) already keeps a nested `claude -p` out. Its Stop and SessionStart cannot clear or replace the outer owner.
- **Refusing late notes closes the settle race.**
  - `drain_idle`'s callback (`delivery.rs:424-447`) runs `clear_in_flight` first, then the DB mark, then the new `note_consumed`.
  - Any owner change, `mark_dead_if` or `end_owner` either takes the note or makes `note_consumed` refuse it. Every interleaving ends in a requeue or a duplicate.
- **Only two paths consume messages:** `delivery.rs:441` and `messaging.rs:695`. G5 covers both.
- **`mark_live` cannot overwrite an entry that still has notes.** `reserve_session_pty` (`pty.rs:1472-1477`) only inserts into an empty `session_ptys` slot, and every path that empties that slot runs `mark_dead_if` too.
- **A same-process re-record does not count as a replacement.** `/clear`, `compact` and `/resume` keep the process (`hooks/events.rs:30-34`), so the `(pid, start_time)` key stays the same and nothing is requeued spuriously.
- **Removing the send-path branch is consistent.** Without `messaging.rs:618`, the send path follows busy → `just_idled` → `ready_for_wake` → poll, the same order as the drain (659-668).

## Issues

1. **Medium: a requeue can run on the PTY reader thread and block it on the DB mutex.**
   - Two owner-replacement triggers run inside `apply_program_reports` on the reader thread:
     - recording at the OSC query (`pty.rs:538-540`)
     - recording at a root status turn end (`record_osc_turn_owner`, 569)
   - G5 only says the requeue SQL runs "after the map and `session_ptys` locks are released". It does not say "off the reader thread".
   - The codebase already forbids this: `pty.rs:300-301` says "The DB mutex can be held across slow writes; the PTY reader must keep draining output", and `persist_codex_turn_marker` spawns a thread for that reason.
   - **Effect:** on every relaunch the reader stalls behind the DB lock, so terminal output freezes. Any path that holds the DB lock while writing to that PTY would deadlock, because the write blocks while the reader does not drain.
   - **Fix:** state that requeues triggered from the reader thread (and from the EOF path for consistency) run in `std::thread::spawn` or `spawn_blocking`, as `pty.rs:301` does. Add a test that the reader thread never takes `SharedDb`.

2. **Medium: the plan does not define what happens to a consumption when there is no current owner.**
   - `OwnerKey` is the leader `(pid, start_time)` or a marker. `read_messages` captures "the caller's current `OwnerKey`", which can be absent:
     - the SessionStart walk missed (the design's own risk row)
     - Codex before its first report
     - `TurnOwner::Group` with a failed `start_time_of`
   - The plan defines neither the key nor whether such a note is accepted or refused. The easiest implementation (`let Some(key) = … else { return }`) leaves M consumed with no note, which breaks the invariant.
   - **Fix:** make "no owner" an explicit key whose notes are requeued when any owner is recorded or the PTY ends, or refuse such notes and requeue them at once. Add a scenario: "read_messages before any owner is recorded, agent killed → requeued".

3. **Low: a turn-end clear removes notes taken after the turn it reports.**
   - `busy_rule` (`messaging.rs:34-40`) lets a wake land with root `working` and hook `idle`, so the Stop drain can paste M2 before Done(N) for that same turn has been applied.
   - The PTY reader then applies Done(N) late, after M2's note (paste, 250 ms settle, DB mark). "Root status turn end clears the owner's notes" removes M2, which is still unprocessed.
   - The mirror case: a root `Done` makes the target not busy, a send or the ready drain wakes it, and a delayed Stop(N) then clears M2.
   - If the agent is killed during M2's turn, M2 stays consumed. That is the exact case the plan rejected `agent_completed` for in round 4.
   - **Fix:** give each note a sequence number. A turn end clears only notes taken before that turn started (`UserPromptSubmit` or the Working transition). Otherwise, for Claude sessions clear only on Stop, and accept that the mirror case stays open.

4. **Low: a late `SessionEnd` ends whichever owner is current.**
   - `end_owner(session)` follows `clear_turn_owner` (`server.rs:1656`), which ignores who sent the event.
   - A disarming `SessionEnd` from the old process that is handled after the new process's `SessionStart` wipes the owner just recorded. Its notes are requeued (only a duplicate), but the resumed session goes back to waiting for its first turn end, which defeats G4's purpose.
   - `bind_hook_event` accepts this event when the old agent was still alive at walk time.
   - **Fix:** end the owner only when the SessionEnd walk's ancestors contain the owner's leader pid (`walk.ancestors` is already computed). Add a scenario for this ordering.

5. **Low: recording at the OSC query overwrites the identity pids taken from the walk.**
   - `record_osc_turn_owner` stores `agent_pids: vec![leader]` (`pty.rs:383`), and G4 reuses it for the query.
   - With a launcher that does not `exec` (a wrapper script, `npx`), the walk at SessionStart stores `[wrapper, claude]` (`agent_pids_in_group`, `server.rs:639`). The query, which arrives later, replaces that with `[wrapper]`.
   - `foreign_reader_gate` then sees claude's tty stdin as a foreign reader, and every wake is withheld until the next Stop re-records the pids.
   - **Fix:** when the key is the same, keep the union of the recorded pids, or keep the existing identity.

6. **Low: targets without process groups cannot meet the invariant.**
   - Every record there is the same marker, so a relaunch never replaces the owner, and the sweep has no start time to compare.
   - A SIGKILLed agent's notes are cleared by the next process's first turn end, which is round-4 issue 1 again.
   - The platform is frozen, but the spec states the requirement with no platform scope.
   - **Fix:** either scope "An unprocessed delivery is requeued…" to targets with process groups, or treat a top-level `SessionStart` with source `startup` on marker targets as a replacement.

## Buildability note

The capture "with the readiness decision" changes the signature of `SessionDelivery::ready_for_wake` (`delivery.rs:42`), which returns `bool` today. Every fake must follow, including `NoopDelivery` and `test_support`, and so must the callers in `worktree_sessions.rs` and `deliver_rename`. Task 5.4 should name that trait change.

Issues 1 and 2 would ship real defects as the plan is written: a reader stall, and a silent loss path. Both fixes are small.

VERDICT: REVISE
