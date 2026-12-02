## Context

FRI-639 (`session-panes`) adds a pane layout to the center area. Its store gives this change the actions it needs: `openInNewPaneAction`, `closePaneAction`, `focusPaneBySessionAction`, the pure helpers `openPaneBeside` and `paneIndexOf`, and `measurePaneCapacity()`. A write to `activeSessionIdAtom` already means "show this session in the focused pane, or focus its pane". A session moves between pane hosts without a new PTY or a new attach, because `terminalService` keeps one entry per session and re-parents its container.

Today the user opens a session in three places, all with the tab behavior:

- The sidebar row: `SessionRow` `onClick` and `onKeyDown` Enter call `handleSessionClick` (`Sidebar.tsx:596-612`). The keyboard list handler clicks the selected row on `Enter` (`Sidebar.tsx:154-157`).
- The collapsed sidebar icons (`Sidebar.tsx:278`) and the TopBar tabs (`TopBar.tsx:387-389`, `:499`).
- The new-session modal: `AgentPickerModal` calls `onPick(agentId, launchOptions, envShells)` (`AgentPickerModal.tsx:243`), then `spawnSession` creates the session and calls `addAndActivateSessionAtom` (`Sidebar.tsx:641`).

No context menu or menu primitive exists. `docs/design.md` §7.2 lists two ad-hoc dropdowns and asks to promote a shared `dropdown-menu.tsx` on `@base-ui/react/menu` when a third one is needed. The installed `@base-ui/react` (1.4.1) ships `menu` and `context-menu`, and `context-menu` reuses the `menu` parts.

`Ctrl+Enter` is the global `fullscreen-terminal` entry (`shortcuts.ts:741-747`). The dispatcher runs at window capture and already yields this entry to text fields and to the worktree gate (`useKeyboardShortcuts.ts:281-287`, `:351`). It does nothing while a dialog is mounted (`useKeyboardShortcuts.ts:260-261`).

Settled with the user (2026-12-01): the side-or-tab choice uses a modifier. A plain click or `Enter` keeps the tab behavior; `Ctrl+click` or `Ctrl+Enter` opens beside.

## Goals / Non-Goals

**Goals:**

- Open any session beside from the sidebar, the collapsed sidebar, the TopBar and the new-session modal.
- A session menu with the pane actions next to today's row actions.
- Move a session from a pane to a tab, and back, without a restart.
- One shared menu primitive for the next menus.

**Non-Goals:**

- Changes to the FRI-639 pane model, its actions or its shortcuts.
- Layout persistence (FRI-641).
- A keyboard way to open the menu itself. Every menu action has a keyboard path already (see D6).
- Drag and drop of a tab into a pane.

## Decisions

### D1. One placement value, decided by a pure helper

A pure `openPlacement({ ctrlKey, shiftKey, altKey, metaKey })` in `src/lib/sessionOpenIntent.ts` returns `"beside"` when `Ctrl` is the only modifier, else `"focused"`. Every entry point calls it, so the modifier rule lives in one place and vitest covers it in the node environment.

A store action `openSessionAction({ sessionId, placement, capacity })` in `src/stores/sessionPlacement.ts` applies the placement:

- `focused`: `replaceFocusedPaneAction(sessionId)` (FRI-639), which writes `activeSessionIdAtom`.
- `beside`: `openInNewPaneAction({ sessionId, capacity })` (FRI-639). It focuses the pane of a session that is already in one, fills a single empty pane, opens a new pane, or refuses with its toast.

The components keep their side effects around the action: `handleSessionClick` keeps the transcript branch for a `completed` session and the `continue` launch mode (`Sidebar.tsx:597-608`), and then sets the focus zone and focuses the terminal as today (`:610-611`). With no room, the action returns `"no-room"` and the component skips its focus lines. For a sidebar click this leaves zone `sidebar` with the clicked row focused: the zone root's `onMouseDown` (`Sidebar.tsx:161`, `:71-75`) already set the zone, and the mouse down focused the row (`tabIndex=0`). The plan keeps that state instead of restoring the previous zone, because a restored `terminal` zone would disagree with the DOM focus on the row.

