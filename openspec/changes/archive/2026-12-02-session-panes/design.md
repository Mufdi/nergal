## Context

The center area shows one session terminal. `activeSessionIdAtom` is a plain atom (`src/stores/workspace.ts:84`). About 20 call sites write it and 74 files read it. `TerminalManager` shows the active session through `terminalService.show()`. `terminalService` keeps one host and one active id per region (`terminalService.ts:178-179`). Every other session terminal stays alive with `display:none`: its PTY, emitter and channel keep running, and its canvas keeps painting.

The backend has no single-terminal assumption. Every command is keyed by session id: resize, focus, attach, input. The emitter has one subscriber slot per PTY (`attach` in `terminal/emitter.rs:81-86`), so one session must never have two views.

FRI-589 asks for N session terminals side by side. The user split it in three changes:

- FRI-639 (this change): the pane model and its rendering.
- FRI-640: the UI entries to open a session beside or as a tab, a session menu, and a pane-to-tab move.
- FRI-641: saving the pane layout and restoring it after a restart.

Settled with the user (2026-12-01): panes are global and can mix workspaces. There is one right panel, and it mirrors the focused session. The side-or-tab choice uses a modifier (FRI-640). A restart restores all panes and relaunches the agents in a queue (FRI-641).

## Goals / Non-Goals

**Goals:**

- Show 1 to N live session terminals side by side, each fitted to its own pane.
- Keep `activeSessionIdAtom` as "the focused session", so its readers need no change.
- Give the next change store actions to open, replace, close and focus panes.
- Keep the single-pane experience identical to today.
- Shape the pane state so FRI-641 can save it without a migration of the model.

**Non-Goals:**

- Sidebar `Ctrl+click`, the new-session modal choice, a session menu, a pane-to-tab shortcut (FRI-640).
- Persistence and the queued relaunch (FRI-641).
- Vertical splits or nested split trees.
- More than one right panel, or a right panel per pane.
- Backend changes.

## Decisions

### D1. The pane layout is the source of truth; `activeSessionIdAtom` derives from it

A new primitive atom `paneLayoutAtom` holds the layout. `activeSessionIdAtom` becomes a read-write derived atom:

- Read: the session id of the focused pane.
- Write: `activateSession(layout, id)`. A session in a pane focuses that pane. Any other session replaces the session of the focused pane. `null` clears a single pane and does nothing with 2 or more panes.

The write rule is exactly today's tab behavior with one pane. So every existing writer keeps working: TopBar click, sidebar click, `Ctrl+1..9`, `Ctrl+Tab`, deep links, tracker binds, the worktree gate, and the delete flows.

`paneLayoutAtom` lives in `src/stores/workspace.ts`, next to the derived atom. `src/stores/layout.ts` already imports `activeSessionIdAtom` from there, so a separate module that `workspace.ts` imports would risk an import cycle. Pure helpers live in a new `src/lib/paneLayout.ts`, with no Jotai and no DOM, so vitest covers them in the node environment. Store actions live in a new `src/stores/panes.ts`.

Alternatives considered:

- Keep `activeSessionIdAtom` primitive and reconcile the panes with a store subscription. Two sources of truth, and the order of the subscription against other writers is hard to control.
- Rewrite every writer to call a pane action. About 20 sites change, and a future writer that forgets the action breaks the model silently.
- Store the focused session id instead of the focused index. The index survives a session change in the focused pane without a second update, and FRI-641 saves it as one integer.

Trade-off: a setter with a rule is less obvious than a plain atom. The rule is a pure helper with tests, and the atom has one doc comment that names it. The codebase already uses this facade pattern: `activePanelViewAtom` is a derived read-write atom over a session-keyed map (`src/stores/rightPanel.ts:103-112`). No writer uses a functional update today (verified: no `set(activeSessionIdAtom, (prev) => ...)`).

### D2. One host per pane in `terminalService`; the entry container moves between hosts

