## Context

`send_to_session` refuses an inactive target with `inactive_target`, and the agent then calls `request_session_resume`. After the human approves in the gate, Nergal revives the session in its PTY in "continue" mode and queues the relayed text as a launch prompt. This works for Claude Code. For Codex it fails twice:

1. Nergal never stores the Codex thread id. `continue` then becomes `codex resume --last`, which opens the newest thread of the cwd, not necessarily the target. The codex-adapter spec already asks to persist the id; only the Claude Code path writes `agent_internal_session_id` today.
2. `codex resume` takes no launch prompt in Nergal's adapter, so the relayed text is dropped without a trace.

Codex facts (openai/codex `rust-v0.172.0`):
- A fresh thread defers its rollout file. The file and its `session_meta` line are written when the first user turn starts (`rollout/src/recorder.rs` `deferred_creation`, `core/src/session/mod.rs` `ensure_rollout_materialized` after the user message).
- `session_meta.payload` carries `id` (the thread id, the argument of `codex resume`), `session_id` (the root thread), `parent_thread_id` (set for subagents), `cwd`, and `timestamp` (thread creation, UTC, `YYYY-MM-DDTHH:MM:SS.mmmZ`) (`protocol/src/protocol.rs` `SessionMeta`).
- The file name is `rollout-<local timestamp>-<thread id>[_<rollout id>].jsonl` (`rollout/src/rollout_file_name.rs`).
- In a probe outside Nergal, Codex 0.172 ran no hooks at all, and untrusted hooks are dropped silently (FRI-632). Hooks are not a reliable id source.

User decisions (settled, 2026-11-30/12-01): design A below; no `codex queue --resume`; the thread id comes from the rollout `session_meta`; no `--last` fallback for a message-triggered revive; realistic use only. The FRI-632 invariant holds: text is never pasted into a session that has not completed a turn.

## Goals / Non-Goals

**Goals:** a message to an inactive Codex session revives the right thread and arrives once, from the right sender, after the revived session completes a turn; every Codex session gets its thread id stored; a revive that cannot be correct is refused with a clear reason.

**Non-Goals:** waking a revived session before its first turn; `codex queue`; Codex sessions that switch to another thread inside the TUI (FRI-636); exact binding off Linux when two fresh Codex sessions share one cwd (accepted risk); Pi and OpenCode resume.

## Decisions

### D1. Revive in Nergal's PTY, deliver through the normal wake (design A)

On approval Nergal launches `codex resume <thread-id>` in the session's PTY, like a manual reopen. The relayed message becomes a normal pending cross-session message from the requesting session. The FRI-632 wake delivers it after the revived session completes its first turn: the revived PTY has no turn owner, so `send_to_session` queues and nothing is pasted before that turn.

```mermaid
sequenceDiagram
    participant R as Requesting agent
    participant N as Nergal
    participant H as Human gate
    participant S as Codex session S (PTY)
    R->>N: send_to_session(S)
    N-->>R: inactive_target, revivable
    R->>N: request_session_resume(S, message)
    N->>N: S is Codex: thread id stored? cross-session on?
    N-->>R: pending (or not_revivable / cross_session_disabled)
    N->>H: worktree:request
    H->>N: approve (message maybe edited)
    N->>N: store message R->S in a new thread, no launch prompt
    N->>S: codex --no-daemon resume <thread-id>
    Note over S: user works; first turn completes (OSC 7501 working->done)
    N->>S: wake note "Relayed from session R ..." (once)
```

- Alternative B, `codex queue --thread <id> --resume`: rejected (settled). It is headless, needs the shared daemon that FRI-632 turned off (`--no-daemon` is refused by `codex queue`), runs the text as a turn the user never sees, and carries no Nergal sender or thread.
- Alternative C, pass the text to `codex resume` as a launch prompt: rejected. It starts a turn before the user saw the revived session, and the message would bypass Nergal's thread, consume and reply bookkeeping.

### D2. Thread id source: the rollout `session_meta` the tail already reads

The Codex rollout tail resolves the session's rollout and reads its first line. The tail reports `payload.id` once, and Nergal persists it in `agent_internal_session_id`.

