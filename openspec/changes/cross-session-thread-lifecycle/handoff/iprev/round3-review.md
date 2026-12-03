# Round 3 review: cross-session-thread-lifecycle (FRI-658)

## Round-2 items

- **1 (reply by `thread_id` to a closed thread): fixed.** The explicit-`thread_id` path now covers expiry and participant reopen, with scenarios for both, and the inline test is updated.
- **2 (requeue race): partly fixed.** The note-after-take ordering is correct. Two new gaps remain (items 1 and 2 below).
- **3 (relay deadline): fixed in design.** D1 and the spec now use `max(...)`. Two texts still say plain `now + deadline_secs` (item 5).
- **4 (`clear`/`resume`): fixed.** Requeue is now gated on `disarms_on_session_end`, with a `/clear` scenario.
- **5 (summary backend), 6 (config note), 8 (background auto-select): fixed.**
- **7 (`armed` outliving the agent): fixed, but the fix adds a regression** (item 3 below).

## New and remaining issues

1. **High: the PTY EOF path, as written, can lose the message it is meant to protect.**
   - G5 says "PTY EOF … take the list before `mark_dead_if`".
   - `on_agent_pty_eof` (`pty.rs:1501-1507`) and `kill_session_pty_inner` (`pty.rs:2451-2456`) call `mark_dead_if`, which does its own `live_ptys.remove_if`. `live_ptys` is a sharded map, not "the `AgentState` lock" that D8 relies on.
   - If `take_consumed` and `mark_dead_if` are two separate steps, a `note_consumed(session, pty, ids)` can run between them. It finds the `LivePty` still present with the same `pty_id`, adds to the now-empty list and returns `true`. `mark_dead_if` then drops that list, and M stays consumed for good.
   - The new scenario "The agent ends between the consume mark and the list update" will not catch this unless the test lands the note in exactly that gap.
   - **Fix:** take the list in the same `remove_if` that ends the run. `mark_dead_if` should return the removed `LivePty`'s `consumed_since_turn`. State that ending the run and taking the list are one atomic step.

2. **Medium: `SessionEnd` requeue uses a "run" key it cannot get.**
   - The PTY outlives the agent. D8 and G5 key `note_consumed` on `(session, pty)`. After a disarming `SessionEnd`, the PTY stays live with the same `pty_id`.
   - A wake whose settle callback fires after `SessionEnd`'s take finds the run "alive", adds its ids and returns `true`. The ids then sit in the list until the user relaunches the agent in that shell, and the new run's first `Stop` clears them. M is consumed but was never processed, which breaks the stated invariant.
   - Separately, G5 says requeue only when "`live_pty(csid)` matches the event's PTY". Hook events carry no PTY id (no `pty_id` anywhere in `hooks/`). The guard cited at `server.rs:1657-1662` only checks that the current live PTY is armed. It cannot tell a late `SessionEnd` from an old process apart from a current one.
   - So the scenario "A late SessionEnd requeues nothing" cannot be implemented as described.
   - **Fix:**
     - Add a run generation to `LivePty`. Increment it on every take (at `SessionEnd` and at EOF or kill). The wake captures `(pty_id, generation)`, and `note_consumed` refuses on a mismatch and returns `false`, which requeues at once.
     - For the late-event guard, name a real mechanism. One option is matching the hook's agent `session_id` against the current run's (recorded at `SessionStart`). The other is the peer pid from the hook socket's `peer_cred` against the PTY's shell pid.
     - If neither is done, change the scenario to "a late `SessionEnd` may requeue (duplicate delivery), never lose". The requeue invariant accepts duplicates.

3. **Medium: "a wake evaluation that finds the shell in the foreground disarms the PTY" turns a suspend into stuck delivery.**
   - Arming happens only when the OSC 7501 query is seen (`pty.rs:538-540`).
   - Scenario: Claude Code is suspended with Ctrl+Z while a message is queued. The readiness poll runs (the session is not busy) and sees the shell's group, so it disarms. After `fg`, Claude Code does not re-send the query unless it does so on SIGCONT, which is unverified. The PTY stays unarmed for the rest of that run.
   - Effect 1: `agent_group` never matches Claude, so every wake is withheld and the poll spins at 15 s.
   - Effect 2: root-status reports are ignored, because `reports_apply` needs `armed` for Claude. The session indicator freezes too.
   - The turn owner did not have this problem: the same group came back in front after `fg`.
   - **Fix:** bind arming to the agent process instead of disarming on a sighting. At arm time, record the foreground leader's `(pid, start_time)` (`pgrp_of` and `start_time_of` already exist). At wake time, require the current leader to match it. A killed agent followed by `claude doctor` then fails on a new pid, with no disarm side effect.
   - Otherwise, add a task 7.6-style check that Claude Code re-queries after SIGCONT, plus a scenario "A suspended and resumed agent still receives wakes".

4. **Low: the PTY id captured by the wake must be the one pasted into.**
   - `wake_idle` pastes by session id (`delivery.rs:101`), and `SettleCallback` is `FnOnce(bool)` (`delivery.rs:24`).
   - If the PTY id is read separately from `paste_to_session`, a relaunch in between makes the note target the new run while the message was pasted into the old one.
   - **Fix:** return the PTY id from `paste_to_session`, or read it under the same `session_ptys` lock.

5. **Low: two texts still state the old deadline write.**
   - The spec's first paragraph still says "Every recorded message SHALL set `deadline_at = now + deadline_secs`". A later sentence in the same requirement says `max(deadline_at, now + deadline_secs)`.
   - G1's description of `record_cross_session_send` says "writes `deadline_at = now + deadline_secs`".
   - The scenario "A pending relay keeps its thread open" would catch a literal build, but the spec is self-contradictory. Use `max(...)` in both places.

6. **Low, accepted risk: consuming any message lowers the deadline.**
   - `mark_cross_session_agent_consumed` (`db/cross_session.rs:179-184`) lowers the thread deadline when any message is consumed, not only a relayed one. With shared pair threads, consuming one message can cut short the 7-day fallback of another relayed message still pending in the same thread.
   - Delivery still works, because the undelivered query ignores thread status, and item 1 of round 2 makes the reply reopen the thread. The cost is an extra close and summary. Accept it and note it in D2.

7. **Low, accepted risk: the requeue duplicate and the summary.**
   - A requeued message can already be in a thread summary from an earlier close. This is harmless.

## Other areas

- **Security:** the summary opt-in gate is now "any participant `Off` or unresolved → skip", which is correct. No new injection surface, because thread bodies go to the existing summarizer path.
- **Rollback:** unchanged and sound.

Items 1 and 3 would ship real bugs: a rare message loss, which breaks the plan's own invariant, and wakes stuck after Ctrl+Z. Item 2 breaks the requeue invariant after `SessionEnd`, and its late-`SessionEnd` scenario cannot be built as written. Each fix is a few lines of design text.

VERDICT: REVISE