The `center` region keeps one `Entry` per session, as today. It gains a map of pane hosts (`paneId -> HTMLDivElement`) and a map of pane assignments (`paneId -> session key`). Showing a session in a pane appends its existing container to that pane host, sets `display:flex`, and hides the entry that pane showed before. A new session creates its entry inside the pane host. The `center` active id becomes the key of the focused pane.

The service keeps three assignment invariants:

- A key is assigned to at most one pane. `showInPane(P, key)` first removes `key` from any other pane assignment.
- `showInPane(P, key)` hides the entry that `P` showed before only when that entry is not assigned to another pane.
- `setPaneHost(P, null)` hides the pane's entry only when the assignment still belongs to `P`.

The assignment is recorded even while the key is still spawning (`pending`). When the spawn ends, the new entry goes to the host of the pane it is assigned to at that moment, or stays hidden when no pane holds it. A spawn therefore lands in the right pane even when the user moved it during the spawn.

Moving a DOM node keeps the canvas, the atlas, the grid and the channel. So a session moves between panes, or from a tab to a pane, without a new PTY and without a new `terminal_attach`. The single emitter slot stays safe, because one session has one entry and one container.

Alternatives considered:

- One `Region` value per pane. `Region` is a fixed union used by quake logic and reading mode. Pane ids are dynamic, so the union would have to become a string, and region checks would spread.
- A new entry per pane, attached again on each show. It costs a new atlas and a full grid resend, and a second attach would steal the emitter slot from the first view.
- All entries in one host, positioned over the pane rectangles. It couples canvas layout to the resizable panels and breaks whenever the panels move.

### D3. One `terminal` focus zone; the focused pane lives in the pane layout

`FocusZone` keeps its four values. The pane row sits inside the one element with `data-focus-zone="terminal"`. The focused pane is `paneLayoutAtom.focusedIndex`. `focusActive()`, `sendSpecialKeyToActive()` and `fitActive()` keep their names and signatures. "Active" now means the focused pane, so their 35 call sites stay valid.

For the `center` region, these three functions resolve the focused key at call time: `focusedSessionId(appStore.get(paneLayoutAtom))`. No React effect sits between a pane focus change and the service. So a handler that calls `focusPaneAction(i)` and then `focusActive()` in the same tick focuses the new pane. A key that is not assigned to a pane resolves to nothing. `terminalService` imports `paneLayoutAtom` from `src/stores/workspace.ts`, which imports only `sessionScope` and types, so no cycle appears.

Two paths keep the focused pane in sync with the DOM:

- A `mousedown` on a pane frame calls the focus-pane action, sets the zone to `terminal`, and calls `focusActive()`.
- `terminalService` calls a listener when the input of a `center` entry gets DOM focus. `TerminalManager` registers that listener and focuses the matching pane. The listener ignores a key that is not assigned to a pane. This covers a click on the canvas itself, which focuses its textarea before React sees the event.

When the focused pane has no live terminal yet (it is still spawning, it is empty, or its session is `completed`), `focusActive("center")` blurs every `center` textarea. Each blur reports `terminal_focus` false. So keys never reach a pane that is not focused, even while the new pane is spawning and the old pane is still visible.

A deferred focus checks the focused key again before it acts. The spawn path focuses at its end only when its key is still the focused key, and the existing-entry rAF does the same. So a spawn that ends seconds later never pulls the keyboard out of the pane the user is typing in.

Three places blur the first terminal textarea with `[data-focus-zone='terminal'] textarea` (`shortcuts.ts:228`, `Workspace.tsx:298`, `Workspace.tsx:339`). With N panes the focused input can be in pane 2. These places blur every textarea in the zone instead.

Alternatives considered:

