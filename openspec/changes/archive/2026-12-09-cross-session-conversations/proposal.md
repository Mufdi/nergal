Linear: FRI-675 (part of FRI-657)

## Why

The cross-session panel lists raw threads. Two sessions that talk over several hours show up as several rows, because a thread closes after 1 hour without messages. Rows show the creation time, not the last activity, and give no hint of what was said or whether the other session is still running. Bubbles are faint, the conversation opens at the top instead of the newest message, and there is no key to jump to the other session.

## What Changes

- The list shows one row per conversation: all threads of the same set of sessions (usually a pair). The database is not migrated (user decision 2026-12-03).
- Each row shows the other session's name, whether it is live, the time of the last message, and a one-line summary: a preview of the last message while a thread is open, else the latest thread summary.
- The detail shows every thread of the conversation in order, with a separator between threads, and opens scrolled to the newest message.
- Bubbles get stronger backgrounds. A received bubble uses the sender's session color.
- Session colors come from one shared assignment: live sessions get palette colors in order, with no repeats while the palette lasts.
- `G` in the detail goes to the other session.
- Keyboard hints (Kbd) and tooltips follow the canonical panels.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `cross-session-history-ui`: "Each session keeps its own open thread" becomes per conversation (MODIFIED); new requirements for conversations, rows, the detail view, session colors and the `G` key. The panel requirement that FRI-659 modifies is left alone.

## Impact

- `src-tauri/src/mcp/messaging.rs`: new commands `cross_session_conversations` and `cross_session_conversation_messages`, plus `cross_session_live_sessions`; registered in `src-tauri/src/lib.rs`.
- `src-tauri/src/db/cross_session.rs`: a read query for the last message of each thread.
- `src/stores/crossSession.ts`: conversation atoms and loaders; `src/stores/sessionColors.ts` (new) for the shared color assignment.
- `src/components/crosssession/CrossSessionPanel.tsx`: list and detail rewrite.
- No schema change.