Alternatives considered:

- A per-session "open beside" toggle in the TopBar or the sidebar. A second state to explain, and it does not match the settled modifier rule.
- `Shift+click` for beside. `Shift+click` reads as "select a range" in lists, and the user chose `Ctrl`.
- Accept `Meta+click` as well. Useful only on macOS, which is frozen; it can come with the macOS work.

### D2. `Ctrl+Enter` in the sidebar: the fullscreen entry yields

The dispatcher handles `Ctrl+Enter` before any React handler. So the sidebar cannot claim the key by itself. A pure `ctrlEnterOwner({ inNonTerminalField, inSidebarZone, sidebarSessionSelected })` returns `"field"`, `"sidebar"` or `"fullscreen"`. The dispatcher computes the inputs from the event target and the selected sidebar row (`[data-focus-zone='sidebar'] [data-nav-selected='true'][data-session-id]`). When the owner is not `"fullscreen"`, the `fullscreen-terminal` entry returns without `preventDefault`, the same way it yields to text fields today (`useKeyboardShortcuts.ts:351`). The event then reaches the sidebar's React `onKeyDown`.

`handleSidebarKeyDown` (`Sidebar.tsx:125-158`) gets a `Ctrl+Enter` branch before its modifier bail (`:126`). It matches `event.code` `Enter` or `NumpadEnter`. The registry maps `enter` to `Enter` only (`keymap.ts:21`), so `Ctrl+NumpadEnter` never toggled fullscreen and reaches the sidebar handler without a yield; accepting it there costs nothing and keeps both Enter keys alike.

The branch finds its row with the same DOM selector the dispatcher uses for the yield, exported as one constant `SIDEBAR_SELECTED_SESSION_SELECTOR` (`[data-nav-selected='true'][data-session-id]`, queried inside the zone root). It does not use `items[sidebarSelectedIdx]`: that index drifts from the highlight, because `focusZone("sidebar")` marks the first row in the DOM without touching the atom (`shortcuts.ts:235-243`), and a workspace expand or a new session shifts the rows. One source keeps the yield and the open on the same row. The plain `Enter` branch (`Sidebar.tsx:154-157`) moves to the same source, `container.querySelector("[data-nav-selected='true']")` (any nav row, so `Enter` still toggles a workspace row). So `Enter` and `Ctrl+Enter` always act on the highlighted row, also right after `Alt+←`, and a row with DOM focus but no highlight change still opens through the highlight, now that the row has no key handler.

It dispatches a synthetic `click` with `ctrlKey: true` on that row. `SessionRow`'s click handler reads the modifier through `openPlacement`. So mouse and keyboard share one path, as `Enter` already does with `selectedItem.click()` (`:154-157`).

`SessionRow` drops its own `onKeyDown` Enter (`SessionRow.tsx:89`). Today a row with DOM focus and the sidebar handler both act on one `Enter`; with the yield, one `Ctrl+Enter` would open two sessions (the focused row and the highlighted row). The sidebar handler alone handles `Enter` and `Ctrl+Enter`, on the highlighted row. A row gets DOM focus after a right-click or a menu focus return, so this case is common.

Shadowing analysis:

- Lost: `Ctrl+Enter` as fullscreen while the sidebar zone holds focus with a session row selected. Fullscreen stays one `Alt+→` away, and it still works from the sidebar when a workspace row is selected.
- Unchanged: `Ctrl+Enter` in the terminal, panel and quake zones, in text fields, in the worktree gate, and in dialogs. The agent never sees a key typed with the sidebar focused, so no agent binding changes. The deliberate shadow of Claude Code's send-now in the terminal (`docs/shortcuts.md`, "Deliberate shadows") is unchanged.
- The sidebar handler only runs for a target inside the sidebar zone. A user who keeps the terminal focused and hovers a row keeps fullscreen on `Ctrl+Enter`.

Alternatives considered:

- A leader chord (`leader enter`). It works from any zone but needs a selected row, which exists only in the sidebar. The settled decision names `Ctrl+Enter`.
- Make `fullscreen-terminal` a `scope: "app"` entry. That scope is about the agent dispute in the terminal zone, not about the sidebar.
- Stop the event in a sidebar capture listener. It would run after the window-capture dispatcher, so it never sees the key.

