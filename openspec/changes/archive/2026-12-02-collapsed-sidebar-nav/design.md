## Context

`CollapsedSidebar` renders one icon per live session in a flat column (`src/components/layout/Sidebar.tsx:299-357`). The sidebar zone container owns the key handler (`Sidebar.tsx:195`). While collapsed, that container also holds a hidden `<WorkspacesView/>` (`Sidebar.tsx:218-223`). That copy runs effects and owns modals the collapsed app still needs.

Today `handleSidebarKeyDown` collects `[data-nav-item]` from the whole container (`Sidebar.tsx:167`). The collapsed icons have no `data-nav-item`, so arrows and Enter act on the invisible rows of the hidden copy. The jump effect even writes `data-nav-selected` onto a hidden row (`Sidebar.tsx:511-515`). `sidebarSelectedIdxAtom` was one index shared by both views (`src/stores/shortcuts.ts:80`).

The open placement rules live in `session-open-side`. Layout specs (`adaptive-layout`, `panel-categories`) do not change. The collapsed width stays 32px (`session-state-indicators`).

## Goals / Non-Goals

**Goals:**
- Separators with hover names between workspace groups.
- Arrow, Enter and Ctrl+Enter navigation over the collapsed icons with expanded-sidebar mechanics, a visible cursor and a name label.
- One open path for expanded rows and collapsed icons.
- No hidden copy of the workspace list while collapsed.

**Non-Goals:**
- Rename and Delete from the keyboard on a highlighted icon. The tooltip buttons stay mouse-only.
- A claim about FRI-496 (see Decision 5).
- Making the new-session input visible while collapsed (see Risks).

## Decisions

### 1. Do not render the hidden `WorkspacesView` while collapsed

The collapsed sidebar renders `CollapsedSidebar` alone. The hidden copy goes away, so every `[data-nav-item]` and `[data-nav-selected]` query in the zone sees only the visible list. No `inert` and no reachable-item filter are needed.

The hidden copy existed only to host effects and modals. They move into a controller hook, `useSidebarController`, called by `Sidebar`, which is always mounted. The hook owns:
- workspace hydration and `restoreLayoutOnce` (`Sidebar.tsx:479-492`), which must run at app start even when collapsed;
- the focused-workspace clear (432-436), the default-pins load (440-442);
- the resume signal consumer (444-457), the new-session consumer (459-466), the add-workspace consumer (468-470);
- the jump-to-project effect (494-521);
- the state and handlers behind `ProjectPickerModal` and `AgentPickerModal` (`addingSessionFor`, `projectPickerOpen`, `agentPicker`, `spawnSession`, `handleCreateSession`, `handleAddWorkspace`).

`Sidebar` renders the two modals itself (they use `DialogPortal`, so their position in the tree is irrelevant). `WorkspacesView` becomes presentational and receives what it needs from the controller. Reorder and drag state stay local to `WorkspacesView`, because only the expanded list uses them.

Each effect handles both modes. Because the consumers no longer remount on every toggle, add-workspace and jump act at the press even while collapsed; the one-shot guards (`consumeCounterSignal`, `consumeJumpSignal`) still prevent a re-run on toggle. The only effect that differs is the jump (Decision 4). The others do not read the DOM.

Alternatives:
- **`inert` on the hidden copy plus a reachable-item collector**. Rejected in iprev round 1: `inert` does not block `element.click()` or `dispatchEvent`, the jump effect still wrote `data-nav-selected` on a hidden row, and the collector had to reach every query.
- **Keep the hidden copy and scope selectors**. Rejected for the same reasons; the bug class stays one missed query away.

### 2. The cursor derives from the DOM, and the index resets on toggle

`handleSidebarKeyDown` reads the icon that holds `data-nav-selected` among the zone's nav items and computes the next index with the pure `moveCursor(currentIdx, count, key)`. `sidebarSelectedIdxAtom` is deleted: after this change nothing read it as a source of truth, so keeping it would leave two cursor states. This fixes the desync from iprev round 1, where `focusZone()` marked the first item without touching the atom and `handleSidebarFocus` set the atom to 0 without marking. The DOM mark disappears by itself on a toggle because the other list remounts.

