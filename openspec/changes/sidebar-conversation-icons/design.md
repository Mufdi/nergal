## Context

`SessionRow.tsx:190-210` shows one `MessagesSquare` badge when the session is in an active thread or has unread messages. `crossmsg:new` in `src/stores/crossSession.ts` (~170-195) sets `activePanelViewAtom` to `crosssession` and expands the right panel. FRI-675 (`cross-session-conversations`) adds conversation rows (`crossSessionConversationsAtom`) and the shared `sessionColorMapAtom`. FRI-659 added `Database::delete_cross_session_thread` callers and the `crossmsg:threads-deleted` event.

## Goals / Non-Goals

**Goals:** stop auto-opening the panel; per-conversation icons in the row; blink on new messages; clear conversations from the sidebar with `X`.

**Non-Goals:** the panel itself (FRI-675); deleting threads on session deletion (FRI-659).

## Decisions

### D1. Blink state is a timed atom, not CSS on mount

`crossSessionBlinkAtom: Record<conversationKey, expiresAt>` is set by `crossmsg:new` and cleared by a timer; rows render a `motion-safe:animate-pulse` class with an explicit `motion-reduce:` static ring (the repo's reduced-motion block, `src/styles/globals.css:885`) while `now < expiresAt`. One timer per key: a second message clears the old timer and starts a new one; all timers are cleared on listener teardown. When the row already shows `nergal-ask-pending`, that animation wins and the conversation icon only gets the static ring.

- Alternative: a CSS animation keyed on the message id. Rejected: WebKitGTK does not restart a keyframe animation reliably on re-render (memory note: double-rAF transitions do not animate in WebKitGTK; keyframes do, but restart needs a remount).

### D2. Icons from conversations, color from the shared map

Each icon uses the other participant's color from `sessionColorMapAtom` (with 3+ participants, the newest other author's color; neutral when not live). At most 3 icons, ordered blinking first, then unread, then last message, then `+N`. The count on an icon is `unread_by[thisSession]` from FRI-675 (messages to this session, never the sender's own). A closed conversation's icon is dimmed, keeping today's "live conversation" signal.

### D3. `X` = clear chats

Bare `X` acts only on the keyboard-selected row while `focusZoneAtom === "sidebar"` — unlike `d`/`r`, no hover fallback, because PlanPanel/SpecPanel bind bare `KeyX` (`src/components/plan/PlanPanel.tsx:236,263`). It bails on modifiers, `e.repeat`, fields, `e.defaultPrevented`, a pending leader chord (`leader x` opens the Cross-session panel, `src/stores/shortcuts.ts:657`; both listeners are window-capture, so both checks are needed), and an open dialog (`[data-slot="dialog-content"]`). Matches `KeyX` or `e.key === "x"`. One conversation → `confirm()` (`src/lib/confirm.ts`) with the name passed through `escapeHtml` (the body renders as HTML) and a note when messages still wait for agent delivery (those are dropped with the thread). Several → the shared `Dialog` copying the `ProjectPickerModal`/`AgentPickerModal` nav mechanics (`data-nav-item`, ↑/↓, Enter, Esc), focus returned to the row on close. Docs: `docs/patterns.md` §1/§8 (bare sidebar verbs), noting the deliberate `leader x` / `x` pair.

- Alternative: `C` for "clear". Rejected: `C` is close-out in the Linear/ClickUp panels; a different letter in another zone is legal but confusing.

### D4. Backend delete command

`cross_session_clear_conversations(conversations: Vec<Vec<String>>)` takes participant sets, resolves their threads inside one transaction (never a cached id list, matching FRI-675 D2), deletes with FRI-659's `Database::delete_threads_by_id(tx, ids)` (`src-tauri/src/db/cross_session.rs:203`) and emits with `emit_threads_deleted` (`src-tauri/src/commands/workspaces_sessions.rs:228`), so nothing is emitted when nothing was deleted. It is a Tauri command only, never an MCP tool: an agent must not delete another session's history.

## Risks / Trade-offs

- [Users relied on the auto-open] → The blink plus the unread count replace it; the user asked for this (2026-12-03).
- [Accidental `X`] → Always confirmed; nothing is deleted without the dialog. Deletion cannot be undone (`confirm()` defaults to Enter = confirm, so the copy names what is deleted); a code revert is clean since there is no schema change.

### D5. Review fixes (2026-12-09)

- Icon order is stable (unread, then last message); a blink never reorders icons under the cursor. A blinking conversation hidden in `+N` makes `+N` blink.
- `blinkingKeys(expiry, now)` derives the blink set; teardown also clears `crossSessionBlinkAtom`, so a lost timer can never leave an icon pulsing.
- The `X` guard also bails inside the session context menu (`[role="menu"]`) and reads the selected row through a selector scoped to `[data-focus-zone='sidebar']`.
- The clear dialog keeps DOM focus on the listbox with `aria-activedescendant`; options are not tabbable, so Enter always acts on the highlighted option. Options are keyed by conversation key, duplicate names get a short id suffix, and "All conversations" is destructive-styled.
- `X` matches `KeyX` or `key === "x"` on purpose: WebKitGTK may leave `code` empty (same rule as `G` in FRI-675).
- The pending-delivery note counts any message with `agent_consumed_at IS NULL`, including old ones to ended sessions: noisy but true; accepted. The query is a scan per refresh; fine at current table sizes.
- The delete command releases the DB guard before emitting and returns early on empty input.

## Revision 1: walk feedback (2026-12-09)

- The blink lasts 10 s and the whole row glows with the conversation color: at 4 s on the icon alone the user missed it unless they watched the sidebar (user choice "Parpadeo más largo").
- The Clear chats dialog is restyled: the title touched the close button, and the list's focus ring drew an orange frame around every option. The option list becomes a shared session/conversation picker that the Cross-session `G` picker also uses.