### D3. The new-session modal: `Ctrl+Enter` creates beside

The modal owns its keys while it is mounted, because the dispatcher returns early under a dialog. So `Ctrl+Enter` in the modal has no collision. `commit(idx)` becomes `commit(idx, placement)`. Every `Enter` branch passes `openPlacement(e)`: the container (`AgentPickerModal.tsx:277-281`), the startup-command input (`:440-444`), the environment-shell cwd and command inputs (`:574-577`, `:620-623`). A `Ctrl+Enter` on the add-shell row commits beside instead of adding a shell, because the `Ctrl` branch runs first. Two buttons handle `Enter` locally and stop propagation: the suggestion chips (`:504-509`, which add a shell) and the remove-shell button (`:660-665`, which deletes a shell row). Both get the same `Ctrl` branch first, so `Ctrl+Enter` there commits beside and never adds or removes a shell. The double click on a card (`:364`) and the digits (`:282-289`) stay `focused`. `onPick` gains a fourth argument `placement`. The key hints gain `Ctrl+Enter` · `create beside`.

`spawnSession` passes the placement to a new store action `addAndPlaceSessionAction({ session, placement, capacity })`. It adds the session to its workspace, expands the workspace and marks the session fresh, exactly like `addAndActivateSessionAtom` (`sessionActivation.ts:10-24`), and then applies the placement. `addAndActivateSessionAtom` stays for its other callers.

A new session must never end up hidden. So for `beside`, the action first asks the pure `openPaneBeside(layout, id, capacity)` (FRI-639) whether the open would be refused. On `"no-room"` it uses `focused` instead and shows its own toast: `No room for another pane`, `Opened in the focused pane. Each pane needs at least 60 columns.` This avoids the FRI-639 toast, whose text says nothing opened. Otherwise it calls `openInNewPaneAction`.

The terminal of a new session starts with `resume: null` in both placements: `launchAndConsume` reads the fresh flag, as it does today.

Alternatives considered:

- An "Open beside" row in the modal. It adds a row to the index cursor (`optIdx` is load-bearing), and the user must reach it before every creation.
- Keep the modal open on no room. The user would have to cancel or retry, for a session that can show in the focused pane right away.

### D4. A shared menu primitive

New `src/components/ui/dropdown-menu.tsx` on `@base-ui/react/menu` and `@base-ui/react/context-menu`, mirroring `src/components/ui/select.tsx`: `data-slot` names, a `Portal` + `Positioner` at `z-[60]` (`select.tsx:88`), and a `Popup`. The surface is navigational, so it uses `rounded-md border border-border bg-card shadow-lg` (`docs/design.md` §7.5). Items use the row density of the app (`text-[11px]`, `px-2 py-1`) and `data-highlighted:bg-secondary`. Exports: `MenuRoot`, `MenuTrigger`, `ContextMenuRoot`, `ContextMenuTrigger`, `MenuContent`, `MenuItem`, `MenuSeparator`. Base UI gives arrow navigation, typeahead, `Escape`, outside-click dismiss and focus return.

`docs/design.md` §7.2 changes from a gap to the documented primitive. The two existing ad-hoc dropdowns stay as they are; they move when someone next touches them.

Alternatives considered:

- Another ad-hoc absolute `div` with a `fixed inset-0` click catcher, like the TopBar editor picker. No keyboard navigation, no positioning near the cursor for a right-click, and a third copy of the same code.
- A Base UI `Popover` with buttons. It lacks menu roles, typeahead and roving focus.

### D5. The session menu content is a pure function

`sessionMenuItems({ surface, inPane, paneCount, completed, canDelete })` in `src/lib/sessionOpenIntent.ts` returns the ordered item ids from the spec table. `SessionMenu` (`src/components/session/SessionMenu.tsx`) renders them inside `MenuContent` and runs their actions. It takes callbacks for the surface items (`onRename`, `onDelete`, `onCloseTab`), so the sidebar keeps its rename and delete flows (`SessionRow.tsx:194`, `useSessionActions` at `Sidebar.tsx:214-247`) and the TopBar keeps `softCloseSessionAction`.

