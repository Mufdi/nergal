## Verified codebase facts (do not re-assume)

- Row badge: `src/components/session/SessionRow.tsx:129-130` (`crossUnread`, `inCrossThread`) and `:190-210` (`MessagesSquare` badge, tooltip copy).
- Auto-open: `src/stores/crossSession.ts` `crossmsg:new` listener (~`:170-195`) sets `activePanelViewAtom` and `expandRightPanelAtom`.
- Sidebar row keys: `src/components/layout/Sidebar.tsx:130-155` (hovered or `data-nav-selected` row, `d` delete / `r` rename via `aria-label` buttons); hints `src/lib/sidebarHints.ts:16-24`.
- FRI-659 helpers to reuse: `Database::delete_threads_by_id(tx, ids)` (`src-tauri/src/db/cross_session.rs:203`), `emit_threads_deleted` (`src-tauri/src/commands/workspaces_sessions.rs:228`); the UI handles `crossmsg:threads-deleted` in `src/stores/crossSession.ts`.
- Collisions: `leader x` opens the Cross-session panel (`src/stores/shortcuts.ts:657`); PlanPanel/SpecPanel bind bare `KeyX` (`src/components/plan/PlanPanel.tsx:236,263`); the leader dispatcher is window-capture with `stopPropagation` only (`src/hooks/useKeyboardShortcuts.ts:126-130,405`).
- Sidebar row-key handler falls back to the hovered row and has no dialog guard (`src/components/layout/Sidebar.tsx:122-141`).
- `confirm()` renders its body as HTML (`src/lib/confirm.ts:8-11`); `escapeHtml` exists (grep).
- Reduced motion block: `src/styles/globals.css:885`.
- Per-conversation unread: FRI-675 `unread_by` (per receiving session).
- FRI-675 provides `crossSessionConversationsAtom` (key, participants, thread_ids, unread) and `sessionColorMapAtom` (`src/stores/sessionColors.ts`). Build this change after FRI-675 lands.

## Plan

1. Backend `cross_session_clear_conversations(conversations)` (Tauri command only) in `src-tauri/src/mcp/messaging.rs`: resolve threads per participant set inside one transaction, `delete_threads_by_id`, `emit_threads_deleted`; register in `lib.rs`.
2. Store: remove the panel auto-open from `crossmsg:new`; add `crossSessionBlinkAtom` + timer; selector `conversationsForSession(sessionId)`.
3. `SessionRow`: replace the single badge with per-conversation icons (≤3 + `+N`), color from `sessionColorMapAtom`, unread count, blink class.
4. Sidebar: `X` handler (selected row only, sidebar zone, all guards); escaped one-conversation confirm with the pending-delivery note; multi-conversation shared Dialog with picker nav and focus return; hint `x` "clear chats"; `docs/patterns.md` §1/§8.

## Implemented (build + review fixes, 2026-12-09)

- Backend: `clear_conversations` / `clear_conversations_and_emit` / `conversations_with_pending` and the Tauri command `cross_session_clear_conversations` in `src-tauri/src/mcp/messaging.rs`; `Database::delete_threads_of_conversations` and `cross_session_pending_thread_ids` in `src-tauri/src/db/cross_session.rs`; command registered in `src-tauri/src/lib.rs`. `clear_conversations` returns early on empty input and the command releases the DB guard before emitting.
- `Conversation.pending_delivery` is filled by `conversations_with_pending` (`group_conversations` keeps its signature and leaves it `false`); the frontend reads it for the confirm note.
- Pure logic in `src/lib/sidebarConversations.ts`: `rowConversationIcons` (stable order: unread, then last message; `overflowBlinking`), `blinkingKeys`, `clearChatsPlan` (option `id`, `destructive`, disambiguated labels, `toast` on none), `isClearChatsKey` (`targetInMenu`), scoped `SIDEBAR_SELECTED_SESSION_SELECTOR`.
- Store: `crossSessionBlinkAtom` + one timer per key in `src/stores/crossSession.ts`; teardown clears timers and resets the atom. `sessionNameMapAtom` in `src/stores/workspace.ts`.
- UI: `src/components/session/SessionRow.tsx` icons, `src/components/session/ClearChatsDialog.tsx` (`aria-activedescendant`), `X` handler in `src/components/layout/Sidebar.tsx`.