- Alternative: the `SessionStart` hook payload. Rejected: hooks may not run at all (probe outside Nergal; untrusted hooks are dropped).
- Alternative: the rollout file name. Rejected: the real name embeds a timestamp and an optional rollout id; the existing `extract_uuid_from_filename` returns `<timestamp>-<uuid>` for real names. `session_meta` is the documented record.
- Alternative: the rollout file the Codex process holds open (`/proc/<pid>/fd`). Exact, but Linux-only, and the tail has no handle on the session's process. FRI-636 uses that signal for switch detection.

### D3. Rollout selection by launch kind, tied to the session's process and PTY

The adapter records the launch kind at `spawn` (fresh, resume by id, `continue`/`resume_pick`) next to the spawn cwd and spawn time it already keeps. The tail selects:

- Fresh: a root-thread rollout (no `parent_thread_id`) with the spawn cwd and a `session_meta.timestamp` at or after spawn minus 5 s. Codex creates the thread at startup, so its timestamp sits right after the spawn even when the file appears minutes later. Older conversations in the same cwd fail the timestamp test.
- Resume by id `U`: the rollout whose `payload.id` is `U`. The cwd is not used, so another conversation in the same cwd cannot capture the tail.
- `continue` / `resume_pick`: the most recently modified root-thread rollout with the spawn cwd, modified after the spawn. Codex appends to the resumed file on the next turn.

On Linux, a fresh, `continue` or `resume_pick` candidate must also be open in a process of the session's agent PTY tree. Codex keeps its rollout open for appends once written (`rollout/src/recorder.rs` `JsonlWriter`). This rejects a `codex` the user starts in the same folder from another terminal, and another Nergal session in the same cwd. The adapter gets this through a small `SessionProbe` installed at bootstrap (`is_live(session)`, `held_files(session)`), built from the FRI-632 shell pid in `AgentRuntimeState` and `/proc/<pid>/fd` of the shell's descendants. Off Linux (frozen platforms) `held_files` returns `Unsupported`, and the timestamp rule with a closest-to-spawn tie-break decides alone. On Linux a failed read returns `Unavailable`, and the tail skips that attempt instead of dropping the filter.

Lifecycle: each `spawn` bumps a per-session launch generation. `start_event_pump` replaces a tail from an older generation, so a revive after a close gets a new tail with the new launch kind. The tail polls fast for 20 s (as today), then every 2 s, and stops when `SessionProbe::is_live` turns false. It filters by modification time before it opens a file and reads only the first line. The poll schedule is a parameter, so tests run it with short real intervals.

- Alternative: keep the 20 s window. Rejected: the rollout appears with the first turn, often later.
- Alternative: an upper bound on the timestamp (spawn + 60 s). Rejected: Codex's trust and sign-in screens can delay the thread start by minutes, and the bound still admits a second session started within it.
- Alternative: stop the tail from the PTY kill and EOF paths. Rejected: the kill path is synchronous and the EOF of an old PTY must not stop a newer launch's tail; the generation plus a liveness check covers both.
- Alternative: a recursive `notify` watch on the sessions tree. Rejected for now: more moving parts than a 2 s poll for a few sessions.

### D4. Persist through the adapter event sink

The tail sends a new `HookEvent::AgentThreadId { session_id, thread_id }` on the adapter event sink. The existing consumer (`spawn_adapter_event_consumer`) handles it: it writes the id only when the row's agent is Codex, the id parses as a UUID, and no other session row stores it (a new DB lookup). The tail reports at most once per resolved rollout.

- Alternative: the `agent_internal_session_id()` adapter hook with the 6 s poller in `pty.rs`. Rejected: the id appears with the first turn, long after 6 s.
- Alternative: give the adapter a DB handle. Rejected: adapters are DB-free today, and the consumer already owns DB writes for adapter events.

### D5. No `--last` for an agent-requested Codex revive

`request_session_resume` refuses a Codex target without a stored thread id with `not_revivable`, enqueueing nothing. The approval re-checks it, so a request can never launch `--last`. `send_to_session` adds `revivable` to `inactive_target`, `false` for that case, with a hint that points to `create_worktree_session`. This also covers a request without a message: an agent cannot see which thread `--last` would open. A manual reopen keeps `--last`: the user sees what opens.

