## Context

The center area shows one session terminal. `activeSessionIdAtom` is a plain atom (`src/stores/workspace.ts:84`). About 20 call sites write it and 74 files read it. `TerminalManager` shows the active session through `terminalService.show()`. `terminalService` keeps one host and one active id per region (`terminalService.ts:178-179`). Every other session terminal stays alive with `display:none`: its PTY, emitter and channel keep running, and its canvas keeps painting.

The backend has no single-terminal assumption. Every command is keyed by session id: resize, focus, attach, input. The emitter has one subscriber slot per PTY (`terminal/emitter.rs:75-80`), so one session must never have two views.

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

Trade-off: a setter with a rule is less obvious than a plain atom. The rule is a pure helper with tests, and the atom has one doc comment that names it. No writer uses a functional update today (verified: no `set(activeSessionIdAtom, (prev) => ...)`).

### D2. One host per pane in `terminalService`; the entry container moves between hosts

The `center` region keeps one `Entry` per session, as today. It gains a map of pane hosts (`paneId -> HTMLDivElement`) and a map of pane assignments (`paneId -> session key`). Showing a session in a pane appends its existing container to that pane host, sets `display:flex`, and hides the entry that pane showed before. A new session creates its entry inside the pane host. The `center` active id becomes the key of the focused pane.

Moving a DOM node keeps the canvas, the atlas, the grid and the channel. So a session moves between panes, or from a tab to a pane, without a new PTY and without a new `terminal_attach`. The single emitter slot stays safe, because one session has one entry and one container.

Alternatives considered:

- One `Region` value per pane. `Region` is a fixed union used by quake logic and reading mode. Pane ids are dynamic, so the union would have to become a string, and region checks would spread.
- A new entry per pane, attached again on each show. It costs a new atlas and a full grid resend, and a second attach would steal the emitter slot from the first view.
- All entries in one host, positioned over the pane rectangles. It couples canvas layout to the resizable panels and breaks whenever the panels move.

### D3. One `terminal` focus zone; the focused pane lives in the pane layout

`FocusZone` keeps its four values. The pane row sits inside the one element with `data-focus-zone="terminal"`. The focused pane is `paneLayoutAtom.focusedIndex`. `focusActive()`, `sendSpecialKeyToActive()` and `fitActive()` keep their names and signatures. "Active" now means the focused pane, so their 35 call sites stay valid.

Two paths keep the focused pane in sync with the DOM:

- A `mousedown` on a pane frame calls the focus-pane action, sets the zone to `terminal`, and calls `focusActive()`.
- `terminalService` calls a listener when the input of a `center` entry gets DOM focus. `TerminalManager` registers that listener and focuses the matching pane. This covers a click on the canvas itself, which focuses its textarea before React sees the event.

Three places blur the first terminal textarea with `[data-focus-zone='terminal'] textarea` (`shortcuts.ts:228`, `Workspace.tsx:298`, `Workspace.tsx:339`). With N panes the focused input can be in pane 2. These places blur every textarea in the zone instead.

Alternatives considered:

- One focus zone per pane (`terminal-1`, `terminal-2`). It breaks the `FocusZone` union, `getVisibleZones`, `detectCurrentZone` and every `focusZone === "terminal"` check.
- Derive the focused pane from `document.activeElement`. It loses the focus when another zone holds the DOM focus, and the right panel would lose its session.

### D4. Halo per pane frame

The border, padding and halo move from the wrapper in `Workspace.tsx:394-407` to each pane frame. The wrapper keeps `data-focus-zone="terminal"`, its fullscreen classes and the `mousedown` focus. Each pane frame uses the classes of today's wrapper: `rounded-lg border-2 bg-terminal-surface p-2 nergal-panel-focus`. It adds `border-primary` when it is the focused pane and the terminal zone has focus, and `border-border` otherwise. The pulse setting (`useFocusPulse`, `config.panel_focus_pulse`) and the glow CSS (`globals.css:785`) apply per frame. So a pane focus change pulses the new frame, the same way a zone change does today.

With 1 pane, the DOM has one frame with today's classes. In fullscreen, a single frame drops its border as today. With 2 or more panes, frames keep their borders in fullscreen so the focused pane stays visible.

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

A later shrink of the window or a right panel that opens can squeeze panes below the minimum. That case is accepted: the terminal still fits and wraps, and `readingLayout` never sizes a PTY below 10 columns.

Alternatives considered:

- 80 columns. A 1366 px laptop would fit only one pane.
- 40 columns. The Claude Code TUI wraps tool output into unreadable lines.
- Close the right panel or the sidebar to make room. It changes surfaces the user did not touch.

### D7. Shortcuts: all pane actions live in the leader

Four new leader entries in the `session` which-key group:

- `leader ←` (`focus-pane-left`, keys `leader arrowleft`) and `leader →` (`focus-pane-right`, keys `leader arrowright`): focus the neighbor pane, set the zone to `terminal`, and focus its terminal input. They work from any zone. At the first or last pane they do nothing: no wrap, no move to another zone.
- `leader i` (`open-tab-in-pane`): open the next TopBar tab that is in no pane, in a new pane. This is the minimal entry that makes the change walkable. FRI-640 adds the real entries.
- `leader u` (`close-pane`): close the focused pane.

The leader is the documented home for new features (`docs/shortcuts.md`, 4-layer model and promotion rule). The leader already accepts arrow continuations: `KEY_TO_CODE` maps `arrowleft` and `arrowright` to `ArrowLeft` and `ArrowRight` (`src/lib/keymap.ts:23`), `resolveContinuation` matches a continuation by `event.code` and Shift (`src/stores/leader.ts`), and the which-key popover shows them as `←` and `→` (`src/lib/keymap.ts:154`). No registry entry uses `leader i`, `leader u`, `leader arrowleft` or `leader arrowright` today. A leader continuation never reaches the PTY, so none of these keys shadows the agent.

