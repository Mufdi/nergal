## Verified codebase facts (do not re-assume)

- Thread list/messages commands: `src-tauri/src/mcp/messaging.rs:819` (`cross_session_list_threads`), `:830` (`cross_session_thread_messages`), unread counts `:859`. Registered in `src-tauri/src/lib.rs` invoke handler (grep `cross_session_list_threads`).
- DB: `cross_session_all_threads` (`src-tauri/src/db/cross_session.rs:274`), `cross_session_messages_for_thread` (`:289`); a send with an explicit `thread_id` can reopen an old thread (`:520-590`); a thread's participant set can grow (`:621-626`).
- `crossmsg:new` payload has only `thread_id/from/to` (`src-tauri/src/mcp/messaging.rs:536`).
- `live_ptys` transitions (none emits today): reserve `reserve_session_pty` (`src-tauri/src/pty.rs:1540-1551`, holds the `session_ptys` lock and has no `AppHandle`), rollback (`:1569`), aborted spawn (`:1822`), agent EOF `on_agent_pty_eof` → `mark_dead_if_notes` (`:1436,1675`), kill `kill_session_pty_inner` (`:2628`).
- Second `crossmsg:new` emitter: `src-tauri/src/mcp/worktree_sessions.rs:858`; `CrossSessionSend` (`src-tauri/src/db/cross_session.rs:384`) has no participants.
- `crossSessionActiveParticipantsAtom` (`src/stores/crossSession.ts:50-56`) feeds `SessionRow.tsx:130`; list cursor restore uses `lastThreadRef` + `data-thread-id` (`CrossSessionPanel.tsx:115-121`).
- `useOpenSession` opens a transcript tab for a completed session and returns (`src/components/layout/useSidebarController.ts:56-59`).
- Sidebar open path: `useOpenSession` (`src/components/layout/useSidebarController.ts:43`) → `resolveSessionOpen` (`src/lib/collapsedSidebar`).
- Verb guard contract: `docs/patterns.md` §8 (`:445-460`); `leader g` is taken (`src/stores/shortcuts.ts:562`).
- Existing suites assuming thread ids in the open map: `src/stores/crossSessionThreadScope*.test.ts`, `crossSessionThreadSwitch*.test.ts`, `crossSessionThreadsDeleted.test.ts`, `crossSessionThreadsDeletedReview.test.ts` (locked by earlier changes; the test-writer updates them for the key contract). Thread fields: `src/stores/crossSession.ts:12-24` (`summary`, `opened_at`, `status`, `participants`).
- Liveness: `AgentRuntimeState::live_session_ids()` (`src-tauri/src/agents/state.rs:866`).
- Panel: `src/components/crosssession/CrossSessionPanel.tsx` (338 lines): `hueFor` at `:37`, bubbles at `:229-250`, list rows `ThreadRow` at `:289`, key handler `:133-191` (uses `e.key`, WebKitGTK note at `:128-132`).
- Store: `src/stores/crossSession.ts`: `crossSessionThreadsAtom` `:41`, `crossSessionActiveParticipantsAtom` `:50`, per-session open map `crossSessionActiveThreadMapAtom` `:58`, `setupCrossSessionListeners` (refresh list). FRI-659 (commit `1efa5b44`) added the `crossmsg:threads-deleted` handler and a request token in `loadCrossSessionThreads`.
- Session order: `workspacesAtom` (`src/stores/workspace.ts:90`), each workspace's `sessions` in sidebar order.
- Session switching from the sidebar: grep the sidebar's Enter/click handler on a session row (`src/components/layout/Sidebar.tsx`, `openSessionAction` in `src/stores/sessionPlacement.ts:9` with `placement: "focused"`).
- Hints: `HintBar`/`Hint` (`src/components/ui/hint-bar.tsx`); `PanelHintFooter` (`src/components/ui/PanelHintFooter.tsx`, FRI-673).

## Plan (execution order)

1. DB: `cross_session_last_messages() -> HashMap<thread_id, CrossSessionMessage>` (one query, newest message per thread); unseen flag per thread.
2. `messaging.rs`: pure `group_conversations(threads, last_messages) -> Vec<Conversation>`; commands `cross_session_conversations`, `cross_session_conversation_messages(participants)`, `cross_session_mark_conversation_seen(participants)`, `cross_session_live_sessions`; `crossmsg:new` payload gains `participants` in both emitters (messaging.rs and worktree_sessions.rs:858, reading the thread after commit); `cross_session_mark_conversation_seen` emits `crossmsg:human-seen`; register commands.
2b. `pty.rs`: one `emit_liveness(app)` helper called after the lock is released at all five `live_ptys` transitions. `mark_live`/`mark_dead`/`mark_dead_if`/`forget_session` return a bool (live set changed); `mark_dead_if_notes` returns `Option<Vec<String>>` (`None` = the pty did not own the entry), which is how the EOF path decides to emit. `delete_session`, `cleanup_merged_session` and `delete_workspace` emit once after their loops when any `forget_session` returned true.
2c. Seen marking: `mark_conversation_seen` runs one transaction (`mark_cross_session_threads_seen`) and returns only the thread ids whose rows changed; the command emits `crossmsg:human-seen` once with `{ thread_ids }`, nothing when empty. The send path builds the payload with `crossmsg_new_payload_or_fallback` so a failed post-commit thread read never fails the send. `group_conversations` breaks a tie on equal last-message time toward the later-created thread.
3. Frontend store: keep `crossSessionThreadsAtom` and its loader (D6); add `crossSessionConversationsAtom`, `liveSessionIdsAtom`, loaders and message fetch with request tokens; refresh on the existing crossmsg events and on `session:liveness`; the open map stores conversation keys; after each list load drop absent keys; the FRI-659 handler keeps clearing the messages view when the open conversation's key disappears.
4. `src/stores/sessionColors.ts`: palette + pure `assignSessionColors(prevSlots, orderedIds, live) -> { slots, colors }` (sticky slots, D10); writing `liveSessionIdsAtom` persists the slot map; `sessionColorMapAtom` derives colors. Palette documented in `docs/design.md` §1.2.
5. Panel rewrite: conversation rows (unread dot, liveness dots), detail with separators (threads by last message), 8 px bottom anchoring plus a forced bottom scroll on key change, list cursor restored by `data-conversation-key`, bubbles, `G` with the §8 guards through the sidebar open path, mark-conversation-seen only when `shouldMarkSeen(conversation, activeSessionId)` (D11), the `crossmsg:human-seen` listener ignores an empty `thread_ids`, rows are buttons with `role="img"` liveness/unread dots, the `G` hint shows only when `goToHintVisible(target)`, footer hints with `PanelHintFooter`.

## Edge cases

- A conversation with 3+ participants: one row; `G` picks the newest other author.
- The active session is not a participant: show all names; `G` picks the newest author.
- A conversation whose only thread was deleted (FRI-659 event): it disappears on refresh; an open detail returns to the list.