- One focus zone per pane (`terminal-1`, `terminal-2`). It breaks the `FocusZone` union, `getVisibleZones`, `detectCurrentZone` and every `focusZone === "terminal"` check.
- Derive the focused pane from `document.activeElement`. It loses the focus when another zone holds the DOM focus, and the right panel would lose its session.
- Push the focused key into the service from a React effect (`setFocusedPaneKey`). Rejected in plan review: the effect runs after the click handlers, so `focusActive()` focused the old pane and the focus listener moved the focus back.

### D4. Halo per pane frame

The border, padding and halo move from the wrapper in `Workspace.tsx:394-407` to each pane frame. The wrapper keeps `data-focus-zone="terminal"`, its fullscreen classes and the `mousedown` focus. Each pane frame uses the classes of today's wrapper: `rounded-lg border-2 bg-terminal-surface p-2 nergal-panel-focus`. It adds `border-primary` when it is the focused pane and the terminal zone has focus, and `border-border` otherwise. The pulse setting (`useFocusPulse`, `config.panel_focus_pulse`) and the glow CSS (`globals.css:785`) apply per frame. So a pane focus change pulses the new frame, the same way a zone change does today.

The glow is a `box-shadow` up to about 34 px outside the border (`globals.css:785-791`). Today it sits on the wrapper itself, so the wrapper's `overflow-hidden` does not clip it. After the move, the wrapper must not clip: in non-fullscreen it uses `flex-1 min-h-0 overflow-visible`, and each frame clips its own content with `overflow-hidden` (an element's own `overflow` never clips its own `box-shadow`). `min-h-0` keeps the implicit `min-height: 0` that `overflow-hidden` gave the flex item, so the pane row can still shrink in a short window or under an open activity drawer. `resizable.tsx:7-13` documents the same clipping problem for the panel groups.

With 1 pane, the DOM has one frame with today's classes, and the halo shows unclipped as today. In fullscreen, a single frame drops its border as today. With 2 or more panes, frames keep their borders in fullscreen so the focused pane stays visible.

Alternative considered: one halo around the whole pane row plus a thin marker on the focused pane. It needs a second visual language, and the zone halo would no longer tell which terminal takes the keys.

### D5. Images draw in every visible pane

`drawImageRuns` (`terminalService.ts:1535`) and `isAnimationVisible` (`terminalService.ts:1574`) skip any entry that is not the region's active id. A new `isOnScreen(entry)` replaces that check:

- The region is not hidden.
- The container is displayed.
- For `quake`, the entry is the active quake id, as today.
- For `center`, the entry is assigned to a pane.

GIFs in a pane that is not focused keep animating. They stop when their pane closes or shows another session, as they stop today on a session switch.

### D6. Minimum pane width: 60 columns, refuse with a toast

With 2 or more panes, a pane is at least `60 × cell width + 20` px wide. The 20 px are the frame border (2 × 2 px) and padding (2 × 8 px). The resize handles are 8 px wide (`w-2` in `src/components/ui/resizable.tsx`). Opening a pane checks the pane row width first. When `N` panes do not fit, the open is refused with the toast `No room for another pane`. Each pane `ResizablePanel` gets `minSize` in px, so a drag stops at the minimum.

60 columns keeps the Claude Code prompt and tool output readable. With 8 px cells a 1920 px screen fits 3 panes with the sidebar open and the right panel closed.

The room check measures the pane row as it is at the moment of the press. With 2 or more panes the layout preset does not change the center width on a pane focus (D12), so the measured width stays valid after the open.

`react-resizable-panels` 4.11 cannot satisfy minimums that add up to more than the group (verified in `dist/react-resizable-panels.js`, the layout validator `U` at `:709-757`). It converts each px minimum to a percent of the group, raises every pane to its minimum, and then fails to take the excess back. The panes then sum to more than 100 percent and overflow the group. The groups force `overflow: visible` (`resizable.tsx:26,36`), so the extra panes would paint over the right panel.

