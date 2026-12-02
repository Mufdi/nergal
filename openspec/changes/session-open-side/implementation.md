# Implementation Plan: session-open-side

> Grounded in current codebase, symbols verified 2026-12-01 on `mufdidev/fri-640-641-plan` e048c851, which holds the merged FRI-639 build. FRI-639 symbols below are real code, cited by `path:line`.

## Verified codebase facts (do not re-assume)

Sidebar (`src/components/layout/Sidebar.tsx`):

- The hover-letter listener runs at window capture, bails on any modifier and on inputs, then clicks `[aria-label="Delete"]` or `[aria-label="Rename"]` inside the hovered row, or the selected row when the zone is `sidebar` (`:80-113`). It has no guard for a menu.
- `focusZone("sidebar")` sets `data-nav-selected` on the first row in the DOM and never writes `sidebarSelectedIdxAtom` (`src/stores/shortcuts.ts:235-243`, inside `focusZone` at `:216`), so the atom index and the highlighted row can differ.
- The registry maps `enter` to `Enter` only (`src/lib/keymap.ts:21`); `Ctrl+NumpadEnter` never matched `fullscreen-terminal`.
- `handleSidebarKeyDown` bails on `ctrlKey`, `altKey` or `shiftKey` first (`:126`), skips inputs (`:128`), skips targets inside `[role="dialog"]` because portaled React events bubble through the React tree (BUG-16, `:129-132`), resolves `selectedItem` from `items[sidebarSelectedIdx]` (`:139-140`), and clicks it on `Enter` (`:154-157`). The zone root is the `div` with `data-focus-zone="sidebar"` and `onMouseDown={handleSidebarFocus}` (`:161`); `handleSidebarFocus` sets the zone to `sidebar` on every mouse down inside it (`:71-75`). A row is `tabIndex={0}`, so a mouse down also gives it DOM focus.
- `useSessionActions` holds rename and delete for the expanded and collapsed sidebar (`:214-247`).
- Collapsed sidebar icon click: `onClick={() => setActiveSessionId(s.id)}` (`:278`).
- `handleSessionClick(session)`: transcript tab for a `completed` session (`:597-600`), `continue` launch mode when not fresh and no terminal (`:606-608`), `setActiveSessionId` (`:609`), zone `terminal` and `focusActive` in a rAF (`:610-611`).
- `spawnSession(workspaceId, sessionName, agentId, launchOptions, envShells)` invokes `create_session`, seeds env shells, then `addAndActivateSession(session)`, zone `terminal`, `focusActive` (`:614-648`, activation at `:641`).
- `SessionRow` is rendered with `onSelect={() => handleSessionClick(s)}`, `onRename`, `onDelete` (`:861-870`). `AgentPickerModal` is mounted with `onPick={(agentId, launchOptions, envShells) => ...spawnSession(...)}` (`:940-955`).
- `confirm` is imported as `swalConfirm` from `@/lib/confirm` (`:5`); `@/lib/swal` no longer exists (`docs/patterns.md` §5.3).

`SessionRow` (`src/components/session/SessionRow.tsx`):

- Props `session`, `workspace`, `isActive`, `shortcutNumber`, `onSelect`, `onRename`, `onDelete` (`:37-45`). Root `div` `role="button"`, `data-nav-item`, `onClick={onSelect}`, `onKeyDown` Enter calls `onSelect` (`:84-95`). No `data-session-id` today.
- Inline rename state `editing` / `editName` (`:56-57`); the Pencil button sets both (`:194`).
- Hover actions in `hidden group-hover:flex`: Rename and Delete buttons with `aria-label` (`:187-218`). Delete shows only when `canDeleteSession(session, workspace)` (`:202`, `src/lib/sessionDelete.ts:3`).

`AgentPickerModal` (`src/components/session/AgentPickerModal.tsx`):

- `onPick(agentId, launchOptions, envShells)` (`:29-33`). `commit(idx)` validates, builds the options, calls `onPick` and closes (`:222-245`).
- `handleKeyDown` on the container: `Space`/`Enter` on the add-shell row adds a shell (`:271-276`), `Enter` commits (`:277-281`), digits `1-9` commit on the agent row (`:282-289`). None reads `ctrlKey`.
- Other commit paths: card double click (`:364`), startup-command input `Enter` (`:440-444`), env cwd `Enter` (`:574-577`), env command `Enter` (`:620-623`).
- Two buttons handle `Enter` locally and stop propagation without reading `ctrlKey`: the suggestion chips add a shell (`onKeyDown` `:487-510`, `Enter` at `:504-509`), and the remove-shell button deletes a shell row (`onKeyDown` `:655-666`, `Enter` at `:660-665`).
- `KeyHints` lists `Enter · create` (`:690-699`). `KeyHints` renders `keys` as text in a `<kbd>` (`src/components/ui/KeyHints.tsx`).

