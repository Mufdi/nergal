## Adversarial review

Scope: `codex-thread-resume` (FRI-635), diff `8f4439cc..855de088`. Realistic use only. Each finding has a severity, location, failure scenario and fix.

### Findings

**1. important: no cleanup path exists after the message is stored, and the test does not exercise one**
`src-tauri/src/mcp/worktree_sessions.rs:1153-1170` and `src-tauri/src/mcp/worktree_sessions_resume_tests.rs:309-326`.
- Design D6 and task 7.2 say a failure after `Stored` deletes the stored thread. No approval code calls `delete_cross_session_thread`. Only `store_relayed_message` uses it, for its own insert failure.
- The test `a_failed_approval_removes_the_stored_thread_and_message` calls `db.delete_cross_session_thread` directly. It proves the DB helper, not the approval behavior.
- The steps after `Stored` in the backend cannot fail today. The realistic failure is in the frontend: the approval returns, then the PTY launch fails (for example `codex` is missing).
- Scenario: the message stays stored, the requester retries, the human approves again. `store_relayed_message` opens a second thread without a dedup check. After the first turn the wake pastes the same body twice.
- Fix: make `store_relayed_message` reuse an existing undelivered message with the same `dedup_key` for `(sender, to)`. Reuse its thread instead of inserting a new one.
- Fix: change the test to approve through `resume_with_delivery` with a forced failure, or drop the claim from task 7.2 and D6.

**2. nit: `send_to_session` reports `revivable: true` for a target id with no session row**
`src-tauri/src/mcp/messaging.rs:485-503`.
- `target.is_some_and(..)` is false for an unknown id, so the result says `revivable: true` and points at `request_session_resume`. That call then returns `unknown_session`.
- Fix: return `unknown_session`-style hint, or `revivable: false`, when `find_session` returns `None`.

**3. nit: disk read of `Config::load()` while holding the DB lock**
`src-tauri/src/mcp/delivery.rs:363-366`.
- The settle callback calls `Config::load()` inside `if let Ok(g) = db_for_settle.lock()`. A slow config read blocks every other DB user.
- Fix: load `deadline_secs` before taking the lock, as `read_messages` already does.

**4. nit: a replaced tail's already queued events still reach the sink**
`src-tauri/src/agents/codex/adapter.rs:434-445`.
- The relay task forwards every event without checking its generation. `bind_if_current` guards only `bound_threads`.
- Events queued by an older tail just before `cancel()` can still reach the consumer after the new launch started. This includes `AgentThreadId`, which the consumer writes to the DB.
- The window is tiny and the old and new thread ids usually match, so this is not important.
- Fix: compare `generation` against `tails.get(session)` in the relay loop before `sink.send`, and drop stale events.

**5. nit: the resolve loop re-walks and stats the whole sessions tree on every poll, even for `ById`**
`src-tauri/src/agents/codex/rollout_resolver.rs:218-245` and `rollout_tail.rs:176-198`.
- `collect_rollouts` calls `entry.metadata()` on every rollout file each poll: every 200 ms for 20 s, then every 2 s while the session lives.
- A Codex session that sits idle for days keeps this running. For `ById` the file name alone decides, so the stat is wasted.
- Fix: filter by file name first for `ById`. Call `metadata()` only for files that pass.
- Fix: optionally stop after N hours of the slow phase, or watch the sessions directory with `notify`.

**6. nit: the resolved tail outlives the PTY and keeps its `notify` watcher until the next launch or session delete**
`src-tauri/src/agents/codex/adapter.rs:469-479`, `src-tauri/src/commands/workspaces_sessions.rs:634`.
- `stop_event_pump` runs only on session delete. The liveness stop covers only the resolve phase. After a close, a resolved tail and its `bound_threads` entry stay.
- The behavior is correct, because `bound_threads` correctly blocks other sessions from taking that thread, and a revive replaces the tail. It does not match the task 3.3 wording "stops polling when the session is not live" for the attached phase.
- Fix: say so in `implementation.md`, or end the attached loop when `probe.is_live` turns false.