So the px minimum given to each pane is never larger than its fair share: `min(60 × cell width + 20, floor((row width − (N − 1) × 8) / N))`. `TerminalManager` measures the row with a `ResizeObserver`. While the row has room, a drag stops at 60 columns. When the window shrinks, or the right panel opens with `Ctrl+Shift+B` and the outer center panel shrinks toward its own `minSize="25%"` (`Workspace.tsx:389`), every pane shrinks with the row. The terminals fit and wrap below 60 columns, and `readingLayout` never sizes a PTY below 10 columns. Nothing overflows the center panel. A new pane stays refused until the row has room again.

Alternatives considered:

- 80 columns. A 1366 px laptop would fit only one pane.
- 40 columns. The Claude Code TUI wraps tool output into unreadable lines.
- Close the right panel or the sidebar to make room. It changes surfaces the user did not touch.

### D7. Shortcuts: `Alt+←/→` walks the panes; the leader adds the extras

Settled by the user (2026-12-01): `Alt+←/→` walks the panes inside the terminal zone.

- With the terminal zone focused, `Alt+→` focuses the pane to the right and `Alt+←` the pane to the left.
- From the last pane, `Alt+→` moves to the next zone. From the first pane, `Alt+←` moves to the previous zone. Both wrap through the zone cycle as today.
- Entering the terminal zone from another zone keeps the focused pane, so the right panel does not jump to another session on the way in.
- With 1 pane, `Alt+←/→` cycles the zones exactly as today.

`Alt+←/→` is already a Nergal-owned global for the zone cycle (`shortcuts.ts:431-444`), so the pane walk adds no new shadow on the agent.

Four new leader entries in the `session` which-key group:

- `leader ←` (`focus-pane-left`, keys `leader arrowleft`) and `leader →` (`focus-pane-right`, keys `leader arrowright`): focus the neighbor pane from any zone, set the zone to `terminal`, and focus its terminal input. At the first or last pane they do nothing: no wrap and no zone change.
- `leader i` (`open-tab-in-pane`): open the next TopBar tab that is in no pane, in a new pane. This is the minimal entry that makes the change walkable. FRI-640 adds the real entries.
- `leader u` (`close-pane`): close the focused pane.

The leader accepts arrow continuations: `KEY_TO_CODE` maps `arrowleft` and `arrowright` to `ArrowLeft` and `ArrowRight` (`src/lib/keymap.ts:23`), `resolveContinuation` matches a continuation by `event.code` and Shift (`src/stores/leader.ts:89-117`), and the which-key popover shows them as `←` and `→` (`src/lib/keymap.ts:154`). No registry entry uses `leader i`, `leader u`, `leader arrowleft` or `leader arrowright` today.

Alternatives considered:

- Leader only (`leader ←/→`), with `Alt+←/→` kept as a pure zone cycle. This was the plan between the first draft and this revision. The user's decision superseded it: `Alt+←/→` is already owned by Nergal, and the walk with the module keys is the faster gesture.
- `leader [` and `leader ]`. `KEY_TO_CODE` has no entry for `[` or `]`, and the bracket keys move on many layouts.
- `Ctrl+Alt+←/→`. The `Ctrl+Alt` tier was retired in the 2026-07 restructure because of the Windows AltGr collision.
- `leader 1..9` to focus a pane by index. `leader 0` is zen, and digits are a family better left to FRI-640.

### D8. Removing a session from the panes

A session leaves its pane when it leaves the TopBar tabs. Four sites remove a session from the tabs: soft close (`sessionTabs.ts:100`), delete with grace (`pendingDeletes.ts:120`), workspace delete (`pendingDeletes.ts:222`), and cleanup after delete (`git.ts:326`). Each calls a store action that removes the session from the panes. The action returns `closedPane`: true only when a pane was removed and the layout had 2 or more panes before. With `closedPane` true, the caller skips its fallback activation. Otherwise that fallback would pull another session into the focused pane. The delete paths in `pendingDeletes.ts` (`:121`, `:223`) also skip their `set(activeSessionIdAtom, null)` when `closedPane` is true. After the removal the layout may hold 1 pane, and a `null` write would then clear the surviving session. With 1 pane, the pane is cleared and today's fallback fills it.

