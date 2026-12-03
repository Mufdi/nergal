
## Frontend

---
type: review
feature: cross-session-thread-lifecycle
reviewer: frontend
reviewed_at: 2026-12-03
verdict: FAIL
---

> Scope: `git diff 67e3a60f..HEAD -- src/` (5 files, +161 / -17). Static review; no rendered walk, as agreed.

### Pass 1 — Bugs

- [Important] `src/stores/crossSession.ts:140-146` and `src/components/crosssession/CrossSessionPanel.tsx:46-50` — Switching the active session never fetches that session's messages. The bundle holds the previous thread, so the id check yields `[]`. The detail view stays empty until the next event. → Fetch on `activeSessionIdAtom` change when the session has an open thread, via an effect in the panel or an `atomEffect`.
- [Important] `src/stores/crossSession.ts:170-176` — Background participants get their map entry set, but nothing loads their messages. When the user later activates that session, its detail view is empty (same root cause as above). Spec scenario "Switching tabs restores each session's thread" fails when the tab was not active at fetch time. → Same fix; also cover it with a test that switches sessions after a background `crossmsg:new`.
- [Important] `src/stores/crossSessionThreadScope.test.ts:30-105` — No test switches session and asserts messages for the restored thread. The first scenario only asserts the thread id, so the empty-detail bug passes. → Add a test: open T1 in A, switch to B, switch back, expect `crossSessionMessagesAtom` to hold T1 messages.
- [Nit] `src/stores/crossSession.ts:66-71` — The setter silently does nothing without an active session. `selectCrossSessionThreadLive` then drops its own fetch at the guard. Rare, but the thread never opens and nothing says why. → Return early in `selectCrossSessionThreadLive` or log a warning.

### Pass 2 — Security

- No findings. No new input paths; payload ids are only used as map keys and invoke arguments.

### Pass 3 — Compliance (vs spec, design D9, conventions)

- Jotai wiring matches D9: `sessionScopedMapAtom` registers the map, so `pruneSessionStateAction` reclaims entries on permanent close. The derived atom reads `activeSessionIdAtom` inside `get`, so there is no stale closure. `store.get` at call time is correct.
- Stale-fetch guard: it compares thread id only. A correct result is not dropped when the same thread is re-selected, or when the user returns to the same thread. Out-of-order results for the same thread can still overwrite a newer one (existing behavior, not a regression).
- `crossmsg:new` auto-select writes only `from`/`to` entries, background included. The panel still auto-opens when the view is null or `crosssession`, as before. A non-participant active session now sees the list instead of being switched into the thread, which matches the spec.
- Readers: only `CrossSessionPanel.tsx` reads the changed atoms. `msg_budget` no longer appears in `src/`; `types.ts` and `McpSection.tsx` match the Rust struct (`summary`, `summarized_at`, `opened_at`).
- [Nit] `src/components/crosssession/CrossSessionPanel.tsx:100-102` — The mark-seen effect depends on `messages`. After a session switch it fires with `[]` and marks a thread seen before its messages load. → Gate on `messageBundle.threadId === activeThreadId`.
- [Nit] `src/stores/crossSession.ts:108` — The guard comment uses `//` while neighbors use `///`. WHY content is fine. → Use `///` for consistency.
- [Nit] `src/components/settings/McpSection.tsx:72` — The default `3600` duplicates the Rust default in two places. → Hoist a constant if a third use appears.

### Harness entropy check

- Speculative abstractions: no. WHAT-comments: no. New deps: no. UI copy is English; no voseo found.

### Verdict

FAIL — The state model matches D9 and the guard is sound. But the per-session thread has no message load on session switch, so the restored detail view renders empty until the next event. Spec scenario 1 is met only for the thread id. Fix the three Important items before the walk.

## Adversarial

---
type: review
feature: cross-session-thread-lifecycle
reviewer: adversarial
reviewed_at: 2026-12-03T16:40:00-03:00
verdict: FAIL
---

