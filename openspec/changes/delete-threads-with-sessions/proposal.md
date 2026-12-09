Linear: FRI-659

## Why

When a session or its worktree is deleted, its cross-session threads stay in `nergal.db`. The other session keeps a chat icon for a conversation whose counterpart no longer exists. The history has no other use: each message already lives in the transcripts of both sessions.

## What Changes

- Deleting a session deletes every thread it takes part in, with all their messages. The thread disappears for every participant.
- Deleting a workspace deletes the threads of every session it removes, including sessions removed by the database cascade.
- At startup, Nergal deletes the orphan threads that already exist: threads with a participant that is no longer a session in the database. This removes old history and cannot be undone (approved by the user on 2026-12-09).
- After a deletion, the backend emits `crossmsg:threads-deleted`. The UI reloads its thread list, so the chat icon disappears without a restart.
- Nothing is archived (user decision of 2026-12-03).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `cross-session-messaging`: new requirement that threads are deleted with their sessions, plus the startup sweep of orphan threads.
- `cross-session-history-ui`: the history panel and the session row reload after the `crossmsg:threads-deleted` event.

## Impact

- `src-tauri/src/db/sessions.rs`, `src-tauri/src/db/workspaces.rs`, `src-tauri/src/db/cross_session.rs`: thread deletion in the same transaction as the session or workspace deletion, and the orphan sweep.
- `src-tauri/src/lib.rs` (startup): runs the sweep once after the database opens.
- `src-tauri/src/commands/workspaces_sessions.rs`: emits `crossmsg:threads-deleted` after a deletion that removed threads.
- `src/stores/crossSession.ts`: listens to the new event and drops open-thread entries that point to deleted threads.
- No schema change and no migration.
