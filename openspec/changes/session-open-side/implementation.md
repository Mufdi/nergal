# Implementation Plan: session-open-side

> Grounded in current codebase, symbols verified 2026-12-01 on `mufdidev/fri-639-panes` 43b03cc2 (same source tree as main a65b7e9c). FRI-639 symbols are planned, not built yet: they come from `openspec/changes/session-panes/implementation.md` and are marked "(FRI-639)". Build this change after FRI-639.

## Verified codebase facts (do not re-assume)

Sidebar (`src/components/layout/Sidebar.tsx`):

- The hover-letter listener runs at window capture, bails on any modifier and on inputs, then clicks `[aria-label="Delete"]` or `[aria-label="Rename"]` inside the hovered row, or the selected row when the zone is `sidebar` (`:80-113`). It has no guard for a menu.
- `handleSidebarKeyDown` bails on `ctrlKey`, `altKey` or `shiftKey` first (`:126`), skips inputs (`:128`), skips targets inside `[role="dialog"]` because portaled React events bubble through the React tree (BUG-16, `:129-132`), and clicks the selected `[data-nav-item]` on `Enter` (`:154-157`). The zone root is the `div` with `data-focus-zone="sidebar"` (`:161`).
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
- `KeyHints` lists `Enter · create` (`:690-699`). `KeyHints` renders `keys` as text in a `<kbd>` (`src/components/ui/KeyHints.tsx`).

TopBar (`src/components/layout/TopBar.tsx`):

- `handleSelectTab(id)` sets the active session (`:378-380`). `handleMiddleClick` (`:403`). Tab strip map (`:475`); each tab is a `draggable` `<button>` with `onClick={() => handleSelectTab(tabId)}` and `onMouseDown={(e) => handleMiddleClick(tabId, e)}` (`:484-498`).
- `softCloseSessionAction(sessionId)` (`src/stores/sessionTabs.ts:91`).

Keyboard dispatcher (`src/hooks/useKeyboardShortcuts.ts`):

- Window-capture `keydown` (`:377`). Returns early while `[data-slot="dialog-content"]` exists (`:260-261`), so a modal owns `Ctrl+Enter`.
- `inNonTerminalField` covers inputs, textareas, CodeMirror, contenteditable and the worktree gate, outside the terminal zone (`:281-287`). `fullscreen-terminal` returns without `preventDefault` when it is true (`:351`), so the event continues to React handlers.
- Registry match by `e.code` and exact modifiers (`:308-316`). `fullscreen-terminal` is `ctrl+enter` (`src/stores/shortcuts.ts:704-710`); it flips `terminalFullscreenAtom` (`src/stores/layout.ts:68`).

Session activation (`src/stores/sessionActivation.ts:10-24`): adds the session to its workspace, expands the workspace, adds the id to `freshSessionsAtom`, sets `activeSessionIdAtom`. Test file `src/stores/sessionActivation.test.ts` exists.

Menu primitives:

- No menu or context menu exists in `src/` (no `onContextMenu`, no `@base-ui/react/menu` import). `docs/design.md` §7.2 (`:692-700`) asks for `src/components/ui/dropdown-menu.tsx` on `@base-ui/react/menu`.
- `@base-ui/react` 1.4.1 is installed. `context-menu/index.parts` exports `Root`, `Trigger` and re-exports the `menu` parts (`Portal`, `Positioner`, `Popup`, `Item`, `Separator`, ...).
- `src/components/ui/select.tsx` is the house pattern for a Base UI popup: `Portal` > `Positioner sideOffset={4} className="z-[60] outline-none"` > `Popup` (`:86-94`).
- Tooltips use `Tooltip` under a `TooltipProvider delay={0}` (`docs/patterns.md` §6); `SessionRow` sits under the sidebar's provider.

Tests: vitest runs `src/**/*.test.ts` in the node environment (`vitest.config.ts`), so pure helpers and Jotai store actions are testable; components are covered by the walk.

FRI-639 symbols used (planned in `openspec/changes/session-panes/implementation.md`):

- `paneLayoutAtom`, `paneCountAtom` in `src/stores/workspace.ts`.
- Pure helpers in `src/lib/paneLayout.ts`: `paneIndexOf(layout, sessionId)`, `openPaneBeside(layout, sessionId, capacity)` returning `{ layout, result: "focused" | "filled" | "opened" | "no-room" }`.
- Store actions in `src/stores/panes.ts`: `openInNewPaneAction({ sessionId, capacity })` (returns the result, pushes the `No room for another pane` toast on `"no-room"`), `replaceFocusedPaneAction(sessionId)`, `closePaneAction(index)`.
- `measurePaneCapacity()` in `src/components/terminal/paneRoom.ts` (DOM read; returns 1 without the pane row).
- Shortcut entries `close-pane` (`leader u`) and `open-tab-in-pane` (`leader i`) in `src/stores/shortcuts.ts`.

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
- `sessionMenuItems({ surface: "sidebar" | "topbar", inPane, paneCount, completed, canDelete })`: ordered ids from the spec table: `open-beside` (not in a pane, not completed), `move-to-tab` (in a pane, `paneCount >= 2`), then `rename` and `delete` (sidebar; delete only when `canDelete`) or `close-tab` (topbar).
- `MENU_LABELS`: `Open beside`, `Move to tab`, `Rename`, `Delete`, `Close tab`.

