# Round 2 review: cross-session-thread-lifecycle (FRI-658)

## Round-1 items

- **Fixed:** 1 (dedup bounded by `opened_at`), 3 (conditional close, one send transaction), 4 (pair lookup in that transaction, relays routed through it), 6 (executable-only identity plus `armed`), 8 (trait change, opt-in gate, upper bound), 9 (participant-only auto-select, stale-fetch drop), 12 (tests).
- **Fixed with a remaining race:** 2. The id list avoids the timestamp problem, but see item 2 below.
- **Fixed by a deferred check:** 5. Task 7.6 is an acceptable gate, since a gap it finds becomes a fix in group 4.
- **Mostly fixed:** 7. The wording on `clear`/`resume` reasons is wrong (item 4 below).
- **Partly fixed:** 10. The design and the implementation notes now contradict each other (item 6 below).
- **Accepted:** 11. The `openspec validate` constraint on the scenario name is a fair reason.

## New and remaining issues

1. **High: a reply with `thread_id` to a closed thread still fails, and the wake note tells agents to reply that way.**
   - `wake_note` (`delivery.rs:273`) instructs: "You may reply with send_to_session(to=<from>, thread_id=<thread>)". Each line also names the thread.
   - `messaging.rs:528-534` returns `thread_closed` for any thread that is not `active`.
   - The design's state diagram says "closed → active: next send by the pair (or by thread_id) / reopen". But the spec, D2, G2 and tasks 2.1–2.3 only define a reopen for the pair lookup when `thread_id` is absent. Nothing removes or changes the `thread_closed` branch.
   - This change creates exactly the case that breaks. A message waits for a resumed or requeued session longer than 1 hour, or a recipient answers after 1 hour of silence. The thread is then closed by the sweeper, and the reply the note asked for is rejected.
   - The send-time expiry close is also only described for the pair path. An explicit `thread_id` to an expired but still `active` thread goes through `record_cross_session_send` with no stated behavior.
   - **Fix:**
     - Define the explicit-`thread_id` path: a closed thread reopens when the sender is a participant, so three-party threads also reopen.
     - Or make `thread_closed` fall back to the pair lookup.
     - Add scenarios "A reply by thread_id to a closed thread reopens it" and "A three-party thread reopens by thread_id". Update the existing `messaging.rs:1021` assertion.

2. **Medium: requeue loses a message when the agent ends between the DB mark and the list push.**
   - In `drain_idle`'s settle callback (`delivery.rs:424-447`), the plan's `note_consumed` comes after `mark_cross_session_agent_consumed`.
   - If EOF or kill runs `take_consumed` between those two steps, the ids are marked consumed but never listed. The later `note_consumed` then targets a removed or replaced `LivePty`.
   - The callback also has no PTY id today (`SettleCallback` only takes `bool`), but `note_consumed(session, pty, ids)` needs one.
   - **Fix:**
     - Capture the PTY id when the wake starts.
     - Push to the list before or atomically with the DB mark.
     - If that PTY is no longer live at settle time, requeue at once.
     - The same applies to `read_messages` (`messaging.rs:692-700`).
     - Add a test for EOF between the mark and the note.

3. **Medium: a sliding write cancels the relay fallback.**
   - D2 sets `deadline_at = max(deadline_at, now + RELAY_FALLBACK_SECS)` for a relayed message.
   - But D1 says every recorded message sets `deadline_at = now + deadline_secs`. A normal message in the same pair thread while the relay is still unconsumed therefore drops the deadline back to 1 hour.
   - Delivery still works, because `cross_session_undelivered_for` (`db/cross_session.rs:268-271`) does not filter on thread status. But the thread closes and gets summarized under the revived session, and item 1 then rejects its reply.
   - **Fix:** have D1's write keep the larger deadline while the thread has an unconsumed relayed message, or drop the fallback and rely on item 1's fix. State which one.

4. **Low/medium: `SessionEnd` reasons `clear` and `resume` do not end the agent.**
   - `disarms_on_session_end` (`hooks/events.rs:32-34`) excludes `clear` and `resume`, because the agent process continues.
   - The plan says "all SessionEnd reasons requeue … the messages wait for the next agent run". For `clear` and `resume`, the agent is still running, and the requeued messages are drained straight back into the session.
   - Also, an Esc interrupt fires no `Stop`, so an interrupted wake's ids stay listed into the next turn.
   - **Fix:** state the intended behavior for each reason (either is defensible), make D8's wording match, and add a scenario for `/clear`.

5. **Low: summary backend choice and missing participants.**
   - D5 requires the backend to be not `Off` for every participant's project. It does not say which participant's backend or agent command runs the request when projects use different backends.
   - It also does not cover a participant whose session row or project can no longer be resolved. Skip is the safe default; say so.
   - Spec wording: "not `Off` for every participant's project" reads ambiguously. Write "not `Off` for any participant's project".

6. **Low: the config notes contradict each other.**
   - D4 and G1 say the mapping runs on every load and "the next normal save persists it".
   - The Builder note says "the legacy rewrite must persist from the backend", because `save_config` drops backend-owned keys.
   - Since the mapping runs on every load, persisting does not matter. Delete the trap note, or say that nothing needs to persist.

7. **Low: `armed` can outlive the agent.**
   - Arming is cleared on `SessionEnd` or EOF, but an agent killed with SIGKILL sends no `SessionEnd`.
   - The PTY then stays armed, and a later `claude doctor` (an Ink TUI in raw mode, executable `claude`) passes the identity check.
   - **Fix:** clear the arming when the foreground group returns to the shell. Otherwise record this case as an accepted risk.

8. **Low: auto-select changes a background session's open thread.**
   - Writing into every participant's entry means that when B is in the background, B's open thread silently switches to the newest thread.
   - This is probably intended. State it in the history-UI requirement so FRI-657 does not undo it.

**Rollback** is unchanged and sound. Migration 036 only adds nullable columns, and an older build ignores them.

VERDICT: REVISE