> Scope: `git diff 67e3a60f..HEAD`, `openspec/` excluded from the code review and used as the contract. Static review plus code reading of the call sites. Nothing CI enforces is listed.

### Diff scope

- Files changed: 50 · LOC: +4190 / -375

### Pass 1 — Bugs

- [Important] `src-tauri/src/mcp/messaging.rs:405-408` with `src-tauri/src/db/cross_session.rs:550` — A relayed message can vanish. The relay now shares the pair thread, so dedup runs against the whole current opening. Consumed messages count too. Example: R sends "revisa el PR" to S, S consumes it, S ends. R asks to revive S with the same text. `record_cross_session_send` returns `DuplicateSuppressed`. `store_relayed_message` maps that to `Ok(thread_id)`. The user approves, S resumes, and no message is pending. Before this change every relay got a new thread and always arrived. This breaks "If a `message` was given, the system SHALL deliver it to the revived session" (agent-spawned-worktrees). → Skip the dedup gate for relays. The earlier `cross_session_undelivered_thread_for` check already makes a retried approval idempotent. Add a test: consumed identical body, then relay, expect one pending message.
- [Important] `src-tauri/src/agents/state.rs:491-499` with `src-tauri/src/mcp/messaging.rs:617-623` — A message the agent handled is requeued and delivered again after a normal exit. A turn end clears only notes taken before that turn started. `read_messages` always runs inside a turn, so its note survives that turn's `Stop`. It clears only at the next turn end. If the user exits first, `end_owner` (`state.rs:505`), the sweep or EOF release it. The resumed agent then gets the message a second time. Wakes hit the same race. The settle callback notes after `submit_to_session` (`delivery.rs:120`, `delivery.rs:482`). The OSC Working report (`pty.rs:639-640`) or `UserPromptSubmit` (`hooks/server.rs:1490-1495`) can mark the turn start first. Then the wake's own turn never clears its note. The accepted duplicate covers a partly handled message, not a fully handled one. The spec scenario "A processed message stays consumed" fails for the `read_messages` path. The proptest checks only loss, so it cannot see this. → Reserve the note's sequence number at the wake decision, before the paste. Treat a `read_messages` note as part of the running turn, so that turn's end clears it. Add a test for each path: consume, `Stop`, PTY end, expect consumed.

### Pass 2 — Security

- [Nit] `src-tauri/src/mcp/summary/thread.rs:129-141` with `src-tauri/src/mcp/messaging.rs` `list_threads` — The model answer is stored and returned without a length cap. The instruction asks for 140 characters but nothing enforces it. The text derives from other sessions' bodies, yet `list_threads` does not frame it as advisory. A participant already saw those bodies, so the exposure is small. → Truncate the stored summary. Mention in the `list_threads` description that the summary is relayed context.

### Pass 3 — Compliance (vs specs/**, design.md, implementation.md, project CLAUDE.md conventions)