Triggers:

- Sidebar row: a `ContextMenuRoot` around the row, plus a quick-action button in the hover group next to `Rename` and `Delete`. It shows `Open beside` or `Move to tab` (`sessionQuickAction`, consistent with the menu) and runs that action directly, with no menu. The button stops click propagation so the row does not open the session.
- TopBar tab: a `ContextMenuRoot` around the tab button (`TopBar.tsx:495-510`), rendered through `render` so the button keeps its drag and middle-click handlers, its `aria-current` and its FRI-639 pane marker class (`PANE_MARKER_CLASS`, `:509`).

Event containment. The popup renders in a portal, but React events bubble through the React tree. The row's context menu portal is a React descendant of the row `div`, so a click or `Enter` on one of its items reaches the row's `onClick`, and the row would open the session after the action (`Move to tab` undone, `Rename` input blurred, `Delete` plus an open). Three guards close this:

- The row's `onClick` ignores an event whose target is outside the row's DOM: `if (!e.currentTarget.contains(e.target as Node)) return;`. A portaled menu item is never inside the row's DOM, while every real click on the row is. The TopBar tab button gets the same guard.
- `handleSidebarKeyDown` already guards dialogs for the same reason (BUG-16, `Sidebar.tsx:129-132`). It gains the same guard for `[role="menu"]`.
- The hover-letter listener (`Sidebar.tsx:80-113`) gains the menu guard too, so typeahead `d` or `r` inside the menu never deletes or renames a row.

The row no longer handles keys itself (D2), so no row key handler needs a guard.

Hover group visibility (right-click menu). The hover group is `hidden group-hover:flex`. Once the pointer enters the portaled popup, or the internal backdrop of a modal menu, the row loses `:hover` and the trigger would get `display:none`; the positioner tracks its anchor and the popup would jump. `SessionRow` keeps a `menuOpen` state: `true` from `onOpenChange(true)`, `false` only from `onOpenChangeComplete(false)`, after any exit animation, so the anchor keeps its box until the popup is gone. While it is true, the hover group renders `flex` and the row meta stays hidden, so the trigger keeps its box.

Focus after close. Invariant: after any menu closes, focus lands on one visible, deterministic target: the picked action's own target, else the row (sidebar) or the focused terminal (TopBar); never `body`.