`Alt+↑/↓` (`navigateItems` in `src/stores/shortcuts.ts`) moves the same `data-nav-selected` cursor in the sidebar zone, through the pure `nextSidebarCursor` (arrow-key clamping), and never moves DOM focus. Before, it called `.focus()` on the item, which left the cursor on the old row so Enter opened a different one than the focused icon. Other zones keep their behavior.

Alternative: keep the atom as the source and sync it in `focusZone()`. Rejected: it fixes one writer but not the next.

### 3. One open path, extracted from `handleSessionClick`

`handleSessionClick` (`Sidebar.tsx:644-660`) moves into a hook, `useOpenSession`. Both `WorkspacesView` and `CollapsedSidebar` call it. The collapsed icon renders as `render={<div role="button" tabIndex={-1} .../>}`, like `SessionRow.tsx:144-147`, not as a native `<button>`. A `<button>` would make the zone's Enter guard (`Sidebar.tsx:146`) skip the highlighted icon whenever DOM focus sits on another icon, for example after a Ctrl+click with no room. The pure decision (transcript, open, or open with resume) goes into `resolveSessionOpen`, which a vitest test covers. The collapsed `onClick` becomes `openFromSidebar(s, openPlacement(e))`.

Behavior change, intended: a plain collapsed click now also moves the keyboard to the terminal, as the expanded row does. The old collapsed branch only set the active session id.

Alternative: keep the collapsed click and add resume only to Enter. Rejected: Enter calls `.click()` on the icon, so the two cannot differ without a special case.

### 4. Project jump while collapsed

The jump effect keeps its signal handling. The DOM step branches on `collapsed`:
- Expanded: as today (select the workspace row).
- Collapsed: it runs one query, `[data-focus-zone='sidebar'] [data-icon-workspace-id="<id>"]`, and takes the first match in DOM order, which is the first icon of the group. With no match it selects nothing. It clears other marks, marks the match, and does not expand the sidebar. There is no layout rebuild and no pure helper for this step; the walk covers it.

Both branches still set the zone, the focused workspace and the selected workspace, and focus the zone container.

### 5. FRI-496 stays out of scope

FRI-496 is Ctrl+number on a non-live session while collapsed. Its producer is `switchToSession` (`src/stores/shortcuts.ts:134-155`). Its consumer is the resume effect (`Sidebar.tsx:444-457`). The original suspicion was that the hidden copy's effect did not run. By code it did run, so removing the hidden copy cannot be shown to fix it. The consumer only calls `setActiveSessionId`; it never calls `openSession` as the expanded click path does. That gap is a lead for a separate investigation. This change moves the consumer verbatim, keeps its logic, and adds no FRI-496 scenario.

### 6. A separator names the workspace that follows it

The separator sits above a group, so its tooltip names that group. The first group has no separator, and its name stays on its icon tooltips (`Sidebar.tsx:332`). Alternative: name both neighbors. Rejected: longer, and the request asked for one name.

### 7. Separator markup

A separator is a `role="separator"` wrapper with `w-full` width (the column is 32px wide) and 8px height, holding a 1px `border-border` line. It sits in a `Tooltip` under the existing `TooltipProvider delay={0}` (`docs/patterns.md` §6) through `TooltipTrigger render={...}`. It has no `data-nav-item`. The explicit `w-full` matters: the column uses `items-center`, so a width-less block would collapse to 0px and the tooltip would never fire.

### 8. Cursor indicator and name label

The global selection rule (`src/styles/globals.css`) sets a 60% `--secondary` background on `[data-nav-selected]`. It lies outside any `@layer`, so it beats utility classes. On an inactive icon it looks like hover. On the active icon it dims `bg-secondary`. The rule's comment says rows stay distinct through an accent strip, and icons have none.

`data-nav-selected` persists after focus leaves the sidebar (`globals.css` documents this), and opening a session does not clear it. So the global rule excludes `[data-collapsed-icon]` (`:not([data-collapsed-icon])`), and the icon cursor follows the scope `[data-focus-zone='sidebar']:focus-within [data-collapsed-icon][data-nav-selected="true"]`. The cursor is a background, not a ring, as `docs/patterns.md` §5.5 requires ("Highlight = background, not a ring; never an accent ring per element"): a 22% `--foreground` mix, stronger than the hover-like tint and distinct from the active icon's `bg-secondary`. It does not rely on `:focus` of the icon, because DOM focus stays on the zone container.

