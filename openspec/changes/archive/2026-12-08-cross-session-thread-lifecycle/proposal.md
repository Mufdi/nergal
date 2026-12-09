Linear: FRI-658

## Why

Cross-session threads close at the wrong time and messages get stuck or lost. A thread closes 30 minutes after it was created, even in the middle of a conversation. All 349 threads in the user's database closed this way; none reached the 30-message cap. A message to a session that was resumed by hand waits until someone types in it. A message that reached a session that closed before its agent acted on it is marked consumed and is lost.

## What Changes

- **Inactivity deadline.** A thread closes after 1 hour without messages. Every recorded message moves the deadline to `now + deadline_secs`. The default `deadline_secs` goes from 1800 to 3600.
- **One thread per pair, reopened.** A `send_to_session` without a `thread_id` reuses the latest thread whose participants are exactly the sender and the target. If that thread is closed, it reopens. A new thread is created only when the pair has none. Threads with three or more participants keep working by `thread_id`. Old threads are not migrated.
- **Expiry at send time.** The send path closes an expired thread itself before it decides to reopen it. The 60-second sweeper stays for threads that nobody writes to.
- **No message cap.** **BREAKING** (behavior): `msg_budget` and the "budget exhausted" close are removed. The inactivity deadline is the only limit. The `msg_budget` column stays in the database and is no longer written.
- **Summary at close.** When a thread closes, the MCP summarizer writes a short summary of the thread. It reads the previous summary and only the messages after it. The summary is stored on the thread and returned by `list_threads`.
- **Delivery without a completed turn.** **BREAKING** (behavior): the requirement "No wake before the first completed turn" is removed. Nergal records the agent owner (the agent's process group leader) when the agent starts, not only when a turn ends. A wake lands when that owner is in the foreground, the terminal is in raw mode and the session is not busy.
- **Requeue on unprocessed delivery.** Each consumed message is noted under the agent owner that received it, and that owner's turn end clears the note. When the owner is gone (replaced, PTY ended, session ended, or its process died), its noted messages return to the queue and are delivered again.
- **Per-session open thread.** The Cross-session panel remembers the open thread of each session. Switching tabs no longer shows the thread opened in another session.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `cross-session-messaging`: requirement "Threads with per-message hop cap, dedup, and count/time budget" loses the message budget, gains the inactivity deadline, the pair reopen and the send-time expiry check. Requirement "No wake before the first completed turn" is removed. "A completed turn records its owner" becomes "The agent owner is recorded when the agent starts or completes a turn". "A wake pastes only into a ready agent" and "On Linux a wake is withheld while another process may hold the terminal" use that owner. New requirements: "A closed thread gets a summary" and "An unprocessed delivery is requeued when its agent is gone". `list_threads` returns the summary.
- `cross-session-history-ui`: new requirement "Each session keeps its own open thread".

## Impact

- `src-tauri/src/mcp/messaging.rs`: pair lookup and reopen, sliding deadline, send-time expiry, removal of the budget close and of the turn-owner gate at send time, summary trigger on close.
- `src-tauri/src/agents/state.rs`, `src-tauri/src/hooks/server.rs`, `src-tauri/src/pty.rs`, `src-tauri/src/mcp/delivery.rs`: the turn owner becomes the agent owner, also recorded at `SessionStart` and on the OSC query; per-owner consumption notes and requeue.
- `src-tauri/src/mcp/summary/`: a public entry point that summarizes thread text with its own instruction.
- `src-tauri/src/db/cross_session.rs` and migration `036`: summary columns, pair lookup, reopen, requeue queries.
- `src-tauri/src/config.rs`: `deadline_secs` default 3600, `msg_budget` removed.
- `src/stores/crossSession.ts`, `src/components/crosssession/CrossSessionPanel.tsx`: per-session open thread.
- Tests that encode the first-turn rule or the budget close change. No new dependency.