The cleanup after a delete (`git.ts:321-370`) activates the most recent sibling session even when the deleted session was not the active one. With 2 or more panes before the removal, the cleanup never activates a session, whether or not the deleted session was in a pane. Its success toast then reads `Session cleaned up` with the description `Session removed.` plus the existing archive and warning suffixes, because `Switched to "…"` would be false. With 1 pane, the cleanup keeps today's activation and copy.

Soft-close undo keeps the pane index and whether the pane was focused in `PendingSessionClose`. Undo goes through `reopenPaneAt`:

- When the session is already in a pane (the user reopened it during the 5 seconds), it focuses that pane when it was focused at close time, and adds no pane.
- When the layout is one empty pane, it fills that pane.
- Otherwise it inserts a pane at the old index, clamped, with equal sizes and no room check. The room existed 5 seconds earlier.

These rules keep the invariants "one session in at most one pane" and "`null` only with 1 pane".

Alternative considered: make `sessionTabIdsAtom` a derived atom that prunes panes on every write. It hides a side effect in a setter that TopBar drag-reorder also uses, and the fallback activation of the callers would still need a guard.

Revision (review round): the undo of a delete with grace restores the session into its pane like the soft-close undo, through `reopenPaneAt` with the pane index and focus recorded at delete time. The earlier limitation, where the undo activated the session and replaced the focused pane, is superseded: with 2 panes it left the other session without a pane while the soft-close undo kept it. The workspace delete undo restores each of its pane sessions the same way. With 1 pane, the undo keeps writing `activeSessionIdAtom`.

### D9. Pane state shape for FRI-641

```ts
interface Pane { id: string; sessionId: string | null; size: number }
interface PaneLayout { panes: Pane[]; focusedIndex: number; nextPaneId: number }
```

`id` is `pane-<n>` from `nextPaneId`. It is a React key and a `terminalService` host key, and it is not meant to be saved. FRI-641 saves `panes[].sessionId`, `panes[].size` and `focusedIndex`, and rebuilds ids on load. `size` is the percent that `react-resizable-panels` reports in `onLayoutChanged` (`Layout = { [panelId]: number }`).

### D10. TopBar pane marker

With 2 or more panes, a tab whose session is in a pane gets an inset underline: 3 px in `var(--color-primary)` for the focused pane and 1 px in `var(--color-muted-foreground)` for the others, so the two states also differ by thickness and not only by color (WCAG 1.4.1). The focused pane tab also carries `aria-current="true"`. The focused tab keeps today's `bg-secondary text-foreground`. Every open session stays in the strip, so the strip still lists all open sessions in one place. The underline follows the inset-shadow marker the sidebar uses for the active session (`SessionRow.tsx`).

Alternatives considered: a pane icon on the tab, which crowds a strip that already holds status, conflict, pin and tracker chips. A separate strip for pane sessions splits one list in two.

### D11. Sizes reset on open and close

Opening or closing a pane sets every pane to `100 / N`. A drag stores the sizes. `TerminalManager` applies a reset through the group handle (`useGroupRef().setLayout`), so the pane hosts do not unmount. A remount would re-parent every terminal and blur the focused input.

The reset computes `equalSizes` from the pane list of the render that triggered it, not from the stored sizes. The registration of a new panel can fire `onLayoutChanged` with an intermediate layout before the reset effect runs, so the stored sizes are not trustworthy at that moment. `onLayoutChanged` writes sizes only when its panel ids equal the current pane ids.

Alternative considered: split the focused pane in half on open. It needs a second rule for close, and a third pane quickly gets too narrow.

### D12. With 2 or more panes, a pane focus does not resize the layout

With 1 pane, a session switch applies the session's layout preset and its right-panel collapse state, as today (`Workspace.tsx:173-231`).