Base UI 1.4.1 runs the close in this order (verified in the main checkout's `node_modules/@base-ui/react/esm`):

1. `forceUnmount` calls `onOpenChangeComplete(false)` synchronously, next to `setMounted(false)` (`utils/popups/popupStoreUtils.js:136-145`). Both updates land in the same React commit, so the popup is still in the DOM while the callback runs.
2. In that commit, the cleanup of a `useIsoLayoutEffect` in `FloatingFocusManager` (`floating-ui-react/components/FloatingFocusManager.js:376`) resolves `finalFocus` (`getReturnElement`, `:416-433`) and queues a microtask that focuses the return element. With an explicit element it focuses it whatever holds the focus at that moment (`:434-457`, the check at `:451`).

So an action that runs in `onOpenChangeComplete` runs before the focus return, and a ref `finalFocus` would then steal the focus from the action's target (the rename input would blur and close itself). The plan follows that order instead of fighting it. `SessionMenu` stores the picked item id in `pickedRef` on item click and clears it in `onOpenChange(true)`, never in `onOpenChangeComplete`, so `finalFocus` can still read it during the cleanup. Per surface:

- Sidebar: in `onOpenChangeComplete(false)`, first `rowRef.current?.focus()` synchronously (the popup is still in the DOM, so the focus leaves it for the row), then the picked action. `finalFocus` is a function: it returns `false` when the picked item owns its focus target (`rename`, `delete`, `open-beside`), and the row ref otherwise (`move-to-tab`, or no item). The row is always displayed and sits in the sidebar zone, so the zone root's `onKeyDown` gets the arrows and `Enter` again. The hover group is a bad target: once `menuOpen` turns false it can be `display:none`. The quick-action button follows the same rule: `Move to tab` focuses the row first, and `Open beside` hands focus to the new pane.
  - `Open beside` with room: the new pane's terminal, through D1 (its `focusActive()` runs in a rAF, after the microtask). With no room the row keeps the focus it got in the first step.
  - `Rename`: the Pencil steps (`setEditName`, `setEditing(true)`) run after the row took the focus; the `autoFocus` input mounts in that commit and keeps the focus, because `finalFocus` is `false`.
  - `Delete`: the confirm dialog opens synchronously (`swalConfirm`, `pendingDeletes.ts:233`) while the row holds the focus, so the dialog records the row and returns the focus there on Cancel.
  - `Move to tab`: stays on the row in zone `sidebar`; the row is focused in the first step and again by `finalFocus`. The user acted from the sidebar and keeps working there; the session they moved stays highlighted under the cursor. The TopBar sends the focus to the terminal instead, because its trigger is outside every zone.
- TopBar: `finalFocus` is always `false`. In `onOpenChangeComplete(false)`, after the action, or with no item picked, the zone becomes `terminal` and `focusActive()` runs in a rAF (`docs/patterns.md` §5.1). `Close tab` unmounts the trigger and `Move to tab` leaves the focus on a TopBar button outside every zone, so a return to the trigger would leave the keyboard dead.

Alternatives considered:

- Only a hover button, no right-click. Right-click is the gesture users try first on a tab.
- Pane actions in the TopBar only. The sidebar is where the user picks sessions, and it already holds the row actions.

### D6. Pane to tab and back

`Move to tab` calls `moveSessionToTabAction(sessionId)`: `closePaneAction(paneIndexOf(layout, sessionId))` when the session is in a pane and the layout has 2 or more panes, else nothing. FRI-639 guarantees the rest: the session stays a tab, the PTY stays alive, and a later show re-parents the same terminal.

The keyboard paths reuse FRI-639 entries: `leader u` (`close-pane`) moves the focused pane session to a tab, and `leader i` opens the next tab beside. A tab picked by the user goes beside with `Ctrl+Enter` on its sidebar row. So this change adds no registry entry and no new shadow.

Alternatives considered:

- A separate `move-pane-to-tab` entry. It would duplicate `leader u` with another key and label.
- `leader 1..9` to open session N beside, mirroring `Ctrl+1..9`. Reasonable later, but not needed for the asked move, and digits are a family worth a separate decision.

### Flow

```mermaid
flowchart TD
  G1["Sidebar row click / Enter"] --> P{openPlacement}
  G2["Ctrl+Enter, sidebar zone, session row selected"] --> SC["synthetic Ctrl+click on the row"] --> P
  G3["TopBar tab click"] --> P
  G4["Menu: Open beside"] --> B
  P -- focused --> F["replaceFocusedPaneAction"]
  P -- beside --> B["openInNewPaneAction"]
  B -- no-room --> T1["toast: No room for another pane"]
  M["Modal Enter / Ctrl+Enter"] --> N["addAndPlaceSessionAction"]
  N -- focused --> F
  N -- beside, room --> B
  N -- beside, no room --> F2["focused + toast: Opened in the focused pane"]
  MT["Menu: Move to tab / leader u"] --> C["closePaneAction"]
  F --> R["TerminalPane re-parents the session entry"]
  B --> R
  C --> R
```

## Risks / Trade-offs

- [`Ctrl+Enter` in the sidebar surprises a user who expects fullscreen] → It only applies with a session row selected in the sidebar zone. Fullscreen keeps working from every other zone and from a workspace row. `docs/patterns.md` documents the rule.
- [The synthetic click carries no real pointer data] → `SessionRow` reads only the modifier flags. `Enter` already uses `click()` the same way.
- [A portaled menu leaks clicks and keys into the row and the sidebar handlers] → The row and tab click handlers ignore targets outside their DOM, and both sidebar key handlers guard `[role="menu"]`, like the BUG-16 dialog guard. Walk steps 9.5 and 9.6 use the right-click menu.
- [The menu's focus return fights an item's focus move] → The order follows Base UI's real close sequence: row focus first, then the action, with `finalFocus` `false` for items that own their target. Walk 9.5 renames from both sidebar menus and types after `Close tab` and `Move to tab` from the TopBar.
- [Base UI menu keys in WebKitGTK] → Base UI reads `event.key` for menu navigation, the same way the Linear dropdowns do, which already work on WebKitGTK.
- [The TopBar tab becomes a context-menu trigger and loses drag] → The trigger renders the existing button through `render`, so its `draggable` and mouse handlers stay. Walk step 9.5 drags a tab after the change.
- [FRI-639 changes an action name during its build] → implementation.md lists the FRI-639 symbols this change uses. A rename there needs a matching edit here before this build starts.

## Migration Plan

Frontend only, no data migration. Build after FRI-639 lands in the batch branch. Rollback is a revert of the change; the FRI-639 shortcuts keep working without it.

## Open Questions

None blocking. Two reversible defaults to confirm in the walk: no new registry entry for the pane-to-tab move (D6), and the focused fallback for a new session created beside without room (D3).

## Revision 1: plan review round 1

Changes after the first plan review (verdict REVISE, 3 high, 3 medium, 2 low):

- D5, event containment (high): the hover button's menu is a React descendant of the row, so its item clicks reached the row's `onClick`. The row and tab click handlers now ignore targets outside their DOM, and walk 9.5/9.6 cover the right-click path.
- D5, hover group visibility (high): a `menuOpen` state keeps the hover group displayed while the right-click menu is open, so the anchor keeps its box.
- D5, focus after close (high): actions run in `onOpenChangeComplete(false)`; `finalFocus` per surface; `Rename` mounts its input after the menu is gone; every TopBar close ends in the terminal. Two new spec requirements state the focus targets.
- D2, one selection source (medium): the `Ctrl+Enter` branch uses the dispatcher's DOM selector, not `sidebarSelectedIdx`.
- D2, double activation (medium): `SessionRow` no longer handles `Enter`; the sidebar handler is the only key path.
- D3, modal buttons (medium): the suggestion chips and the remove-shell button take the `Ctrl+Enter` branch first, so it never adds or removes a shell.
- Tasks (low): walk and test steps for TopBar `Ctrl+click`, collapsed-sidebar `Ctrl+click`, the `continue` resume, and the no-room focus.
- D2 (low): the `NumpadEnter` justification now matches the registry, which maps `enter` to `Enter` only.

## Revision 2: plan review round 2

Changes after the second plan review (verdict REVISE; round-1 items confirmed; checked against the merged FRI-639 code):

- D5, sidebar focus (high): `finalFocus` is always the row's root element. `Move to tab`, a refused `Open beside`, a dismiss and a canceled `Delete` leave the focus on the row in zone `sidebar`; three new scenarios state it.
- D1, no-room click (medium): the zone becomes `sidebar` with the clicked row focused, the state the sidebar's mouse down already sets. The scenario was rewritten to match.
- D2, `Enter` source (low): plain `Enter` resolves its row through `[data-nav-selected='true']`, like `Ctrl+Enter`.
- D5, `menuOpen` (low): it turns false in `onOpenChangeComplete(false)`, after the exit animation.
- implementation.md (low): refreshed against the merged FRI-639 code; the TopBar trigger keeps `aria-current` and `PANE_MARKER_CLASS`.

## Revision 3: plan review round 3

Changes after the third plan review (verdict REVISE; round-2 items 2-5 confirmed; the last round allowed for this risk tier):

- D5, focus order (high): Base UI 1.4.1 calls `onOpenChangeComplete(false)` before its focus return (`popupStoreUtils.js:136-145`, `FloatingFocusManager.js:376`, `:416-457`), the inverse of what Revision 2 assumed. The sidebar now focuses the row synchronously first, then runs the action; `finalFocus` returns `false` for `rename`, `delete` and `open-beside`, and the row otherwise; the picked id is cleared in `onOpenChange(true)`. The focus invariant is stated at the top of "Focus after close".
- TopBar key (low): `key={tabId}` moves to the `ContextMenuRoot`, the new top element of the map; every other prop stays on the button passed through `render`.