TopBar (`src/components/layout/TopBar.tsx`):

- `handleSelectTab(id)` sets the active session (`:387-389`). `handleMiddleClick` (`:412`). Tab strip map (`:484`); `paneMarker = paneTabMarker(tabId, paneLayout)` (`:488`). Each tab is a `draggable` `<button>` (`:495-510`) with `aria-current` for the focused pane (`:498`), `onClick={() => handleSelectTab(tabId)}` (`:499`), `onMouseDown={(e) => handleMiddleClick(tabId, e)}` (`:500`), drag handlers (`:501-504`), and a class string ending in `PANE_MARKER_CLASS[paneMarker ?? "none"]` (`:509`; the map is at `:223-226`).
- `softCloseSessionAction(sessionId)` (`src/stores/sessionTabs.ts:91`).

Keyboard dispatcher (`src/hooks/useKeyboardShortcuts.ts`):

- Window-capture `keydown` (`:377`). Returns early while `[data-slot="dialog-content"]` exists (`:260-261`), so a modal owns `Ctrl+Enter`.
- `inNonTerminalField` covers inputs, textareas, CodeMirror, contenteditable and the worktree gate, outside the terminal zone (`:281-287`). `fullscreen-terminal` returns without `preventDefault` when it is true (`:351`), so the event continues to React handlers.
- Registry match by `e.code` and exact modifiers (`:308-316`). `fullscreen-terminal` is `ctrl+enter` (`src/stores/shortcuts.ts:741-747`); it flips `terminalFullscreenAtom` (`src/stores/layout.ts:68`).

Session activation (`src/stores/sessionActivation.ts:10-24`): adds the session to its workspace, expands the workspace, adds the id to `freshSessionsAtom`, sets `activeSessionIdAtom`. Test file `src/stores/sessionActivation.test.ts` exists.

Menu primitives:

- No menu or context menu exists in `src/` (no `onContextMenu`, no `@base-ui/react/menu` import). `docs/design.md` §7.2 (`:692-700`) asks for `src/components/ui/dropdown-menu.tsx` on `@base-ui/react/menu`.
- `@base-ui/react` 1.4.1 is installed. `context-menu/index.parts` exports `Root`, `Trigger` and re-exports the `menu` parts (`Portal`, `Positioner`, `Popup`, `Item`, `Separator`, ...).
- Base UI 1.4.1 (main checkout `node_modules`): `Menu.Popup` takes `finalFocus?: boolean | RefObject<HTMLElement | null> | ((closeType) => boolean | HTMLElement | null | void)` (`menu/popup/MenuPopup.d.ts:28`); `Menu.Root` takes `modal` (default `true`), `onOpenChange` and `onOpenChangeComplete(open)` (`menu/root/MenuRoot.d.ts:44-52`).
- Base UI 1.4.1 close order: `forceUnmount` calls `onOpenChangeComplete(false)` synchronously next to `setMounted(false)`, in one commit, with the popup still in the DOM (`esm/utils/popups/popupStoreUtils.js:136-145`). The `FloatingFocusManager` layout-effect cleanup (`esm/floating-ui-react/components/FloatingFocusManager.js:376`) then resolves `finalFocus` (`getReturnElement`, `:416-433`) and focuses an explicit return element in a queued microtask regardless of the current focus (`:434-457`, `:451`).
- `confirmAndDeleteSession` calls `swalConfirm` synchronously (`src/stores/pendingDeletes.ts:233`).
- Portaled popups still bubble React events through the React tree: the reason for the BUG-16 dialog guard (`Sidebar.tsx:129-132`). A `MenuRoot` rendered inside the row `div` makes its items React descendants of the row.
- `src/components/ui/select.tsx` is the house pattern for a Base UI popup: `Portal` > `Positioner sideOffset={4} className="z-[60] outline-none"` > `Popup` (`:86-94`).
- Tooltips use `Tooltip` under a `TooltipProvider delay={0}` (`docs/patterns.md` §6); `SessionRow` sits under the sidebar's provider.

