# Review: cross-session-thread-lifecycle (FRI-658)

1. **High: dedup becomes permanent for a pair.** `cross_session_dedup_exists` (`db/cross_session.rs:111-118`) matches `thread_id + dedup_key` with no time bound. Today a thread lives 30 minutes, so that bound was implicit. Under D2 a pair keeps one thread forever and reopens it. Any repeated short body ("ok", "done", "ack", a recurring status ping) would then return `duplicate_suppressed` for the life of the pair, which is a silent message loss. Fix: limit dedup to messages recorded since the thread last opened or reopened (store a `reopened_at`), or to a recent window. Add the scenario "the same body after a reopen is delivered".

2. **High: the requeue bound misses the exact case it targets.** The `Stop` handler writes `last_stop_at = now` in seconds (`hooks/server.rs:1303-1307`, called at 1456). It then runs `drain_idle` in the same handler (1581), so a wake from the Stop drain gets `agent_consumed_at == last_stop_at`, usually in the same second. D8's strict `agent_consumed_at > MAX(last_stop_at, live_since)` skips that message, and it is lost if the session dies before its next turn. Fix: millisecond timestamps, or a monotonic per-session turn counter stored with the consumption. Switching to `>=` alone is not enough. Add a scenario: Stop, then a same-second drain, then PTY end, and the message is requeued.

3. **High: the sweeper and the send path can overwrite each other's thread status.** The plan's mitigation table says "Both run under the DB lock". That is false:
   - The sweeper lists expired threads under one lock and closes each one under a separate lock (`messaging.rs:790-799`).
   - The send path reads the thread at 510 and writes the status at 589, in separate `with_db` calls.
   - With a sliding deadline, the sweeper can close a thread that a send just extended or reopened. The result is a closed thread holding a fresh message, a spurious `thread-closed` event and a spurious summary.
   - Fix: make `close_thread` a conditional `UPDATE … SET status='closed' WHERE id=? AND status='active' AND deadline_at <= ?now`, and emit and summarize only when exactly one row changed. Run resolve, expire, reopen, insert and the deadline write as one transaction.

4. **Medium: the pair lookup can create two threads for one pair.** Concurrent A→B and B→A sends with no existing thread both find nothing and both insert, so "one thread per pair" breaks on the first exchange. Put the lookup and the insert in the same transaction.
   - Relay threads have the same problem in another form. `store_relayed_message` (423-450) creates its own two-party threads with a 7-day deadline, and `latest_pair_thread` will select them as the pair's thread. The plan should say whether relays use the pair lookup and how `RELAY_FALLBACK_SECS` interacts with the sliding deadline.

5. **Medium: removing the turn owner exposes startup and resume dialogs, and the plan never checks this.** The removed gate also kept wakes out of the trust screen (comment at `messaging.rs:619-620`). From now on only `busy_rule` protects those screens: root `Blocked`, or hook mode `running`. This does not revisit the decision to drop the rule; it is about landing that decision safely.
   - `osc_turn_owner` (`pty.rs:233-243`) shows that Claude Code sends a startup `Idle` report.
   - The plan does not confirm that the Claude trust or resume dialogs, or the Codex update and trust prompts, report `blocked` or keep hook mode `running`.
   - A paste followed by `\r` into a numbered menu selects an option.
   - Fix: verify it on the installed build, and add a spec scenario "a resumed session at a startup dialog withholds the wake".

6. **Medium: argv-based agent detection is weaker than the `leader_start` identity it replaces.** `is_claude_process` accepts any process whose first two argv entries contain `claude-code` or end in `/claude` (`platform_proc.rs:528-530`).
   - `vim claude-code-notes.md` or `less /usr/bin/claude` would pass.
   - So would `claude doctor` or `claude mcp` running in the shell after the agent exited, while hook mode is stale at idle. The paste would land in an editor or pager.
   - The foreign-reader rule in D6 trusts group members by the same test.
   - Fix: match on the executable path. Fall back to argv only when the executable is `node` and argv[1] is the claude-code CLI script. For Claude, also require that the OSC 7501 query was seen in this PTY.

7. **Medium: requeue on `SessionEnd` needs the late-event guard.** `server.rs:1657-1662` already protects a newer live PTY from a late `SessionEnd` sent by a dead process. D8 has no such guard. A late `SessionEnd` would requeue messages the new PTY's agent is processing, and they would be delivered twice.
   - The plan also needs to say which `SessionEnd` reasons requeue (compare `disarms_on_session_end`).
   - The plan calls `SessionEnd` a "PTY end", but the PTY survives when the agent exits to the shell. Fix the wording.

8. **Medium: the summarizer plan understates the code change and skips the summary opt-in.**
   - The instruction is built into each backend: `agent_cli.rs:45-48` formats `INSTRUCTION` plus `SESSION TRANSCRIPT:`, and the API-key backend does the same. `summarize_text(instruction, text)` therefore needs a change to the `Summarizer` trait and to both backends, not a wrapper in `mod.rs`.
   - Summaries are opt-in and `Off` by default (`mod.rs:1-4,85`). The plan gates only on `cross_session.enabled`. It must resolve `effective_summary_backend` and skip silently when it is `Off`. Sending other sessions' message bodies to an LLM backend without that opt-in is a consent issue. The spec needs this case.
   - **Ordering:** in "close at send time, then reopen", the new message is inserted before the spawned summary reads the thread. It gets folded into the old summary and skipped on the next close. Capture the maximum `created_at` at close time and pass it as the upper bound.

9. **Medium: the frontend per-session thread breaks under auto-select.**
   - The `crossmsg:new` listener (`crossSession.ts:135-140`) selects every new thread, whoever the participants are. Under a derived atom bound to the active session, traffic between B and C overwrites A's open thread, which violates the new requirement.
   - `crossSessionMessagesAtom` stays global. A fetch that resolves after a tab switch shows the previous session's messages.
   - Fix: say which session's entry auto-select writes to (for example, only when the active session is a participant). Drop fetch results whose thread id no longer matches. Add `crossmsg:thread-summarized` to the refresh listeners.

10. **Low: config.** "Rewrite 1800 to 3600 once" really means every load, since nothing marks the rewrite as done. Say so. `load_read_only_from` must not write the file.

11. **Low: spec wording.** The scenario "Budget exhausted" now asserts the opposite of its name. Rename it "No message budget".

12. **Low: missing tests.** There is no test for:
    - the sweeper racing a send (item 3);
    - dedup after a reopen (item 1);
    - a late `SessionEnd` (item 7);
    - a same-second Stop and drain (item 2);
    - a summary snapshot bound (item 8);
    - auto-select between two other sessions (item 9).

**Rollback** is otherwise sound: migration 036 only adds nullable columns, an older build ignores the summary columns, and `msg_budget` falls back to the serde default. Item 1 makes reopened threads unusable even before any rollback.

VERDICT: REVISE