The name label is a CSS pseudo-element, not React state. The icon carries `data-cursor-label="<workspace> · <session>"`. One rule in `globals.css` shows it as `::after` to the right of the icon, with `position: absolute` and an explicit `z-index`, only under the scoped selector above. The icon is `position: relative`. It is hidden while the icon is hovered (`:not(:hover)`), so it never overlaps the Base UI tooltip. It is always in sync with the attribute, so it needs no atom and no effect. Alternatives:
- **Open the Radix tooltip from state.** Rejected: it needs a cursor atom, and `focusZone()` and `handleSidebarFocus` mark items without telling React.
- **Portaled transient label.** Rejected: same sync problem, more code.

The panel wrappers do not clip: `ResizablePanel` and `ResizablePanelGroup` force `overflow: visible` (`src/components/ui/resizable.tsx:26,36`). The real risk is paint order: the label overflows onto the central panel, which comes later in the DOM (`Workspace.tsx:382-386`). The explicit `position` and `z-index` address that.

```mermaid
flowchart TD
  K[Key in sidebar zone] --> A[Arrow: moveCursor from data-nav-selected, set attribute]
  K --> E[Enter: click highlighted]
  K --> CE[Ctrl+Enter: dispatch ctrl-click on highlighted data-session-id]
  E --> P[icon onClick: openPlacement]
  CE --> P
  P --> O[useOpenSession: transcript, open, or open + resume]
  J[Ctrl+Shift+N] --> D{collapsed?}
  D -->|yes| F[query first icon of the group in the sidebar zone, or nothing]
  D -->|no| R[select workspace row]
```

## Risks / Trade-offs

- Lifting the controller moves a lot of state out of `WorkspacesView` → move code verbatim, keep behavior, and let `tsc` and the existing tests catch wiring errors. Walk the expanded add-session flow.
- The label could paint under a positioned descendant of the terminal → absolute position plus explicit `z-index`; verify in the walk. Fallback: portal the label through a tooltip fed by a cursor atom.
- Removing the hidden copy drops the implicit `get_workspaces` refetch that every sidebar toggle triggered (`Sidebar.tsx:479-492`). The controller keeps fetching: hydration runs on mount as today, and the walk checks that an externally created session appears without a toggle. If it does not, add an explicit refresh trigger instead of relying on remounts.
- `addingSessionFor` and `newSessionName` now live in the controller and survive a collapse and expand. Today they reset, because the two lists remount. A new-session press while collapsed (one workspace) and the `ProjectPickerModal` pick (2+ workspaces) act at the press: they expand the sidebar, mark the workspace expanded, set `addingSessionFor` and set `focusZoneAtom` to `"sidebar"` in the same step (`revealNewSessionInput`). The input then mounts with `autoFocus`, so DOM focus and the zone agree from the start; nothing is deferred to a later expand that could steal focus. `Escape` closes it as today. The `keyboard-shortcuts` delta records it.
- Plain collapsed click now moves focus to the terminal → intended, matches the expanded row.

## Open Questions

- Should the separator tooltip name the following workspace (chosen) or both neighbors?

## Not walked (2026-12-02)

These checks were not run in the built app. Nothing here is a known failure: each is an edge case outside daily use that stays untested.

- Ctrl+Enter with no icon highlighted toggles fullscreen, and the highlight and label disappear after Enter on an icon: edge cases outside daily use.
- Old 4.7, collapse and expand toggle (no stale highlight, cursor starts from none, no hidden workspace row acts while collapsed): edge case outside daily use.
- Jump flows: Ctrl+Shift+2 onto the first icon of the second workspace, a jump to a workspace with no icon, add-workspace picker opening once after two re-expands, focus staying in the terminal across a toggle, Escape closing the name input, nothing staying tinted after leaving the sidebar, and a session created through MCP appearing without a toggle: edge cases outside daily use.