Tests: vitest runs `src/**/*.test.ts` in the node environment (`vitest.config.ts`), so pure helpers and Jotai store actions are testable; components are covered by the walk.

FRI-639 symbols used (merged):

- `paneLayoutAtom` (`src/stores/workspace.ts:90`), `activeSessionIdAtom` (`:94`), `paneCountAtom` (`:98`).
- Pure helpers in `src/lib/paneLayout.ts`: `paneIndexOf(layout, sessionId)` (`:42`), `openPaneBeside(layout, sessionId, capacity)` (`:68`) returning `{ layout, result: OpenPaneResult }` (`:16`), `MIN_PANE_COLS` (`:25`).
- Store actions in `src/stores/panes.ts`: `openInNewPaneAction({ sessionId, capacity })` (`:34-49`; returns the result and pushes the `No room for another pane` toast on `"no-room"`), `replaceFocusedPaneAction(sessionId)` (`:51-53`), `closePaneAction(index)` (`:55-57`), all through `commitLayout`.
- `measurePaneCapacity()` (`src/components/terminal/paneRoom.ts:4-8`; returns 1 without `[data-pane-row]`).
- Shortcut entries `open-tab-in-pane` (`leader i`, `src/stores/shortcuts.ts:518`) and `close-pane` (`leader u`, `:519`).

## Execution order

1. `src/lib/sessionOpenIntent.ts` + tests: `openPlacement`, `ctrlEnterOwner`, `sessionMenuItems`.
2. `src/stores/sessionPlacement.ts` + tests: `openSessionAction`, `addAndPlaceSessionAction`, `moveSessionToTabAction`.
3. `src/components/ui/dropdown-menu.tsx` and `src/components/session/SessionMenu.tsx`.
4. `src/components/session/SessionRow.tsx` and `src/components/layout/Sidebar.tsx`.
5. `src/hooks/useKeyboardShortcuts.ts`: the `ctrlEnterOwner` yield.
6. `src/components/session/AgentPickerModal.tsx` and the `spawnSession` placement.
7. `src/components/layout/TopBar.tsx`.
8. `docs/patterns.md` and `docs/design.md`.

## Plan

### 1. Pure helpers — `src/lib/sessionOpenIntent.ts`

- `type SessionPlacement = "focused" | "beside"`.
- `openPlacement({ ctrlKey, shiftKey, altKey, metaKey })`: `"beside"` only for `ctrlKey && !shiftKey && !altKey && !metaKey`.
- `ctrlEnterOwner({ inNonTerminalField, inSidebarZone, sidebarSessionSelected })`: `"field"` when `inNonTerminalField`; `"sidebar"` when `inSidebarZone && sidebarSessionSelected`; else `"fullscreen"`.
- `SIDEBAR_SELECTED_SESSION_SELECTOR = "[data-nav-selected='true'][data-session-id]"`: the one selector for the highlighted session row, used by the dispatcher (under `[data-focus-zone='sidebar']`) and by `handleSidebarKeyDown` (under its zone root).
- `sessionMenuItems({ surface: "sidebar" | "topbar", inPane, paneCount, completed, canDelete })`: ordered ids from the spec table: `open-beside` (not in a pane, not completed), `move-to-tab` (in a pane, `paneCount >= 2`), then `rename` and `delete` (sidebar; delete only when `canDelete`) or `close-tab` (topbar).
- `MENU_LABELS`: `Open beside`, `Move to tab`, `Rename`, `Delete`, `Close tab`.

### 2. Store actions — `src/stores/sessionPlacement.ts`

None calls `terminalService`. Capacity comes from the caller.

- `openSessionAction({ sessionId, placement, capacity })`: `focused` → `replaceFocusedPaneAction(sessionId)`, returns `"focused"`; `beside` → returns the result of `openInNewPaneAction({ sessionId, capacity })`.
- `addAndPlaceSessionAction({ session, placement, capacity })`: the add, expand and fresh steps of `addAndActivateSessionAtom` (`sessionActivation.ts:11-22`), then: `focused` → `set(activeSessionIdAtom, session.id)`; `beside` → when `openPaneBeside(get(paneLayoutAtom), session.id, capacity).result === "no-room"`, `set(activeSessionIdAtom, session.id)` and push the info toast `No room for another pane` / `Opened in the focused pane. Each pane needs at least 60 columns.` through `toastsAtom`; otherwise `openInNewPaneAction`. Extract the shared add/expand/fresh steps into one internal function used by both atoms, so `addAndActivateSessionAtom` keeps its behavior and its test.
- `moveSessionToTabAction(sessionId)`: read the layout; when `paneIndexOf >= 0` and the pane count is 2 or more, `closePaneAction(index)`; else nothing. Returns whether a pane closed.