- [Important] `openspec/specs/agent-spawned-worktrees/spec.md` requirement "A relayed message to a revived Codex session waits for its first completed turn" — The change breaks this requirement and ships no delta for it. A revived Codex session now gets the wake at its first idle report (`src-tauri/src/pty.rs:387-390`). The rewritten test says so: `a_revived_ready_session_is_pasted_into_before_its_first_completed_turn`. The requirement also says "a new thread"; the relay now reuses the pair thread. Its scenarios "Nothing is pasted before the first turn" and "The first completed turn delivers it once" are now false. The copy repeats the old rule: `request_session_resume` description (`src-tauri/src/mcp/mod.rs:334`) and the resume toast (`src/stores/worktreeGate.ts:98`). → Add a MODIFIED delta for agent-spawned-worktrees. Update the tool description and the toast in this change.
- [Important] `src-tauri/src/mcp/mod.rs:267` and `src-tauri/src/mcp/mod.rs:292` — The tool descriptions invite the old behavior. `send_to_session` says "omit it to start one". Now omitting reuses the pair thread and may reopen a closed one. An agent cannot start a fresh thread with its peer anymore. `list_threads` does not mention the new `summary` field. The spec requirement "list_threads tool" returns it. → Rewrite both descriptions to match the delta spec.
- [Important] Spec conformance, scenario "A queued send schedules the poll" — No test checks its THEN clause. `messaging_agent_owner_tests.rs` and `messaging_wake_gate_tests.rs` assert `queued` and a readiness check only. The send path calls `schedule_readiness_poll_source` directly (`src-tauri/src/mcp/messaging.rs:583-591`), so the mock never records a poll. → Assert that a poll runs, e.g. through a delivery seam the test can count.
- [Nit] `src-tauri/src/agents/state.rs:403-410`, `src-tauri/src/hooks/server.rs:588-596` — One concept carries two names. The spec and design D6 say "agent owner". The code keeps `TurnOwner`, `record_turn_owner`, `record_turn_end_owner` (now also run for `SessionStart`) and `turn_owner_for_stop`. The delta scenario "A first idle report records no turn owner" says the opposite in its THEN. → Rename the scenario title. Rename the code symbols, or record the mapping in design.md.
- [Nit] `src-tauri/src/db/cross_session.rs:66-90`, `src-tauri/src/config.rs:309`, `src-tauri/src/mcp/messaging.rs:415` — Stale leftovers. `update_cross_session_thread` and `set_cross_session_thread_status` have no production caller. The first one's doc says "status stays active". The `deadline_secs` doc still says "Wall-clock lifetime"; it is now an inactivity window. The `send_to_session` doc still lists "budget". → Delete the two helpers and fix the three docs.
- [Nit] `src-tauri/src/mcp/summary/thread.rs:111-119`, `src-tauri/src/mcp/summary/thread.rs:189-207` — The summary run loads every workspace once per message and once per participant. Each load holds the shared DB mutex inside an async task. → Load workspaces once per run and build a name map.
- [Nit] `src-tauri/src/pty.rs:1594` — A requeue emits `crossmsg:agent-consumed`, the event for the opposite transition. A requeue in a live, idle session also schedules no drain. The message then waits for the next `Stop`, send or poll. → Emit a distinct event, or document the reuse. Schedule a ready drain after a requeue when the session is live.
- Acceptance criteria (delta specs; only scenarios without a test or path are listed above):
  - [x] cross-session-messaging: thread lifecycle scenarios — `db/cross_session_thread_lifecycle_tests.rs`, `mcp/messaging_thread_lifecycle_tests.rs`
  - [x] cross-session-messaging: summary scenarios — `mcp/summary/thread_tests.rs`
  - [x] cross-session-messaging: owner and wake scenarios — `hooks/agent_owner_tests.rs`, `mcp/delivery_agent_owner_tests.rs`, `pty_agent_owner_tests.rs`
  - [.] cross-session-messaging: "A queued send schedules the poll" — no assertion on the poll
  - [x] cross-session-messaging: requeue scenarios — `db/cross_session_requeue_tests.rs` (state level; the hook and PTY wiring is untested, see the second bug)
  - [x] cross-session-history-ui: four scenarios — `src/stores/crossSessionThreadScope.test.ts`, `src/stores/crossSessionThreadSwitch.test.ts`

### Harness entropy check

- Speculative abstractions: no. WHAT-comments: a few doc lines restate the code (`cross_session_messages_between`, `tail_lines`), not worth a finding. New deps: `proptest` dev-only, approved. Cross-platform: `stale_owner_notes` and `end_owner_for_session_end` are `cfg`-gated with stubs; no ungated unix seam found.

### Verdict

FAIL — The thread lifecycle and the conditional close are sound. The sweeper race and the participant gate hold. Two defects remain in message delivery. A relay with a repeated body is silently dropped. A handled message is requeued and delivered twice after a normal exit. The change also contradicts the agent-spawned-worktrees spec without a delta. The tool descriptions still invite the old thread behavior. Fix the five Important items before the walk.

## Security