With 2 or more panes, a pane focus changes the right panel's content only. The content follows the focused session: plan, files, git, tabs. The center width and the right panel's open or closed state stay as they are, so no pane gets a resize on a focus click.

- The layout-preset effect skips a run that a session change caused when the layout has 2 or more panes. A preset change inside the same session (the user opens a panel of another category) still applies.
- The right panel's collapse state uses one shared key, `__panes__`, while 2 or more panes are open, instead of the per-session key (`Workspace.tsx:92-93`).
- The copy into and out of `__panes__` happens inside the store actions that change the pane count, in the same write as `paneLayoutAtom`. A React effect would leave one commit where `collapseKey` already points at a stale slot. That commit would unmount the panel content, and the preset effect would read the old per-session value from its closure.
  - 1 → 2 panes: `__panes__` takes the value of the key that was in use before the change, that is the previously focused session (or `__no-session__`). It is not the value of the new session, which may never have touched the panel.
  - 2 → 1 pane: the remaining session's key takes the value of `__panes__` before the layout changes. When the preset effect then runs on that session switch, it already reads the carried value.
  - The actions that can cross the boundary are open, close, remove and reopen. `activeSessionIdAtom` writes never change the pane count.
- `rightPanelCollapsedMapAtom`, `NO_SESSION_PANEL_KEY` and the new `PANES_PANEL_KEY` move to a small module `src/stores/panelCollapse.ts` that imports only `sessionScope`. `rightPanel.ts` re-exports them, so its importers do not change. `panes.ts` imports the small module, which avoids a cycle through `rightPanel.ts → shortcuts.ts → sessionTabs.ts → panes.ts`.
- The plan-review auto-open (`Workspace.tsx:136-153` and `:280-292`) stays: a session with a plan in review still opens the right panel when its pane gets focus. That is an explicit attention signal. Both guards read `rightCollapsedMap[collapseKey]`, so with 2 or more panes a hide gesture stored in `__panes__` still wins, as BUG-06 requires today for one pane.

This is a reversible UI default.

Alternatives considered:

- Apply the preset and the collapse state on every pane focus, as a tab switch does. Rejected in plan review: each focus click resizes the center, every pane gets a `SIGWINCH`, and the room check of a new pane measures a width that changes right after the open.
- Freeze the right panel's content too. It breaks the settled decision that the right panel mirrors the focused session.

### D13. Session cycling with 2 or more panes

With 2 or more panes and the terminal or sidebar zone focused, `Ctrl+Tab` and `Ctrl+Shift+Tab` cycle the focused pane through the TopBar tabs that are not shown in another pane. Tabs of sessions in other panes are skipped, so the panes never reorder. When no such tab exists, nothing changes. With 1 pane, the cycle is today's (`shortcuts.ts:323-345`).

`Ctrl+1..9` keeps selecting session N of the target workspace (`switchToSession`, `shortcuts.ts:132-153`). The D1 write rule applies: when that session is in a pane, its pane gets focus; otherwise it replaces the session of the focused pane.

This is a reversible UI default.

Alternative considered: cycle the focus between the panes with `Ctrl+Tab`. It would duplicate `Alt+←/→` and leave no key to cycle the hidden tabs.

### Flow

```mermaid
flowchart TD
  W["write activeSessionIdAtom(id)"] --> Q{id is null?}
  Q -- yes --> N1{1 pane?}
  N1 -- yes --> C1[clear the pane: empty state]
  N1 -- no --> NOP[no change]
  Q -- no --> P{id in a pane?}
  P -- yes --> F[focusedIndex = that pane]
  P -- no --> R[focused pane sessionId = id]
  O["openInNewPane(id)"] --> P2{id in a pane?}
  P2 -- yes --> F
  P2 -- no --> E{single empty pane?}
  E -- yes --> R
  E -- no --> ROOM{room for N+1?}
  ROOM -- no --> T[toast: No room for another pane]
  ROOM -- yes --> I[insert after focused, equal sizes, focus it]
  F --> TS[TerminalPane effects: showInPane per pane, focus the focused pane]
  R --> TS
  I --> TS
```