### 3. Menu primitive and session menu

- `src/components/ui/dropdown-menu.tsx`: `MenuRoot` / `MenuTrigger` (from `@base-ui/react/menu`), `ContextMenuRoot` / `ContextMenuTrigger` (from `@base-ui/react/context-menu`), `MenuContent` (`Portal` > `Positioner sideOffset={4}` `z-[60]` > `Popup` with `rounded-md border border-border bg-card py-1 shadow-lg outline-none`, plus `data-slot="menu-content"`), `MenuItem` (`flex items-center gap-2 px-2 py-1 text-[11px] cursor-pointer outline-none data-highlighted:bg-secondary data-highlighted:text-foreground`, a `destructive` variant with `text-red-400`), `MenuSeparator`. Follow the `select.tsx` file structure.
- `src/components/session/SessionMenu.tsx`: props `session`, `surface`, `canDelete`, callbacks `onOpenBeside`, `onMoveToTab`, `onRename?`, `onDelete?`, `onCloseTab?`, `onClosed?` (TopBar: runs after every close). Reads `paneLayoutAtom` for `inPane` and the pane count, calls `sessionMenuItems`, renders one `MenuItem` per id. Item text is the label only; `Open beside` shows a muted `Ctrl+click` hint on the right.
  - An item click only stores its id in `pickedRef`; the menu closes. `onOpenChange(true)` clears `pickedRef`; `onOpenChangeComplete(false)` never clears it, because `finalFocus` reads it later, in the `FloatingFocusManager` cleanup (design D5).
  - `onOpenChangeComplete(false)`, sidebar: first `rowRef.current?.focus()` synchronously (the popup is still in the DOM), then the stored action. TopBar: the stored action, then `onClosed`.
  - `finalFocus`: sidebar, a function `() => (OWNS_FOCUS.has(pickedRef.current) ? false : rowRef.current)` with `OWNS_FOCUS = { "rename", "delete", "open-beside" }` (`rowRef` passed by `SessionRow`); TopBar `false`. Base UI focuses an explicit return element in a microtask after `onOpenChangeComplete` (`popupStoreUtils.js:136-145`, `FloatingFocusManager.js:376`, `:416-457`), so a ref here would steal the focus from the rename input or the confirm.
  - The roots (`ContextMenuRoot` for right-click) live in `SessionRow` and `TopBar`; `SessionMenu` renders the `MenuContent` and wires `onOpenChangeComplete` through a prop the root passes, or `SessionMenu` exports a small `useSessionMenu()` hook returning `{ pickedRef, onOpenChangeComplete, finalFocus }`. Pick one at build; the behavior above is the contract.

### 4. Sidebar and `SessionRow`

- `SessionRow`: new props `onOpenBeside`, `onMoveToTab`. Root gets `data-session-id={session.id}`.
  - `onClick={(e) => { if (!e.currentTarget.contains(e.target as Node)) return; openPlacement(e) === "beside" ? onOpenBeside() : onSelect(); }}`. The `contains` check drops clicks that bubble through the React tree from a portaled menu item.
  - Remove the row's `onKeyDown` (`:89`). `handleSidebarKeyDown` handles `Enter` and `Ctrl+Enter` on the highlighted row; two key paths would open two sessions on one `Ctrl+Enter`.
  - Wrap the root in `ContextMenuRoot` with the root `div` as `ContextMenuTrigger` (`render`), and put `SessionMenu` (`surface="sidebar"`) in it.
  - Add a hover button beside `Rename` and `Delete` from `sessionQuickAction` (walk 3 replaced the earlier `Session actions` menu button): `Columns2` or `PanelTop` icon at `size-2.5`, the row's hover-button classes, `aria-label` and `Tooltip` equal to the action label; it stops click propagation and runs `onOpenBeside`, or `onMoveToTab` after focusing the row. It is hidden when the action is null.
  - `menuOpen` state: `true` from `onOpenChange(true)` of either root, `false` only from `onOpenChangeComplete(false)`, so the hover group keeps its box through any exit animation. While true, the hover group (`:187`) renders `flex` instead of `hidden group-hover:flex`, and the meta span (`:175`) stays hidden, so the trigger keeps its box under a portaled popup.
  - `rowRef` on the root `div`, passed to `SessionMenu`: focused synchronously first in `onOpenChangeComplete(false)`, and returned by `finalFocus` for `Move to tab` and a dismiss. After `Move to tab`, a dismiss (also `Escape` on the hover menu with the pointer away), a refused `Open beside` or a canceled `Delete`, the row holds the focus and the zone stays `sidebar`, so `handleSidebarKeyDown` gets the next arrow.
  - Menu `Rename` runs the Pencil steps (`setEditName(session.name)`, `setEditing(true)`) after the row took the focus; the `autoFocus` input mounts in that commit and keeps the focus because `finalFocus` is `false`. Menu `Delete` runs `onDelete()` after the row took the focus; `swalConfirm` opens synchronously (`src/stores/pendingDeletes.ts:233`), records the row, and returns the focus there on Cancel.