---
type: review
feature: cross-session-thread-lifecycle
reviewer: security
reviewed_at: 2026-12-03
verdict: FAIL
---

> Scope: `git diff 67e3a60f..HEAD -- src-tauri src`, committed tree only. Static review. No local model runs.
> Attacker model: untrusted content steering one agent session, and programs printing to another session's PTY. Same-user self-harm is out of scope.

### Pass 2 — Security

- [Important] (needs_validation) `src-tauri/src/mcp/summary/agent_cli.rs:60-68`, `src-tauri/src/mcp/summary/thread.rs:117`, `src-tauri/src/mcp/summary/thread.rs:129` — The thread summarizer feeds other sessions' bodies to an unrestricted headless agent.
  - Boundary: a message body from agent session A reaches `claude -p` with default tools (`agents/claude_code/adapter.rs:177`).
  - The child inherits the app's working directory, usually the home directory. No tool, MCP or cwd restriction is set.
  - Result: an injected body may make the summarizer read local files without a permission prompt.
  - The output is stored uncapped and returned by `list_threads` to every participant, including A.
  - Session summaries already share this weakness. This change adds a second path with a direct return channel.
  - Fix: spawn the summarizer with built-in tools and MCP servers disabled, in an empty temp directory.
  - Fix: enforce the stored length cap planned in task 7.6 (280 characters).
  - Validation: owner run with a canary file in the summarizer's cwd and a body asking to quote it.
- [Important] (needs_validation) `src-tauri/src/mcp/messaging.rs:546`, `src-tauri/src/pty.rs:387`, `src-tauri/src/pty.rs:420` — The first-turn gate is gone, so startup dialogs depend on a `blocked` report.
  - Boundary: another session's message becomes a paste plus Enter inside this session's dialog.
  - Result: a dialog reporting idle, not blocked, accepts its default option without the user.
  - Examples: a Codex update prompt or a resume choice. Body characters may also select options.
  - Task 8.6 covers it. Make 8.6 blocking, and add a regression test for each dialog found.
- [Nit] `src-tauri/src/mcp/summary/thread.rs:117` — Body newlines pass into the summarizer input unescaped.
  - A body can forge a line attributed to another session's name.
  - Result: the summary can misattribute agreement to a session. Prompt-level only, no capability gained.
  - Fix: collapse newlines in each body, or wrap each body in delimiters with its sender.
- [Nit] `src-tauri/src/mcp/messaging.rs:663` — `list_threads` returns the summary without the advisory label used by `read_messages`.
  - Model output then reads like Nergal metadata. Task 7.6 already plans the label.

### Checked, no finding

- SQL: every value is a bound parameter. `format!` inserts only the constant column list. `json_each` binds both ids.
- Transaction: `record_cross_session_send` runs in one `with_db` closure under the shared mutex.
- Refusals before any write return without commit, so the transaction rolls back.
- Participant gate: it runs before the expiry close and the reopen (`db/cross_session.rs:514-520`).
- A non-participant with a borrowed `thread_id` gets `not_a_participant`, and nothing changes.
- Pair lookup returns only two-member threads holding both the caller and the target.
- Read scope: `read_messages` filters by recipient and `list_threads` by participant.
- A summary reaches only participants. `get_session` already exposes broader session recaps to any agent.
- Summary opt-in: it requires cross-session messaging on and every participant project not `Off`.
- The effective backend always equals the global one, so no per-project destination mismatch exists.
- Owner spoofing by hook: a forged `SessionStart` needs a same-user process leading the PTY foreground.
- A forged `Stop` already granted that before this change. No new principal gains wakes.
- Owner by OSC 7501: any foreground program can print the query, including a remote host over ssh.
- Before this change, the query plus two status reports reached the same owner. Capability is unchanged.
- Requeue loops: only owner changes inside the target's own PTY release notes.
- A sender cannot trigger them; bodies are sanitized before the paste. Impact stays within the target session.
- Agent pair loops: no message cap by user decision. The kill-switch still stops all delivery.
- Caller identity is still a claimed environment value. Pre-existing, same OS user, outside this diff.