## Risks / Trade-offs

- [A writer relies on the old "set equals show" rule] → With 1 pane the rules are identical. With 2 or more panes the only new case is "session already in a pane", which focuses instead of duplicating. Store tests cover each writer family through the pure helper.
- [The shared right-panel key (D12) gets out of sync with the physical panel] → The store actions copy the value in the same write as the layout, both ways. Action tests cover both transitions, and walk 9.12 covers `leader i` with the panel open and `leader u` on the focused pane.
- [Impossible pane minimums overflow the center (D6)] → The px minimum is clamped to the fair share of the measured row. The walk checks 3 panes at the minimum plus `Ctrl+Shift+B`.
- [A spawn ends at an intermediate width] → The spawn path always fits the entry right after it registers it. `nextResize` deduplicates the resize.
- [A missed blur site keeps the focus in a pane] → The three `textarea` selectors are listed in implementation.md. A grep in the review confirms no other site.
- [Focus races between the canvas `mousedown` and the React `mousedown`] → The service resolves the focused key at call time, and both paths end in the same idempotent focus-pane action. The walk clicks the canvas and the frame padding of a pane that is not focused.
- [N canvases cost more to composite] → Each hidden terminal already paints today. Visible panes add only compositing. The walk checks typing latency with 3 panes.
- [A session in a pane is waiting for a worktree delete] → That pane shows the existing delete card. The other panes keep working.

## Migration Plan

Frontend only, no data migration. The app starts with one empty pane, which is today's start state. Rollback is a revert of the change.

## Open Questions

None blocking. D12 (no resize on pane focus) and D13 (session cycling skips other panes) are reversible defaults to confirm in the walk.

## Revision 1: plan review round 1

Changes after the first plan review (verdict REVISE) and the user's shortcut decision:

- D3: the service resolves the focused key synchronously from `paneLayoutAtom`; `setFocusedPaneKey` is gone. The focus listener ignores unassigned keys. Deferred focuses check the focused key first.
- D2: assignment invariants, including keys that are still spawning.
- D4: the wrapper no longer clips the halo glow.
- D6: verified the library behavior with impossible minimums; the px minimum is clamped to the fair share.
- D7: `Alt+←/→` walks the panes again (user decision); the leader-only variant is superseded; `leader ←/→` stays as an extra.
- D8: `closedPane` definition, the cleanup rule with 2 or more panes, truthful toast copy, and `reopenPaneAt` rules.
- D11: the size reset uses the render snapshot.
- D12: replaced. A pane focus no longer applies the preset or the collapse state with 2 or more panes.
- D13: new. `Ctrl+Tab` with 2 or more panes skips sessions in other panes.
- Implementation: always fit after registering a spawned entry, a completed session clears its pane, the pending-delete card focuses only in the focused pane, `setFreshSessions` becomes functional, and `openInNewPaneAction` no longer sets the launch mode (`launchAndConsume` already defaults to `continue`).

## Revision 2: plan review round 2

Changes after the second plan review (verdict REVISE; all round-1 items confirmed):

- D12: the `__panes__` copy moves from a React effect into the store actions that cross 1 ↔ 2 panes, in the same write as `paneLayoutAtom`. 1 → 2 seeds from the key in use before the change. The collapse map moves to `src/stores/panelCollapse.ts` to avoid an import cycle.
- D12: both plan-review auto-open guards read `rightCollapsedMap[collapseKey]`.
- D8: the delete paths set the active session to `null` only when no pane closed.
- D3: `focusActive("center")` blurs the center inputs when the focused pane has no live terminal.
- D4: the wrapper is `flex-1 min-h-0 overflow-visible`.