`Alt+←/→` keeps today's meaning: it cycles the focus zones. Entering the terminal zone keeps the focused pane, so the right panel does not jump to another session on the way in. The edge-exit rule of the first plan (walk panes, then leave the zone at the edge pane) is dropped. It only made sense while `Alt+←/→` did both jobs. With a dedicated leader pair, an edge press that changes zones would surprise more than it helps.

Alternatives considered:

- `Alt+←/→` walks the panes inside the terminal zone and leaves it at the edge pane. Rejected: inside the terminal it would extend an agent-shadowing global with a new meaning. Claude Code's prompt and readline use `Alt+←/→` for word jumps (the CLI-leaders class in `docs/shortcuts.md`), and the promotion rule says new shortcuts start in the leader.
- `leader [` and `leader ]`. `KEY_TO_CODE` has no entry for `[` or `]`, so the registry cannot express them without a keymap change, and the bracket keys move on many layouts.
- `Ctrl+Alt+←/→`. The `Ctrl+Alt` tier was retired in the 2026-07 restructure because of the Windows AltGr collision.
- `leader 1..9` to focus a pane by index. `leader 0` is zen, and digits are a family better left to FRI-640.

### D8. Removing a session from the panes

A session leaves its pane when it leaves the TopBar tabs. Four sites remove a session from the tabs: soft close (`sessionTabs.ts:100`), delete with grace (`pendingDeletes.ts:120`), workspace delete (`pendingDeletes.ts:222`), and cleanup after delete (`git.ts:326`). Each calls a store action that removes the session from the panes. The action returns whether a pane closed. With 2 or more panes, the caller then skips its fallback activation. Otherwise that fallback would pull another session into the focused pane. With 1 pane, the pane is cleared and today's fallback fills it.

Soft-close undo keeps the pane index and whether the pane was focused in `PendingSessionClose`. Undo reopens the pane at that index, clamped, with no room check. The room existed 5 seconds earlier.

Alternative considered: make `sessionTabIdsAtom` a derived atom that prunes panes on every write. It hides a side effect in a setter that TopBar drag-reorder also uses, and the fallback activation of the callers would still need a guard.

Known limitation: the undo of a session delete (`pendingDeletes.ts:148,179`) activates the session, so it replaces the focused pane. A delete undo is rare, and the session stays reachable.

### D9. Pane state shape for FRI-641

```ts
interface Pane { id: string; sessionId: string | null; size: number }
interface PaneLayout { panes: Pane[]; focusedIndex: number; nextPaneId: number }
```

`id` is `pane-<n>` from `nextPaneId`. It is a React key and a `terminalService` host key, and it is not meant to be saved. FRI-641 saves `panes[].sessionId`, `panes[].size` and `focusedIndex`, and rebuilds ids on load. `size` is the percent that `react-resizable-panels` reports in `onLayoutChanged` (`Layout = { [panelId]: number }`).

### D10. TopBar pane marker

With 2 or more panes, a tab whose session is in a pane gets a 2 px inset underline: `var(--color-primary)` for the focused pane and `var(--color-muted-foreground)` for the others. The focused tab keeps today's `bg-secondary text-foreground`. Every open session stays in the strip, so the strip still lists all open sessions in one place. The underline follows the inset-shadow marker the sidebar uses for the active session (`SessionRow.tsx`).

Alternatives considered: a pane icon on the tab, which crowds a strip that already holds status, conflict, pin and tracker chips. A separate strip for pane sessions splits one list in two.

### D11. Sizes reset on open and close

Opening or closing a pane sets every pane to `100 / N`. A drag stores the sizes. `TerminalManager` applies a reset through the group handle (`useGroupRef().setLayout`), so the pane hosts do not unmount. A remount would re-parent every terminal and blur the focused input.

Alternative considered: split the focused pane in half on open. It needs a second rule for close, and a third pane quickly gets too narrow.

### D12. The right panel and the layout preset follow the focused pane

The layout preset effect in `Workspace.tsx` runs on every change of `activeSessionIdAtom`. Focusing a pane whose session uses another preset therefore resizes the center and the right panel, as a tab switch does today. That is what "the right panel mirrors the focused session" means. Every pane refits through its own resize observer.

Alternative considered: freeze the preset while 2 or more panes are open. It breaks the per-session preset rule (`adaptive-layout` "Layout preset persisted per session") and needs its own design. The walk will show whether the jump bothers the user.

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
- [The preset jump on pane focus (D12)] → Each pane refits through its own observer, and `nextResize` deduplicates resizes. The walk checks it.
- [A missed blur site keeps the focus in a pane] → The three `textarea` selectors are listed in implementation.md. A grep in the review confirms no other site.
- [Focus races between the canvas `mousedown` and the React `mousedown`] → Both paths end in the same focus-pane action, which is idempotent.
- [N canvases cost more to composite] → Each hidden terminal already paints today. Visible panes add only compositing. The walk checks typing latency with 3 panes.
- [A session in a pane is waiting for a worktree delete] → That pane shows the existing delete card. The other panes keep working.

## Migration Plan

Frontend only, no data migration. The app starts with one empty pane, which is today's start state. Rollback is a revert of the change.

## Open Questions

None blocking. D12 (the preset jump on pane focus) is a reversible default to confirm in the walk.