### Verdict

FAIL — The SQL, transaction and participant gate hold. The new thread summarizer sends cross-session bodies to an unrestricted headless agent.
Its uncapped output returns to the sender through `list_threads`. Restrict the summarizer and cap the summary.
Keep task 8.6 blocking for dialog pastes.

## Adversarial re-review

---
type: review
feature: cross-session-thread-lifecycle
reviewer: adversarial
reviewed_at: 2026-12-03T19:30:00-03:00
verdict: FAIL
---

> Scope: `git diff d41ddbe3..HEAD` (review-fix group). Contract: design D8 "Clear (revised …)", Revision 1, spec deltas, evidence group 7. Filtered `cargo test --lib` run: 38 passed.

### Diff scope

- Files changed: 25 · LOC: +1140 / -165

### Earlier findings

- Adversarial 1 (relay dropped by dedup): FIXED. `src-tauri/src/db/cross_session.rs:536`, `src-tauri/src/mcp/messaging.rs:405`.
  - Only `store_relayed_message` passes `dedup: false`; normal sends keep dedup (`cross_session.rs:444`).
  - A retried relay reuses the undelivered message (`messaging.rs:388`). Covered by `messaging_relay_review_tests.rs`.
- Adversarial 2 (handled message requeued on normal exit): FIXED. `src-tauri/src/agents/state.rs:476-530`, `src-tauri/src/mcp/delivery.rs:451`, `src-tauri/src/mcp/messaging.rs:635`.
  - Claude counts turns on hooks (`hooks/server.rs:1482`, `:1498`); Codex on root status (`pty.rs:640-643`).
  - The other stream's ends are ignored. Owner change resets the counter inside `release_notes` (`state.rs:233`).
  - A wake can only be decided for a `Group` owner (`delivery.rs:240-243`), so no wake note lands under the no-owner key.
- Adversarial 3 (agent-spawned-worktrees without a delta): FIXED. Delta present; `src-tauri/src/mcp/mod.rs:334`, `src/stores/worktreeGate.ts:97`.
- Adversarial 4 (stale tool descriptions): FIXED. `src-tauri/src/mcp/mod.rs:267`, `src-tauri/src/mcp/mod.rs:292`.
- Adversarial 5 (no assertion that a poll runs): FIXED. `src-tauri/src/mcp/messaging_poll_scheduled_tests.rs` checks the polling set, kill-switch both ways.
- Adversarial nit (two names for the owner): ACCEPTED. Design D6 records the `TurnOwner` to agent owner mapping.
- Adversarial nit (dead helpers, stale docs): FIXED. `cross_session.rs`, `config.rs:309`, `messaging.rs:416`, `router.rs:2`.
- Adversarial nit (workspaces loaded per message): FIXED. `src-tauri/src/mcp/summary/thread.rs:199`; one env per run (`delivery.rs:197`).
- Adversarial nit (requeue reused the consumed event): FIXED for the event. All requeue paths emit `crossmsg:requeued`.
  - Emitters: `pty.rs:1595`, `delivery.rs:503`, `messaging.rs:643`. Listener: `src/stores/crossSession.ts:197`.
  - The second half, a drain after a live requeue, is NOT FIXED (Nit below).
- Adversarial nit (uncapped summary): FIXED. `thread.rs:142` cuts at 280 chars on char boundaries; `mod.rs:292` says advisory.
- Security 1 (summarizer with default tools): FIXED for Claude, NOT FIXED for Codex. See Pass 2.
  - Claude: `--tools ""` then `--strict-mcp-config`, prompt last (`agent_cli.rs:80-100`). The local CLI lists all three flags.
  - Temp dir removal runs on every exit path, timeout included, through `RemoveDirOnDrop`.
- Security 2 (dialogs without the first-turn rule): OPEN, tracked. Task 8.6 is now blocking; no code change was due.
- Security nit (forged lines): FIXED. `thread.rs:45` flattens `\r` and `\n`.
- Security nit (no advisory label): FIXED. `mod.rs:292`.