- `Sidebar.tsx`:
  - `handleSessionClick(session, placement = "focused")`: keep `:597-608`; then `openSessionAction({ sessionId, placement, capacity: measurePaneCapacity() })`; on `"no-room"` return before the focus lines; else keep `:610-611`. For a click, `"no-room"` leaves zone `sidebar` with the clicked row focused, the state `handleSidebarFocus` and the mouse down already set; nothing restores the previous zone.
  - Pass `onOpenBeside={() => handleSessionClick(s, "beside")}` and `onMoveToTab={() => moveSessionToTab(s.id)}` to `SessionRow` (`:861-870`).
  - Collapsed icon (`:278`): `onClick={(e) => openPlacement(e) === "beside" ? openSession({ sessionId: s.id, placement: "beside", capacity: measurePaneCapacity() }) : setActiveSessionId(s.id)}`.
  - `handleSidebarKeyDown`: add `if (target?.closest('[role="menu"]')) return;` next to the dialog guard. New order: the input guard (`:128`), the dialog guard, the menu guard, the `Ctrl+Enter` branch, then the modifier bail (`:126`) and the rest. The `Ctrl+Enter` branch: when `e.ctrlKey && !e.shiftKey && !e.altKey && !e.metaKey && (e.code === "Enter" || e.code === "NumpadEnter")`, read `row = container.querySelector<HTMLElement>(SIDEBAR_SELECTED_SESSION_SELECTOR)` (the dispatcher's selector, not `items[sidebarSelectedIdx]`); when found, `preventDefault()` and `row.dispatchEvent(new MouseEvent("click", { bubbles: true, ctrlKey: true }))`.
  - The plain `Enter` branch (`:154-157`) resolves its row the same way, `container.querySelector<HTMLElement>("[data-nav-selected='true']")` (any nav row, so a workspace row still toggles), instead of `selectedItem`. Arrows keep using `sidebarSelectedIdx`.
  - Hover-letter listener (`:80-113`): return when `target?.closest('[role="menu"]')`.
  - `spawnSession(..., placement = "focused")`: replace `addAndActivateSession(session)` (`:641`) with `addAndPlaceSession({ session, placement, capacity: measurePaneCapacity() })`. The modal mount (`:949-953`) forwards the fourth `onPick` argument.

### 5. Dispatcher yield — `src/hooks/useKeyboardShortcuts.ts`

Next to `inNonTerminalField` (`:281-287`), compute `inSidebarZone = !!target?.closest("[data-focus-zone='sidebar']")` and `sidebarSessionSelected = !!document.querySelector(`[data-focus-zone='sidebar'] ${SIDEBAR_SELECTED_SESSION_SELECTOR}`)`. Replace the check at `:351` with `if (action.id === "fullscreen-terminal" && ctrlEnterOwner({ inNonTerminalField, inSidebarZone, sidebarSessionSelected }) !== "fullscreen") return;`.

### 6. New-session modal

- `AgentPickerModal`: `onPick` gains `placement: SessionPlacement` (`:29-33`). `commit(idx, placement = "focused")` passes it (`:243`). In `handleKeyDown`, before the add-shell branch (`:271`), a `Ctrl+Enter` branch (`e.key === "Enter" && openPlacement(e) === "beside"`) commits beside with `preventDefault` + `stopPropagation`. The three input `Enter` branches (`:440-444`, `:574-577`, `:620-623`) pass `openPlacement(e)`. The suggestion chip `onKeyDown` (`:487-510`) and the remove-shell button `onKeyDown` (`:655-666`) get the same `Ctrl+Enter` branch as their first check (`preventDefault`, `stopPropagation`, `commit(selectedIdx, "beside")`), so `Ctrl+Enter` there never adds a shell nor removes a row. The double click (`:364`) and the digits stay `focused`.
- `KeyHints` (`:690-699`): add `{ keys: "Ctrl+Enter", label: "create beside" }` after `Enter · create`.

### 7. TopBar

- Tab `onClick` (`:499`): ignore a target outside the button's DOM (same `contains` guard as `SessionRow`); then `openPlacement(e) === "beside"` → `openSession({ sessionId: tabId, placement: "beside", capacity: measurePaneCapacity() })` and, unless the result is `"no-room"`, zone `terminal` + `focusActive()` in a rAF; else `handleSelectTab(tabId)`.
- Wrap the tab `<button>` (`:495-510`) in `ContextMenuRoot` with the button as `ContextMenuTrigger` (`render`). `key={tabId}` (`:496`) moves to `ContextMenuRoot`, now the top element of the `map`; left on the button, React would reconcile the tabs by index and a drag reorder would pair each menu root with another tab. Every other prop stays on the button passed through `render`: `draggable`, `aria-current` (`:498`), the click, mouse-down and drag handlers, and the full class string including `PANE_MARKER_CLASS[paneMarker ?? "none"]` (`:509`). `SessionMenu` with `surface="topbar"`, `onCloseTab={() => softCloseSession(tabId)}`. `finalFocus={false}`. `onClosed` runs after every close, with or without a picked item: set the zone to `terminal` and call `focusActive()` in a rAF (`docs/patterns.md` §5.1). `Close tab` unmounts the trigger and `Move to tab` leaves the focus on a button outside every zone, so the terminal is the only valid target.

### 8. Docs

- `docs/patterns.md` §1.6: one line on the open placement: plain click or `Enter` opens in the focused pane, `Ctrl+click` or `Ctrl+Enter` opens beside; `Ctrl+Enter` in the sidebar zone with a session row selected opens beside instead of fullscreen. §1.3 mentions `leader u` as the pane-to-tab move.
- `docs/design.md` §7.2: replace the gap with the `dropdown-menu.tsx` primitive and its surface classes; list `SessionMenu` as its first user.
- Never touch `docs/shortcuts.md`.

## Per-phase risk

- [Step 2: a new session created beside is hidden on no room] → The pre-check uses the same pure helper as the action, so it cannot disagree with it. A store test covers the fallback.
- [Step 4: the menu leaks clicks, `Enter`, `d` or `r` into the row or the sidebar] → The row and tab click handlers ignore targets outside their DOM; both sidebar key handlers guard `[role="menu"]`; the row has no key handler. Walk 9.5 and 9.6 use the right-click menu.
- [Step 4: the menu's focus return fights the action, or lands on `body`] → The sidebar focuses the row synchronously in `onOpenChangeComplete(false)`, then runs the action; `finalFocus` is `false` for items that own their target and the row otherwise; the TopBar sends the focus to the terminal. Walk 9.5 covers rename from the sidebar menu, `Move to tab`, `Delete` → Cancel and a menu `Escape` followed by arrows, and typing after TopBar `Close tab` and `Move to tab`.
- [Step 4: the hover group vanishes under the open right-click menu] → `menuOpen` keeps the hover group displayed. Walk 9.5 moves the pointer onto the open menu.
- [Step 4: the quick-action button also opens the session] → The button stops click propagation. Walk 8d.3.
- [Step 4: moving the input and dialog guards above the modifier bail changes a path] → The guards only return early, so a modified key that used to bail still does nothing. Today's `Enter` and arrows keep their order.
- [Step 5: `Ctrl+Enter` yields with a stale selection] → `data-nav-selected` can persist after the user leaves the sidebar, but the yield also needs the event target inside the sidebar zone. Walk 9.3 presses `Ctrl+Enter` in the terminal after a sidebar selection.
- [Step 7: the context-menu trigger breaks tab drag, middle-click or the pane marker] → Render the existing button through `render` with all its props, `aria-current` and `PANE_MARKER_CLASS` included. Walk 9.5.
- [FRI-639 follow-up fixes move a symbol] → Re-check the "FRI-639 symbols used" list against `src/stores/panes.ts` and `src/lib/paneLayout.ts` before step 2.

## Verification

- `cd src-tauri && cargo clippy -- -D warnings && cargo test` (no Rust change; stays green).
- `npx tsc --noEmit` and `pnpm test`.
- Format check of touched files only; never a bare `cargo fmt`.
- Manual walk: `tasks.md` group 9.
