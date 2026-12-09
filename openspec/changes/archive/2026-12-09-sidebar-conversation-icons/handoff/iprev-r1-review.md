1. **High.** The plan has no data source for the per-conversation unread count. Spec "SessionRow unread badge" asks for a count on each conversation's icon. FRI-675 D1 only gives a boolean `unread`, set when any message in the conversation is unseen. `cross_session_unread_counts` (`src-tauri/src/mcp/messaging.rs:859`) counts per `to_session` only, so it can't be split by conversation. The FRI-675 boolean would also mark the sender's icon unread. Fix: add a per-(session, conversation) unseen count keyed by `to_session`, and test it.

2. **High.** Design D3 says to use the "same guard as `d`/`r`", which contradicts the spec ("selected session row in the sidebar zone"). That handler (`src/components/layout/Sidebar.tsx:128-141`) also fires on a mouse-hovered row while focus is elsewhere. PlanPanel and SpecPanel bind bare `KeyX` to "clear annotations" (`src/components/plan/PlanPanel.tsx:236,263`). With the panel focused and the mouse resting over the sidebar, one `x` would fire both actions. Fix: allow only the selected row while `focusZoneAtom === "sidebar"`, with no hover fallback. Add a test that a hovered row with panel focus does nothing.

3. **High.** `leader x` already opens the Cross-session panel (`src/stores/shortcuts.ts:657`). The leader dispatcher is a window-capture listener that calls `stopPropagation`, not `stopImmediatePropagation` (`src/hooks/useKeyboardShortcuts.ts:126-130,405`). The sidebar listener is also on window capture, so it still fires, and which one runs first depends on registration order. If the sidebar runs first, it must check `leaderPendingAtom`. If it runs second, the leader is already cancelled, so only `e.defaultPrevented` catches it. The spec and task 4.1 mention the leader but not `defaultPrevented`. Fix: require both checks, as FRI-675 does for `G`, and name the `leader x` collision in D3.

4. **Medium.** Delete by a `thread_ids` snapshot conflicts with FRI-675 D2 ("resolve at call time, never from a cached id list"). A thread opened between rendering and confirming survives, so the conversation reappears. Fix: take conversation participant sets and resolve their threads inside the delete transaction.

5. **Medium.** The plan does not reuse the FRI-659 helpers. `Database::delete_threads_by_id(tx, ids)` (`src-tauri/src/db/cross_session.rs:203`) and `emit_threads_deleted` (`src-tauri/src/commands/workspaces_sessions.rs:228`) already exist. Design calls `delete_cross_session_thread` FRI-659's, but FRI-659 does not use it. Fix: name both helpers in implementation.md, so the transaction and the "no event when nothing was deleted" rule match FRI-659.

6. **Medium.** Clearing silently drops messages still queued for agent delivery (`agent_consumed_at` null). An agent waiting for a reply loses it with no notice. Fix: state the behavior in design, or mention pending deliveries in the confirm text.

7. **Medium.** With more than 3 conversations, the plan does not say which 3 are shown. A blinking or unread conversation hidden in `+N` gives no signal, which breaks the "blink instead of auto-open" requirement. Fix: order the icons blinking first, then unread, then last message. Test it in `rowConversationIcons`.

8. **Medium.** The multi-choice dialog has no named component or focus contract. The global row-key listener has no `[role="dialog"]` guard (`Sidebar.tsx:122-127`). While the dialog is open with the sidebar zone still active, `x` or `d` re-fires on the selected row. Fix: reuse the shared Dialog (`data-slot="dialog-content"`, which the leader dispatcher already detects), copy the `ProjectPickerModal`/`AgentPickerModal` nav mechanics, add a dialog guard, and return focus to the row on close.

9. **Medium.** The confirm body is rendered as HTML (`src/lib/confirm.ts:8-11`). The copy "Delete the conversation with <name>?" puts a user-controlled session name inside it. The plan does not require `escapeHtml`. Fix: require `escapeHtml` in D3 and in the test.

10. **Medium.** Test gaps:
    - No Rust test that the new command emits `crossmsg:threads-deleted`, and emits nothing for an empty or unknown list. `threads_deleted_emit_tests.rs` is the model.
    - No test for the scenario "B's row no longer shows the {A, B} icon" after the event.
    - No test for the hover exclusion or `defaultPrevented`.
    - No test for `e.repeat`.

11. **Low.** Holding `x` repeats keydown, and `confirm()` queues one dialog per repeat. Fix: ignore `e.repeat` or bail while a clear dialog is open.

12. **Low.** The key match is unspecified. The existing handler uses `e.key` only (`Sidebar.tsx:124`). The project convention is `event.code`, with an `e.key` fallback for WebKitGTK. Fix: spec `KeyX` or `e.key === "x"`, as FRI-675 does for `G`.

13. **Low.** Wrong doc target. `docs/shortcuts.md` has no per-key table; bare sidebar verbs belong in `docs/patterns.md` §1/§8. Fix: update `patterns.md` §1 and note the deliberate `leader x` / `x` sibling pair.

14. **Low.** Blink timer details are missing. A per-message `setTimeout` that never clears the previous one cuts the reset blink short. Timers also need clearing in the `setupCrossSessionListeners` teardown. Fix: one timer per key, cleared on reset and on unlisten.

15. **Low.** Reduced motion is only half-defined. `motion-safe:animate-pulse` needs an explicit `motion-reduce:` static ring. The repo pattern is the `prefers-reduced-motion` block at `src/styles/globals.css:885`. The blink can also overlap `nergal-ask-pending` on the same row. Fix: define the static class and decide which animation wins.

16. **Low.** In a conversation of 3 or more sessions, which participant's color the icon uses is unspecified. Nothing distinguishes active from closed conversations, so today's "live conversation" signal is lost. Fix: define both in D2.

17. **Low (security).** Fix: register `cross_session_delete_threads` as a Tauri command only, never as an MCP tool. Otherwise one agent could delete another session's history. State this in D4.

18. **Low (rollback).** Deletion cannot be undone, which is by design behind a confirm. A code revert is clean, since there is no schema change. Fix: note it in Risks, together with "Enter confirms by default" in `confirm()`.

VERDICT: REVISE