### 2. Store actions — `src/stores/sessionPlacement.ts`

None calls `terminalService`. Capacity comes from the caller.

- `openSessionAction({ sessionId, placement, capacity })`: `focused` → `replaceFocusedPaneAction(sessionId)`, returns `"focused"`; `beside` → returns the result of `openInNewPaneAction({ sessionId, capacity })`.
- `addAndPlaceSessionAction({ session, placement, capacity })`: the add, expand and fresh steps of `addAndActivateSessionAtom` (`sessionActivation.ts:11-22`), then: `focused` → `set(activeSessionIdAtom, session.id)`; `beside` → when `openPaneBeside(get(paneLayoutAtom), session.id, capacity).result === "no-room"`, `set(activeSessionIdAtom, session.id)` and push the info toast `No room for another pane` / `Opened in the focused pane. Each pane needs at least 60 columns.` through `toastsAtom`; otherwise `openInNewPaneAction`. Extract the shared add/expand/fresh steps into one internal function used by both atoms, so `addAndActivateSessionAtom` keeps its behavior and its test.
- `moveSessionToTabAction(sessionId)`: read the layout; when `paneIndexOf >= 0` and the pane count is 2 or more, `closePaneAction(index)`; else nothing. Returns whether a pane closed.

### 3. Menu primitive and session menu

- `src/components/ui/dropdown-menu.tsx`: `MenuRoot` / `MenuTrigger` (from `@base-ui/react/menu`), `ContextMenuRoot` / `ContextMenuTrigger` (from `@base-ui/react/context-menu`), `MenuContent` (`Portal` > `Positioner sideOffset={4}` `z-[60]` > `Popup` with `rounded-md border border-border bg-card py-1 shadow-lg outline-none`, plus `data-slot="menu-content"`), `MenuItem` (`flex items-center gap-2 px-2 py-1 text-[11px] cursor-pointer outline-none data-highlighted:bg-secondary data-highlighted:text-foreground`, a `destructive` variant with `text-red-400`), `MenuSeparator`. Follow the `select.tsx` file structure.
- `src/components/session/SessionMenu.tsx`: props `session`, `surface`, `canDelete`, callbacks `onOpenBeside`, `onMoveToTab`, `onRename?`, `onDelete?`, `onCloseTab?`. Reads `paneLayoutAtom` for `inPane` and the pane count, calls `sessionMenuItems`, renders one `MenuItem` per id. Item text is the label only; `Open beside` shows a muted `Ctrl+click` hint on the right.

### 4. Sidebar and `SessionRow`

- `SessionRow`: new props `onOpenBeside`, `onMoveToTab`. Root gets `data-session-id={session.id}`. `onClick={(e) => openPlacement(e) === "beside" ? onOpenBeside() : onSelect()}`. Its own `onKeyDown` Enter does the same with the key event's modifiers. Wrap the root in `ContextMenuRoot` with the root `div` as `ContextMenuTrigger` (`render`), and put `SessionMenu` (`surface="sidebar"`) in it. Add a third hover button with `aria-label="Session actions"`, a `MoreHorizontal` icon at `size-2.5`, the row's hover-button classes, and a `Tooltip` `Session actions`; it is a `MenuTrigger` and stops click propagation. `Rename` in the menu runs the Pencil steps (`setEditName(session.name)`, `setEditing(true)`).
- `Sidebar.tsx`:
  - `handleSessionClick(session, placement = "focused")`: keep `:597-608`; then `openSessionAction({ sessionId, placement, capacity: measurePaneCapacity() })`; on `"no-room"` return before the focus lines; else keep `:610-611`.
  - Pass `onOpenBeside={() => handleSessionClick(s, "beside")}` and `onMoveToTab={() => moveSessionToTab(s.id)}` to `SessionRow` (`:861-870`).
  - Collapsed icon (`:278`): `onClick={(e) => openPlacement(e) === "beside" ? openSession({ sessionId: s.id, placement: "beside", capacity: measurePaneCapacity() }) : setActiveSessionId(s.id)}`.
  - `handleSidebarKeyDown`: add `if (target?.closest('[role="menu"]')) return;` next to the dialog guard. New order: the input guard (`:128`), the dialog guard, the menu guard, the `Ctrl+Enter` branch, then the modifier bail (`:126`) and the rest. The `Ctrl+Enter` branch: `e.ctrlKey && !e.shiftKey && !e.altKey && !e.metaKey && (e.code === "Enter" || e.code === "NumpadEnter") && selectedItem?.dataset.sessionId` → `preventDefault()` and `selectedItem.dispatchEvent(new MouseEvent("click", { bubbles: true, ctrlKey: true }))`.
  - Hover-letter listener (`:80-113`): return when `target?.closest('[role="menu"]')`.
  - `spawnSession(..., placement = "focused")`: replace `addAndActivateSession(session)` (`:641`) with `addAndPlaceSession({ session, placement, capacity: measurePaneCapacity() })`. The modal mount (`:949-953`) forwards the fourth `onPick` argument.

