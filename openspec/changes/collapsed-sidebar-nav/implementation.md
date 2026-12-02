# Implementation Plan: collapsed-sidebar-nav

> Grounded in current codebase, symbols verified 2026-12-02. Behaviour (not just symbol existence) verified for the load-bearing claims below.

## Verified codebase facts (do not re-assume)

- `CollapsedSidebar` is at `src/components/layout/Sidebar.tsx:283-371`. The list is a flat `flatMap` that drops `completed` sessions (299-303). The column is `flex flex-col items-center gap-0.5` (307). `TooltipProvider delay={0}` wraps it (306).
- The icon is `TooltipTrigger` with no `data-nav-item` and no `data-session-id` (313-329). A plain click only calls `setActiveSessionId` (315-318). Ctrl+click calls `openSession`, then `setFocusZone("terminal")` and rAF `terminalService.focusActive()` (319-322).
- `Sidebar` renders `<CollapsedSidebar/>` when collapsed (196-197) and always adds `<div className="hidden"><WorkspacesView/></div>` (218-223). The zone root carries `onKeyDown={handleSidebarKeyDown}` (195). `Workspace.tsx:62` starts the sidebar expanded, and `Workspace.tsx:377` mounts `Sidebar` unconditionally.
- Everything `WorkspacesView` hosts (373-1025):
  - `handleSessionClick` (644-660): transcript for `completed`; `needsContinue = !freshSessions.has(id) && !terminalService.hasTerminal(id)`; `openSession`; return on `"no-room"`; launch mode `"continue"`; `setFocusZoneDirect("terminal")` plus rAF `focusActive()`.
  - Effects: focused-workspace clear (432-436), default-pins load (440-442), resume consumer (444-457), new-session consumer (459-466), add-workspace consumer (468-470), hydration `get_workspaces` plus `restoreLayoutOnce` (479-492), jump-to-project (494-521).
  - State and handlers: `addingSessionFor`, `newSessionName`, `projectPickerOpen`, `agentPicker` (408-415), `handleAddWorkspace` (583-620), `spawnSession` (662-697), `handleCreateSession` (699-739).
  - Modals: `ProjectPickerModal` (992-1006) and `AgentPickerModal` (1007-1022). Both use `DialogPortal` (`src/components/ui/dialog.tsx:18-19,51`).
  - Local-only state: reorder and drag (379-388, 533-581), `expandedIds`, the row markup (795-981). Row markup has `data-nav-item` and `data-workspace-id` (823-824).
- The jump effect picks the row through `document.querySelector('[data-workspace-id=...]')`, writes `data-nav-selected` on it directly, and sets the atom to `items.indexOf(el)` (509-520).
- `handleSidebarKeyDown` (137-192): Ctrl+Enter dispatches a ctrl-click on `SIDEBAR_SELECTED_SESSION_SELECTOR` (150-163). Arrows use `container.querySelectorAll("[data-nav-item]")` and the atom value (167-178). Enter clicks `container.querySelector("[data-nav-selected='true']")` (185-191). No row `focus()`.
- `updateSidebarSelection` (127-135) clears marks, sets `data-nav-selected`, scrolls, writes the atom.
- `handleSidebarFocus` (77-81) sets the atom to 0 on mouse down when negative, without marking an item.
- `focusZone("sidebar")` marks the first `[data-nav-item]` without touching the atom (`src/stores/shortcuts.ts:228-238`).
- Other `[data-nav-item]` or `data-nav-selected` readers: `Sidebar.tsx:99,109` (d/r hover and selected fallback), `Sidebar.tsx:157,186` (selected queries), `SessionRow.tsx:76`, `shortcuts.ts:235,237,284`, `Workspace.tsx:244-246` (marks the first item when focus returns from the right panel; correct for icons once the hidden copy is gone), `src/hooks/useKeyboardShortcuts.ts:297`. With no hidden copy they all see only the visible list; no edits needed.
- Global Ctrl+Enter: `useKeyboardShortcuts.ts:296-298`. `ctrlEnterOwner` is at `src/lib/sessionOpenIntent.ts:26-35`, `openPlacement` at 22-24, the selector constant at 5.
- Expanded row: `src/components/session/SessionRow.tsx:143-157` has `data-nav-item`, `data-session-id` and `onClick` via `openPlacement`.
- Selection CSS: `src/styles/globals.css:1035-1039`. It has no `!important`, sits outside `@layer`, and so beats utility classes. Its comment relies on the accent strip that icons lack.
- Resume producer `switchToSession` is at `src/stores/shortcuts.ts:134-155`. The consumer calls `setActiveSessionId` and not `openSession` (`Sidebar.tsx:449-451`).
- Spec home: `openspec/specs/session-open-side/spec.md`. vitest has no jsdom; precedent is `src/lib/sessionOpenIntent.test.ts`.

