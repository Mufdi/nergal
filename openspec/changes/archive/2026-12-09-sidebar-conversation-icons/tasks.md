## 1. Backend

- [x] 1.1 Test (Red): Rust tests for the clear core: resolves threads from participant sets at delete time (a thread created after the UI rendered is also deleted), deletes them and their messages atomically, returns ids; an unknown set deletes nothing and emits nothing; a non-empty result emits one `crossmsg:threads-deleted` (recording fake delivery, as in `threads_deleted_emit_tests.rs`).
- [x] 1.2 Add the Tauri command (not an MCP tool) and register it.

## 2. Blink instead of auto-open

- [x] 2.1 Test (Red): vitest: `crossmsg:new` does not change `activePanelViewAtom` nor bump `expandRightPanelAtom`; it sets the blink for the conversation key with a 4 s expiry; a second message at +3 s keeps it until +7 s (old timer cleared); teardown clears timers (fake timers) — scenario "Message arrives with the panel closed".
- [x] 2.2 Implement the store changes.

## 3. Row icons

- [x] 3.1 Test (Red): vitest for the pure `rowConversationIcons(sessionId, conversations, colors, blinking)`: scenarios "One icon per conversation", "More than three conversations collapse" (order: blinking, unread, last message), count = `unread_by[sessionId]` (sender sees 0), neutral color for a non-live peer, 3+ participants use the newest other author's color, closed conversation dimmed; after a threads-deleted reload the peer row no longer lists the conversation.
- [x] 3.2 Render the icons in `SessionRow.tsx` (tooltips with the other session's name and unread count; reduced-motion safe blink).

## 4. Clear conversations

- [x] 4.1 Test (Red): vitest for the pure `clearChatsPlan(sessionId, conversations)` (none → no dialog, one → simple confirm with HTML-escaped name and the pending-delivery note when any message waits for an agent, several → list + All) and the pure key guard `isClearChatsKey(e, ctx)`: KeyX or key x; rejects modifiers, repeat, fields, defaultPrevented, leader pending, open dialog, focus zone ≠ sidebar, hovered-only row (scenarios "A hovered row with another zone focused is ignored", "The leader chord wins"); `sidebarRowHints()` includes `x` "clear chats".
- [x] 4.2 Implement the `X` handler, the confirm and the multi-choice dialog in the sidebar; update `src/lib/sidebarHints.ts` and `docs/patterns.md` §1/§8.

## 5. Walk revision (2026-12-09)

- [x] 5.1 Test (Red): vitest: the blink expiry is 10 s and a second message at +8 s keeps it until +18 s (fake timers); a pure `rowGlowColor(sessionId, conversations, colors, blinking)` returns the icon color of the newest blinking conversation of that row and `null` when none blinks.
- [x] 5.2 Blink 10 s; the row glows with that color during the blink (static highlight under reduced motion).
- [x] 5.3 Screenshot check: Clear chats dialog — short title "Clear chats" that does not touch the close button, a width that fits two session names, no focus ring around the whole list, one color dot per other participant in each option, "All conversations" separated and destructive.

## 6. Verification

- [x] 6.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && cargo fmt --check`
- [x] 6.2 `npx tsc --noEmit && pnpm test`
- [x] 6.3 The /work gates script: `work-gates.sh main sidebar-conversation-icons`
- [x] 6.4 Manual (walk): a new message keeps the panel closed and blinks the icons and makes the rows of both sessions glow for about 10 s.
- [x] 6.5 Manual (walk): a session with two conversations shows two icons in the other sessions' colors; `X` on it offers both plus "All"; deleting one removes it for both sessions.