- Alternative: allow `--last` when only one Codex thread exists for the cwd. Rejected: Codex's own threads (outside Nergal) can share the cwd, and the check races with them.

### D6. Codex approval stores the message; the adapter says whether resume takes a prompt

A new adapter method `resume_traits()` returns `ResumeTraits { takes_launch_prompt, agent_revive_needs_stored_id }`, `{ true, false }` by default and `{ false, true }` for Codex. When `takes_launch_prompt` is `false`, the approval stores the relayed message instead of calling `queue_session_prompt`. A shared helper in `mcp/messaging.rs` builds the thread and the message with the same fields `send_to_session` uses for a new thread (originator and first participant = requester, target added, depth 1, budget from the cross-session config; the deadline is described below). The approval emits `crossmsg:new`. Storing happens before the gate resolves as approved; a failed write fails the approval and removes its own thread, so the frontend never launches a revive whose message was lost. The stored body is the human-edited text without the `[nergal] Relayed …` prefix, because the wake note adds its own label and sender.

Because only the cross-session wake delivers it (`drain_idle` returns early when cross-session is off), a Codex request with a message while cross-session messaging is off returns `cross_session_disabled` at request time, and the approval checks it again.

The relay thread is created with a long fallback deadline (7 days). When the message is consumed, by the wake or by `read_messages`, the deadline becomes `now + deadline_secs`. A user may run the first turn in the revived session hours later; the normal deadline set at approval would close the thread before the target could reply in it. The fallback still closes a relay thread whose target never runs a turn.

No backend step after storing the message can fail. The realistic failure is the frontend launch after the approval returns. Storing is idempotent instead: `store_relayed_message` reuses an undelivered message with the same sender, target and normalized body, so a retried approval does not deliver the message twice. A failure of the message insert itself deletes the thread it just created.

The approval runs the Codex checks (stored thread id, cross-session on) in one pure function before `resume_session`, which registers the agent and marks the target `running`. The same function stores the message and returns the launch text for agents that take one, so the approval logic is testable without Tauri state.

- Alternative: branch on `AgentId::codex()` inside `mcp/worktree_sessions.rs`. Rejected: the MCP layer keeps agent behaviour behind the adapter, as with capabilities.
- Alternative: keep the stashed launch prompt and inject it after the first turn. Rejected: a second delivery channel with its own timing, and the wake already exists.

### D7. Approval toast for Codex

The approval toast describes the relayed message as "queued as its next turn". For a Codex session it says the message arrives after the session's first completed turn, so the user knows that the revived session needs a turn first. The toast stays in English, like the rest of that toast.

## Risks / Trade-offs

- [Off Linux, two fresh Codex sessions in the same cwd may bind each other's thread] → the closest-timestamp rule and the one-session-per-id rule; macOS and Windows are frozen; accepted.
- [Codex drops its rollout file handle after a write error] → the Linux candidate is skipped while it is not held, and the tail retries on the next poll; Codex reopens the file on its next write.
- [The message waits until the user runs a turn in the revived session] → the user invariant; the toast says so, and the cross-session panel lists the pending message.
- [Codex changes the rollout format] → the id stays empty, and agent revives are refused with a reason instead of opening a wrong thread.
- [Polling cost] → one directory walk every 2 s only for a live Codex session whose rollout is not resolved yet; files filtered by modification time; first line only.
- [The target thread is loaded by another Codex process] → Codex opens it read-only and the message waits; switch warnings belong to FRI-636.
- [Sessions created before this change have no id] → a manual reopen runs `--last` once, and the tail stores the id after the next turn; until then agent revives are refused with a reason.

## Migration Plan

No schema change and no config migration. Deploy with the next build. Rollback is a revert; stored Codex ids stay valid for older builds, which already resolve `continue` to the stored id for non-Claude agents.

## Open Questions

- Confirm at the walk that a fresh Codex session writes its rollout with the first turn and that `session_meta.timestamp` matches the session start (source-read, not run).
- Confirm at the walk that the Codex process keeps the rollout open (`/proc/<codex pid>/fd` lists it after the first turn and while the session is idle). The Linux binding depends on it; if it does not hold, no Codex session stores an id and every agent revive is refused. The tail logs at debug level a candidate that matches cwd and timestamp but is not held.