## Files to touch

- New `src/lib/collapsedSidebar.ts` and `src/lib/collapsedSidebar.test.ts`.
- New `src/lib/sidebarCursor.ts` and `src/lib/sidebarCursor.test.ts` (pure helper behind `Alt+↑/↓` in the sidebar zone).
- `src/components/layout/Sidebar.tsx` and new `src/components/layout/useSidebarController.ts` (`useOpenSession`, `useSidebarController`, `revealNewSessionInput`).
- `src/components/session/SessionRow.tsx` and `src/stores/shortcuts.ts` (`navigateItems` sidebar branch; `sidebarSelectedIdxAtom` deleted).
- `src/styles/globals.css` (collapsed cursor background and label rules, exclusion from the global tint).
- `docs/patterns.md` §5.2 (collapsed-icon attributes).

## Pure helpers (`src/lib/collapsedSidebar.ts`)

- `buildCollapsedLayout(workspaces)` returns ordered `{kind: "session", session, workspace}` and `{kind: "separator", workspaceId, workspaceName}` entries. It drops `completed` sessions and empty groups. A separator precedes every group except the first. It never emits adjacent separators or a separator at either end.
- `currentIndex(items)` takes an array of booleans (item holds `data-nav-selected`) and returns the first true index or -1.
- `moveCursor(idx, count, key)`: ArrowDown from -1 gives 0, ArrowUp from -1 gives `count - 1`, both clamp at the ends, and `count` 0 returns -1.
- `resolveSessionOpen({status, fresh, hasTerminal})` returns `"transcript"` for `completed`, `"open-resume"` when `!fresh && !hasTerminal`, else `"open"`.

## Execution order

1. Write the helpers and their tests (Red, then Green). Add the `ctrlEnterOwner` case.
2. Create `useOpenSession` (from `handleSessionClick`, built on `resolveSessionOpen`).
3. Create `useSidebarController` and move the effects, state, handlers and modals listed above, verbatim. Render the modals from `Sidebar`. Keep drag and expanded state in `WorkspacesView`, and pass it the controller's values as props. Add the `collapsed` branch to the jump effect: one query `[data-focus-zone='sidebar'] [data-icon-workspace-id="<id>"]`, first match, mark it, or select nothing.
4. Delete the hidden `WorkspacesView` wrapper (218-223).
5. Rebuild `CollapsedSidebar` from `buildCollapsedLayout`: icons render as `render={<div role="button" tabIndex={-1} .../>}` (as `SessionRow.tsx:144-147`) with `data-nav-item`, `data-collapsed-icon`, `data-session-id`, `data-icon-workspace-id`, `data-cursor-label` and `position: relative`. `onClick` calls `openFromSidebar(s, openPlacement(e))`. Separators use the markup from design Decision 7.
6. In `handleSidebarKeyDown`, derive the index with `currentIndex` and move with `moveCursor`. Add the `collapsed` effect that resets the atom to -1.
7. Add the cursor-background and label rules in `globals.css`, both scoped with `[data-focus-zone='sidebar']:focus-within`, the label `position: absolute` with an explicit `z-index`.
8. Run the full check, then the walk.

## Per-phase risk

- Controller lift: a dropped dependency breaks an effect. Mitigation: move the code verbatim, keep dependency arrays, run `tsc`, and walk new session, add workspace and Ctrl+Shift+N in both modes.
- Hydration (`get_workspaces`, `restoreLayoutOnce`) now runs once per app start in `Sidebar`. Today it re-runs on every sidebar toggle because the list remounts (`Sidebar.tsx:479-492`). Mitigation: the controller keeps fetching as today; the walk checks that an external change (a session created by MCP) shows up without a toggle. If not, add an explicit refresh trigger.
- Label paint order: panels do not clip (`resizable.tsx:26,36`), but the label can paint under the central panel. Use `position: absolute` and an explicit `z-index`. Verify in the walk, including that it disappears once focus leaves the sidebar.
- The icon is a `div role="button"` with `tabIndex={-1}`, so the Enter guard (`Sidebar.tsx:146`) does not skip the highlighted icon when focus sits on another icon. Keep Rename and Delete inside the tooltip portal.
- Comments: WHY only. No real machine paths in any file.