### 5. Dispatcher yield — `src/hooks/useKeyboardShortcuts.ts`

Next to `inNonTerminalField` (`:281-287`), compute `inSidebarZone = !!target?.closest("[data-focus-zone='sidebar']")` and `sidebarSessionSelected = !!document.querySelector("[data-focus-zone='sidebar'] [data-nav-selected='true'][data-session-id]")`. Replace the check at `:351` with `if (action.id === "fullscreen-terminal" && ctrlEnterOwner({ inNonTerminalField, inSidebarZone, sidebarSessionSelected }) !== "fullscreen") return;`.

### 6. New-session modal

- `AgentPickerModal`: `onPick` gains `placement: SessionPlacement` (`:29-33`). `commit(idx, placement = "focused")` passes it (`:243`). In `handleKeyDown`, before the add-shell branch (`:271`), a `Ctrl+Enter` branch (`e.key === "Enter" && openPlacement(e) === "beside"`) commits beside with `preventDefault` + `stopPropagation`. The three input `Enter` branches (`:440-444`, `:574-577`, `:620-623`) pass `openPlacement(e)`. The double click (`:364`) and the digits stay `focused`.
- `KeyHints` (`:690-699`): add `{ keys: "Ctrl+Enter", label: "create beside" }` after `Enter · create`.

### 7. TopBar

- Tab `onClick` (`:488`): `openPlacement(e) === "beside"` → `openSession({ sessionId: tabId, placement: "beside", capacity: measurePaneCapacity() })` and, unless the result is `"no-room"`, zone `terminal` + `focusActive()` in a rAF; else `handleSelectTab(tabId)`.
- Wrap the tab `<button>` in `ContextMenuRoot` with the button as `ContextMenuTrigger` (`render`, keep every existing prop). `SessionMenu` with `surface="topbar"`, `onCloseTab={() => softCloseSession(tabId)}`. On close without an action (Base UI `onOpenChange(false)` with no item picked), set the zone to `terminal` and call `focusActive()` in a rAF (`docs/patterns.md` §5.1).

### 8. Docs

- `docs/patterns.md` §1.6: one line on the open placement: plain click or `Enter` opens in the focused pane, `Ctrl+click` or `Ctrl+Enter` opens beside; `Ctrl+Enter` in the sidebar zone with a session row selected opens beside instead of fullscreen. §1.3 mentions `leader u` as the pane-to-tab move.
- `docs/design.md` §7.2: replace the gap with the `dropdown-menu.tsx` primitive and its surface classes; list `SessionMenu` as its first user.
- Never touch `docs/shortcuts.md`.

## Per-phase risk

- [Step 2: a new session created beside is hidden on no room] → The pre-check uses the same pure helper as the action, so it cannot disagree with it. A store test covers the fallback.
- [Step 4: the menu leaks `Enter`, `d` or `r` into the sidebar] → Both sidebar handlers guard `[role="menu"]` before any other check. Walk 9.6.
- [Step 4: the hover menu button also opens the session] → The trigger stops click propagation. Walk 9.5.
- [Step 4: moving the input and dialog guards above the modifier bail changes a path] → The guards only return early, so a modified key that used to bail still does nothing. Today's `Enter` and arrows keep their order.
- [Step 5: `Ctrl+Enter` yields with a stale selection] → `data-nav-selected` can persist after the user leaves the sidebar, but the yield also needs the event target inside the sidebar zone. Walk 9.3 presses `Ctrl+Enter` in the terminal after a sidebar selection.
- [Step 7: the context-menu trigger breaks tab drag or middle-click] → Render the existing button through `render` with all its props. Walk 9.5.
- [FRI-639 renames an action] → Re-check the "FRI-639 symbols used" list against `src/stores/panes.ts` and `src/lib/paneLayout.ts` before step 2.

## Verification

- `cd src-tauri && cargo clippy -- -D warnings && cargo test` (no Rust change; stays green).
- `npx tsc --noEmit` and `pnpm test`.
- Format check of touched files only; never a bare `cargo fmt`.
- Manual walk: `tasks.md` group 9.
