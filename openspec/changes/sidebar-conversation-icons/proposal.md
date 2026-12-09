Linear: FRI-676 (part of FRI-657)

## Why

A new cross-session message opens the right panel by itself and pulls the user's attention away from the terminal. The session row shows one generic chat icon, so the user cannot tell how many conversations a session has or with whom. There is no way to clear a session's conversations by hand.

## What Changes

- A new message no longer opens the panel. Instead, the conversation icons of both sessions blink in the sidebar for 4 seconds.
- A session row shows one small icon per conversation, colored with the other session's color (shared assignment from FRI-675). The unread count stays on the icon of the conversation that has unseen messages. With more than 3 conversations the row shows 3 icons and `+N`.
- A new bare key `X` on a selected session row clears its conversations. With one conversation the confirmation is a simple yes/no. With several, the dialog lists them and offers "All" or one conversation. Clearing deletes the threads for both sessions (backend `delete_cross_session_thread`, FRI-659 event).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `cross-session-history-ui`: the SessionRow unread badge becomes per-conversation icons; new requirements for blinking instead of auto-open, and for clearing conversations.

## Impact

- `src/components/session/SessionRow.tsx`: conversation icons.
- `src/stores/crossSession.ts`: `crossmsg:new` no longer sets the panel view; it starts the blink for both participants.
- `src/components/layout/Sidebar.tsx` (and its controller): the `X` key, the confirmation, the hint in `src/lib/sidebarHints.ts`.
- `src-tauri/src/mcp/messaging.rs`: a command `cross_session_delete_threads(thread_ids)` that deletes and emits `crossmsg:threads-deleted`.
- `docs/shortcuts.md`: the new sidebar key.
- Depends on FRI-675 (`cross-session-conversations`): conversation rows and `sessionColorMapAtom`.