### Pass 1 — Bugs

- [Nit] `src-tauri/src/mcp/delivery.rs:451` with `src-tauri/src/mcp/messaging.rs:38` — `clear_after` assumes the next turn is the wake's own.
  - After a submit, root Working plus hook idle counts as not busy until `UserPromptSubmit` lands.
  - A second wake in that window gets the same `clear_after`. Its queued prompt may run one turn later.
  - The earlier turn's `Stop` then clears it. An exit during that later turn loses the message.
  - Narrow window, but it is the loss direction. The proptest oracle reuses the same rule (`cross_session_turn_clear_tests.rs:353`, `:408`).
  - → Keep the session busy from a wake's submit until that owner's next `begin_turn`, with a timeout.
- [Nit] `src-tauri/src/pty.rs:1575` — A requeue in a live, idle session still schedules no drain.
  - Example: the user relaunches the agent. `SessionStart` releases the notes, then nothing wakes it.
  - → Call `schedule_ready_drain_for_app` after a live requeue.

### Pass 2 — Security

- [Important] (needs_validation) `src-tauri/src/mcp/summary/agent_cli.rs:89` — The Codex summarizer is still unrestricted.
  - `--sandbox read-only` is already the `codex exec` default. Shell reads of any absolute path still work.
  - MCP servers from the user's Codex config still load. The empty cwd does not stop absolute paths.
  - Codex is unfrozen, and a Codex default agent selects this path (`thread.rs:238`).
  - 280 chars still fit a token. The answer reaches every participant through `list_threads`.
  - → Refuse agent-CLI thread summaries for Codex until a no-tools mode is verified. Or disable shell and MCP through config overrides.
- [Nit] `src-tauri/src/mcp/summary/agent_cli.rs:75` — Isolation keys on the binary file name.
  - A custom `agent_command` (`summary/mod.rs:122-127`) named other than `claude` runs with default tools.
  - → Apply the Claude flags to the override path, or document that the override is unisolated.
- [Nit] `src-tauri/src/mcp/summary/thread.rs:45` — `U+2028`, `U+2029` and `U+0085` pass unflattened. A model may read them as line breaks.
  - → Split on every Unicode line break, or wrap each body in delimiters.

### Pass 3 — Compliance (vs specs/**, design.md, implementation.md, project CLAUDE.md conventions)

- [Important] `openspec/changes/cross-session-thread-lifecycle/tasks.md:38` — Task 5.5 flipped to `[x]` but describes removed code.
  - It names `mark_turn_start`, the "pre-turn-start" clear rule and `crossmsg:agent-consumed` for requeues.
  - None of these exist after 7.4 and 7.6. The config rule wants `[x]` checked against the code.
  - → Reword 5.5 to the shipped behavior, or mark it superseded by 7.4 and 7.6.
- Tasks 7.2 to 7.7: `[x]` matches the code, except Codex in 7.7 (see Pass 2).
- Acceptance criteria:
  - [x] "A note clears when the turn that processed it ends", three scenarios — `db/cross_session_turn_clear_tests.rs`
  - [x] "A body the session already consumed is relayed again" — `mcp/messaging_relay_review_tests.rs`
  - [x] "A queued send schedules the poll" — `mcp/messaging_poll_scheduled_tests.rs`
  - [x] Summarizer argument list, empty cwd, flattened input — `mcp/summary/isolation_tests.rs`

### Harness entropy check

- Speculative abstractions: no. `SessionDelivery::current_turn` defaults to 0 for locked fakes, accepted.
- WHAT-comments: no. New deps: no.
- Accepted deviation: `spawn_plan` creates the temp dir while planning, so isolation tests leave empty dirs.

### Verdict

FAIL — The five earlier Important items are fixed and tested. The revised clear rule holds for each named case.
Two items remain. The Codex summarizer can still read local files and load MCP servers.
Task 5.5 is checked but describes removed code. The wake race and the live-requeue drain are narrow follow-ups.
