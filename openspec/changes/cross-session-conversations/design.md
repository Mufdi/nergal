## Context

`CrossSessionPanel.tsx` renders `crossSessionThreadsAtom` (one row per thread) and the messages of one thread. Threads close after 1 hour without messages and a new send between the same pair reopens the latest one (FRI-658), but older closed threads of the pair stay as separate rows. Colors come from `hueFor(id)`, a 6-color hash that can repeat between two live sessions. Liveness lives in the backend (`AgentRuntimeState::live_session_ids`, `src-tauri/src/agents/state.rs:866`).

## Goals / Non-Goals

**Goals:** one row per conversation; a useful row (liveness, last activity, summary line); a detail that reads as one conversation and opens at the bottom; distinct colors for live sessions shared with the sidebar (FRI-676); `G` to jump.

**Non-Goals:** sidebar icons, blinking and "clear conversations" (FRI-676); any schema change or data migration; changing when the panel auto-opens (FRI-676).

## Decisions

### D1. Conversations are computed in the backend

A new command `cross_session_conversations` groups threads by sorted participant set and returns, per conversation: `key` (sorted participants joined by `|`), `participants`, `thread_ids`, `status`, `last_message_at`, `last_message_preview` (120 chars by `chars()`, newlines collapsed), `last_from`, `summary` (newest non-empty thread summary) `unread` (any unseen message) and `unread_by` (unseen messages per receiving session, keyed by `to_session`, so a sender never sees its own message as unread; FRI-676 shows it per icon). Liveness is NOT in this payload: one source, `liveSessionIdsAtom`, feeds rows and colors.

- Alternative: group in the frontend from `cross_session_list_threads`. Rejected: the last message and preview need a per-thread message read; doing it in the frontend means N IPC calls per refresh.

### D2. Detail loads every thread of the conversation in one call

`cross_session_conversation_messages(participants)` resolves the threads from the key at call time (never from a cached id list) and returns `[{ thread, messages }]`, threads ordered by their last message. A request token drops superseded fetches. `cross_session_mark_conversation_seen(participants)` marks all its threads seen. The per-session open map stores the conversation key; after each list load, keys no longer listed are dropped (covers deleted threads, FRI-659, and a thread whose participant set grew). `crossmsg:new` gains `participants` so the key is exact.

### D3. One color assignment for the app

`src/stores/sessionColors.ts` derives `sessionColorMapAtom` from `workspacesAtom` order and `liveSessionIdsAtom`, fed by `cross_session_live_sessions`. The backend emits `session:liveness` after every mutation of `live_ptys` through one helper called (after the `session_ptys` lock is released) at the five transitions: reserve (`src-tauri/src/pty.rs:1540-1551`), rollback (`:1569`), aborted spawn (`:1822`), agent EOF (`on_agent_pty_eof` → `mark_dead_if_notes`, `:1436,1675`) and kill (`kill_session_pty_inner`, `:2628`); the frontend refetches on it. Hook `session:start/end` events are not used: they come from the agent, not the terminal. Palette: 8 literal Tailwind classes (text, bg, tinted bubble bg) so Tailwind keeps them. Non-live: muted.

- Alternative: keep the hash. Rejected: the user asked for no repeats among live sessions.

### D4. Scroll anchoring

The detail scrolls to the bottom when it opens and after new messages only if it was within 8 px of the bottom (one ↑ press scrolls 48 px, so reading history is not interrupted).

### D5. `G` target

The other participant; with several, the author of the newest message among the others. It uses the sidebar's open path (`useOpenSession` / `resolveSessionOpen`, `src/components/layout/useSidebarController.ts:43`), so a completed session opens its transcript and an idle one resumes; a non-hook action is extracted if the panel cannot use the hook. Guards per `docs/patterns.md` §8: no modifiers (Shift included), not in fields, inside the panel zone, not when `defaultPrevented` or a leader chord is pending (`leader g` exists). Matches `KeyG` or `e.key === "g"`.

```mermaid
flowchart LR
  R[refresh on crossmsg:* / session:liveness] --> C[cross_session_conversations]
  R --> L[cross_session_live_sessions]
  C --> P[panel list rows]
  L --> K[sessionColorMapAtom]
  K --> P
  K --> S[sidebar FRI-676]
  P -- Enter --> D[cross_session_conversation_messages]
```

## Risks / Trade-offs

- [Liveness goes stale between refreshes] → `session:liveness` fires at every `live_ptys` transition; a missed emit lasts until the next crossmsg or liveness event.
- [Large conversations] → Messages are small text; one call per open. Accepted.
- [The FRI-659 change modifies the panel requirement of the same spec] → This change modifies a different requirement ("Each session keeps its own open thread") and adds the rest, so both archive cleanly in either order.

### D6. Thread atom stays

`crossSessionThreadsAtom` and its loader stay: `crossSessionActiveParticipantsAtom` (`src/stores/crossSession.ts:50-56`) and the sidebar (`SessionRow.tsx:130`) read it until FRI-676 moves the sidebar to conversations.

### D7. `crossmsg:new` payload from both emitters

Both emitters add `participants`: the send path in `src-tauri/src/mcp/messaging.rs` and the relay in `src-tauri/src/mcp/worktree_sessions.rs:858`. `CrossSessionSend` does not return participants, so each emitter reads the thread after the commit.

### D8. Scroll on key change, list cursor by key

A change of the open conversation key (session switch without remount) forces a scroll to the bottom; the stick-to-bottom rule applies only to new messages within the same key. The list cursor is restored by conversation key (`data-conversation-key`), replacing `lastThreadRef`/`data-thread-id`.

### D9. `G` edge cases

Target: the newest author among the other participants; when only the active session wrote, the first other participant in sorted order. A participant missing from `workspacesAtom` makes `G` a no-op. A completed target opens its transcript tab (the sidebar behavior) instead of becoming the active session. `cross_session_mark_conversation_seen` emits `crossmsg:human-seen` like `cross_session_mark_seen`.

### D10. Sticky color slots (review)

Slots are sticky: a live session keeps its slot; a newly live session takes the lowest free slot; dying frees the slot. Pure order-based slots recolored every later session when an earlier one changed state, which repainted old bubbles and would make the sidebar icons flicker (FRI-676). The slot map is derived state kept in the store (`assignSessionColors(prevSlots, orderedIds, live)` returns the next slot map).

### D11. Seen marking only when something changes (review)

`mark_conversation_seen` runs one transaction and returns only the threads whose rows changed; the command emits `crossmsg:human-seen` once with those ids and nothing when none changed. The panel calls it only when the open conversation has unread messages for the active session. Without this, the emit → refresh → new `threads` identity → mark-seen cycle looped.

## Revision 1: walk feedback (2026-12-09)

- Rows list every participant, the active session last, with one liveness dot each. The user found a 3-session conversation shown with 2 names and 2 dots, because the label dropped the active session.
- `G` in a group opens a picker instead of guessing the newest author: the user could not tell where `G` would go. The picker reuses the Clear chats dialog component (`↑/↓`, `Enter`, `Esc`).
- Each message shows its local clock time (`HH:MM`) in the footer. The list keeps the relative time with the absolute time in its tooltip.
- The old-plus-new thread case of the walk no longer happens (one thread per pair now); grouping stays for existing data.