**7. nit: removed doc comments on `tails` and `session_cwds` without cause**
`src-tauri/src/agents/codex/adapter.rs:32-39`.
- The diff deleted the WHY comment of `session_cwds` (rollout matching by cwd) and the `tails` comment. The new fields have none either.
- This breaks "every changed line traces to the request". The `session_cwds` reason still holds.
- Fix: restore the `session_cwds` comment.

**8. nit: `installed_session_probe` is a trait method used only by tests**
`src-tauri/src/agents/mod.rs:750-752`.
- A test seam sits on the production `AgentAdapter` trait with a default `None`.
- Fix: gate the method with `#[cfg(test)]`, or test through `start_event_pump` behavior instead.

### Checked, no finding

- **Paste only after a completed turn:** `mark_live` resets `turn_owner`, and `ready_for_wake` needs a turn owner. The stored message is not pasted before the first completed turn.
- **Exactly once, right sender:** `wake_note` names `from_session` (R). Consumption is marked only after a confirmed submit, and an in-flight guard blocks a second paste.
- **No `--last` for an agent revive:** `request_session_resume` and `resume_delivery` both refuse a Codex row without a stored id. A manual reopen still uses `--last`.
- **Thread binding:** `record_agent_thread_id` skips an id that another row stores, validates the UUID, and updates only the named row. All of this runs under one DB guard. `AgentThreadId` is `skip_deserializing`, so the hook socket cannot forge it.
- **Taken ids and generations:** `bound_threads` excludes the session's own entry. A relaunch replaces the tail and clears the old binding. On Linux, a held-files filter ties candidates to the session's own PTY tree.
- **Production panics:** the new code has no `unwrap` or `expect`. The held-files read and the probe never touch the `instances` lock. The probe reads only `live_ptys`, and the DashMap guard drops before `descendants`.
- **Platform gating:** `held_files` and `LivePtyProbe::held_files` have `cfg` stubs for non-Linux targets.
- **Relay deadline:** consuming a relay message shrinks the 7-day fallback to `now + deadline_secs`. A normal thread keeps its deadline.
- **Comments and paths:** the added comments explain WHY. No machine path appears in committed files. The `~/.codex` mention in module docs is the generic Codex layout.
- **Tasks:** 9.3 to 9.6 are correctly unchecked (live walk). The other `[x]` tasks match the code except the cleanup claim in finding 1.

### Residual risk to confirm at the walk (tasks 9.4 and 9.5)

If Codex does not keep the rollout open, the Linux held-files filter never matches. No thread id is stored, and every agent revive is refused. Only a `debug` log marks this. Consider an `info` log once per tail after the slow phase starts, naming the unheld candidate.

### Resolution

1. Fixed: `store_relayed_message` reuses an undelivered message with the same sender, target and dedup key (`db.cross_session_undelivered_thread_for`); design D6 and task 7.2 now describe the idempotent store instead of a cleanup path.
2. Fixed: an id with no session row returns `revivable: false` and a "does not exist" hint.
3. Fixed: the relay task and `bind_if_current` check the adapter's current launch generation and drop stale events.
4. Fixed: the attached tail checks `probe.is_live` on the slow schedule and ends, dropping watcher and sink.
5. Fixed: `Config::load()` runs before taking the DB lock in the settle callback.
6. Fixed: `ById` filters by file name suffix before any `stat`; directories use the free `file_type`.
7. Fixed: the `tails` and `session_cwds` comments are restored.
8. Not changed: `installed_session_probe` is used by production code in `pty.rs` (FRI-636), so it cannot be `#[cfg(test)]`.
9. Fixed: the unheld-rollout log is `info` and says no thread id is bound.

Open: the locked `an_unknown_target_keeps_the_resume_hint` contradicts finding 2 and the new locked test; it needs an owner edit.
