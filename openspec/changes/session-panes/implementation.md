# Implementation Plan: session-panes

> Grounded in current codebase, symbols verified 2026-12-01 on main a65b7e9c. Behaviour (not just symbol existence) verified for the load-bearing claims below.

## Verified codebase facts (do not re-assume)

Terminal service (`src/components/terminal/terminalService.ts`):

- `Region = "center" | "quake"` (`:62`). Module state: `hosts: Map<Region, HTMLDivElement | null>` (`:178`), `activeIds: Map<Region, string | null>` (`:179`), `hiddenRegions` (`:180`). One host and one active id per region.
- `Entry.region` is fixed at creation; `Entry.ownerSessionId` lets `destroy` retire aux shells (`:76-80`). Each entry owns its container, canvas, textarea, `FontAtlas` and channel (`:420-545`).
- `setHost(el, region)` (`:266`) re-parents every entry of the region into the new host. `hideAll(region)` (`:287`) clears the active id and hides the region's entries. `hideEntry` (`:309`) reports unfocused, sets `display:none` and releases image resources.
- `show(sessionId, cwd, mode)` (`:316`) calls `showTerminal` (`:375`) with `region: "center"` and a `start_claude_session` spawn. Its only caller is `TerminalManager.tsx:64`.
- `showTerminal` sets `activeIds[region] = key` (`:387`), hides every other entry of the region (`:389-393`), and for an existing entry runs `fit`, `paintAll` and `focusCanvas` in a rAF (`:395-402`); the rAF focuses whatever `focus` was at call time. A new entry is created inside `hosts.get(region)` (`:405-418`), spawns, sends its size, attaches with a `Channel` (`:551-573`), and is registered in `entries` (`:576`). After registration it fits again only when the reading flag changed (`:578`), and it focuses with the `focus` captured at call time (`:580`), seconds after the call for a `continue` spawn. It hides itself at the end when it is no longer the active id (`:585-587`).
- `fit(entry)` (`:1328`) returns early on a 0x0 container, computes the layout, and calls `sendResize` (`:1309`), which dedups through `nextResize`/`lastRequested` and invokes `resize_session_terminal`.
- `fitActive(region)` (`:633`), `focusActive(region)` (`:642`) and `sendSpecialKeyToActive(..., region)` (`:666`) resolve the entry through `activeIds.get(region)`. `hasTerminal(id)` is `entries.has(id)` (`:658`).
- `focusCanvas(entry)` focuses the hidden textarea (`:1264`). The textarea `focus` listener sends `terminal_focus` true (`:838`); `blur` re-checks after `FOCUS_SETTLE_MS` (`:839`). The canvas `mousedown` calls `focusCanvas(entry)` (`:848-862`) natively, before React's delegated handler runs.
- `drawImageRuns` (`:1535`) and `isAnimationVisible` (`:1574`) skip an entry unless `activeIds.get(entry.region) === entry.sessionId`. `repaintAnimatedImages` (`:1588`) already checks only `display` and `hiddenRegions`.
- `computeLayout` (`:1272`) calls `readingLayout` (`readingCols.ts:5`), which never returns fewer than 10 columns or 3 rows.

React hosts:

- `TerminalManager.tsx`: one `hostRef` div with `data-focus-zone="terminal"` (`:116-128`), `setHost` on mount (`:41-44`), the show effect keyed on the active session (`:46-73`, with an early return for a `completed` session at `:53`, pending delete at `:55`, `launchAndConsume` and a non-functional `setFreshSessions(nextFresh)` at `:60-61`, env shells at `:70`), a `ResizeObserver` calling `fitActive` (`:75-84`), the reading-mode subscription calling `fitActive` (`:86-89`), the focus-zone effect calling `focusActive` (`:94-98`), the effect that focuses the pending-delete button whenever the zone is `terminal` (`:102-107`), the pending-delete card and the empty state (`:130-157`).
- `Workspace.tsx`: halo classes from `focusZone`, `useFocusPulse` and `config.panel_focus_pulse` (`:69-74`). The terminal wrapper with `data-focus-zone="terminal"`, the halo classes, the fullscreen variant and `mousedown` focus is at `:394-407`. The session-switch effect (`:128-170`) runs on every `activeSessionId` change and ends with a double rAF `setFocusZone("terminal")` + `focusActive()`. The plan-review auto-open sits at `:136-153`. The layout-preset effect (`:173-231`) resizes center and right on a session change or a preset change, and applies the per-session collapse override (`:187-190`). `collapseKey = activeSessionId ?? NO_SESSION_PANEL_KEY` and `rightCollapsed` derive per render (`:92-93`). The outer center panel has `minSize="25%"` (`:389`). `terminalFullscreen` is read at `:318`. The wrapper has `overflow-hidden` today and carries the glow itself (`:398`).
- `QuakeTerminal.tsx` follows `activeSessionIdAtom` (`:32-33`). `RightPanel.tsx` reads it at `:61` and `:526`.
- `src/components/ui/resizable.tsx` wraps `react-resizable-panels` 4.11.0 (`Group`, `Panel`, `Separator`). The handle is `w-2` (8 px). The library exports `useGroupRef()` with `setLayout(layout)` / `getLayout()`, `Group.onLayoutChanged(layout: { [panelId]: number })`, and `Panel.minSize` as `number | string` with units `px | % | em | rem | vh | vw`. The layout validator (`dist/react-resizable-panels.js:709-757`) converts px minimums to percent, raises each panel to its minimum, and cannot take back an excess, so impossible minimums sum to more than 100 percent. `ResizablePanelGroup` and `ResizablePanel` force `overflow: visible` (`resizable.tsx:26,36`), so such an excess paints outside the group.
- The glow is a `box-shadow` up to about 34 px outside the border (`src/styles/globals.css:785-791`).

Stores:

- `src/stores/workspace.ts` imports only `jotai`, types and `./sessionScope` (`:1-5`), so `terminalService` can import `paneLayoutAtom` from it without a cycle.
- `activePanelViewAtom` is already a derived read-write facade over a session-keyed map (`src/stores/rightPanel.ts:103-112`), the same pattern as the new `activeSessionIdAtom`. `NO_SESSION_PANEL_KEY` is at `rightPanel.ts:99`. `rightPanelCollapsedMapAtom = sessionScopedMapAtom<boolean>()` is at `rightPanel.ts:94`; a missing entry means "no gesture yet", and `Workspace.tsx:93` reads it as collapsed (`?? true`). Only `onResize` writes it (`Workspace.tsx:423-425`). `rightPanel.ts` imports `./shortcuts` (`:3`), and `shortcuts.ts` imports `./sessionTabs` (`:30`), so `panes.ts` must not import `rightPanel.ts` (cycle back through `sessionTabs.ts`).
- The plan-review auto-open guards read `rightCollapsedMap[activeSessionId]` at `Workspace.tsx:139` and `:287`.
- `activeSessionIdAtom = atom<string | null>(null)` (`src/stores/workspace.ts:84`). `activeSessionAtom` (`:87`) and `activeWorkspaceAtom` (`:99`) derive from it. `sessionTabIdsAtom` is at `:151`.
- No writer uses a functional update on `activeSessionIdAtom` (grep for `activeSessionIdAtom, (` is empty). No component uses `useAtom(activeSessionIdAtom)`.
- `src/stores/layout.ts:3` imports `activeSessionIdAtom` from `./workspace`, so the new base atom must live in `workspace.ts` to avoid a cycle.
- `addAndActivateSessionAtom` (`src/stores/sessionActivation.ts:10`) adds the session to its workspace, marks it fresh, and sets it active.
- Soft close: `softCloseSessionAction` (`src/stores/sessionTabs.ts:91`) removes the tab (`:99-100`) and, when the session was active, activates the rightmost remaining tab (`:103-108`). `PendingSessionClose` (`:43`) stores `tabIndex`, `wasActive`, `prevActiveId`, `closeActiveId`. `undoSessionCloseAction` (`:148`) re-inserts the tab and re-activates when `wasActive` (`:168-170`). `finalizeSessionCloseAction` destroys the terminal.
- Delete: `pendingDeletes.ts` captures `wasActive` before the removal (`:114`), removes the tab (`:120`) and sets null when active (`:121`); undo re-activates (`:148`, `:179`). Workspace delete captures `activeInWs` (`:218-219`), removes the tabs (`:222`) and sets null (`:223`); undo re-activates (`:249`, `:288`). Its tests mock `terminalService` with only `destroy` (`pendingDeletes.test.ts:13`, `pendingDeletesWorkspace.test.ts:13`, `pendingDeletesNotices.test.ts:13`).
- Cleanup after delete: `transitionAfterCleanupAction` (`src/stores/git.ts:321-370`) removes the tab (`:326`), then activates the most recent non-completed session of the workspace even when the deleted session was not active (`:351-357`, toast `Switched to "…"`), or sets null when the deleted session was active (`:359-361`). `archiveSuffix` starts with a space (`:346`).
- `launchAndConsume(id, launchModes, fresh)` (`src/lib/launchMode.ts`) returns `"continue"` for a non-fresh session with no explicit mode. `handleSessionClick` (`Sidebar.tsx:596-612`) sets the launch mode to `"continue"` when the session has no terminal and is not fresh.
- TopBar: the effect that appends the active session to the tabs (`TopBar.tsx:292-297`), `handleSelectTab` sets the active session (`:378-380`), the tab strip render (`:475`), `isActive` (`:478`).
- Sidebar active marker: `shadow-[inset_2px_0_0_0_var(--color-primary)]` (`src/components/session/SessionRow.tsx:92`).

Shortcuts:

- `FocusZone` (`src/stores/shortcuts.ts:46`), `focusZoneAtom` (`:65`). `getVisibleZones` (`:198`), `detectCurrentZone` (`:204`), `focusZone(zone)` (`:214`) with the first-textarea blur at `:226-231`. `focus-left` / `focus-right` registry entries (`:431-444`). `nextSessionTab` / `prevSessionTab` set the active session (`:323-345`); `switchToSession(index)` picks session N of `numericTargetWorkspace()` (`:132-153`). Leader entries use `group: "session"` (`:473`, `:478`). Free leader keys: `i`, `j`, `k`, `u`, `y`, `z` (the registry uses `0 a b c d e f g h l m n o p q r s t v w x`, `shift+b`, `shift+w`).
- Leader arrow continuations work: `KEY_TO_CODE` maps `arrowleft`/`arrowright` to `ArrowLeft`/`ArrowRight` (`src/lib/keymap.ts:23`), `parseChord` parses `leader arrowleft` (`keymap.ts:63`), `resolveContinuation` matches a chord entry by `event.code` and Shift, never with Alt (`src/stores/leader.ts:89-117`), and the which-key `Kbd` shows `←`/`→` (`keymap.ts:154`). No entry uses `leader arrowleft`, `leader arrowright`, `leader i` or `leader u`.
- `Workspace.tsx:297-300` and `:338-341` blur `[data-focus-zone='terminal'] textarea` (the first match only).
- `useKeyboardShortcuts.ts:87` (leader raw passthrough) and `:145` (Tab) call `sendSpecialKeyToActive` and `focusActive` for the `center` region.
- There is no `src/stores/sessionTabs.test.ts`; `softCloseSessionAction` calls `sileo.action` (`sessionTabs.ts:112`), so a new test file mocks `sileo`.
- vitest runs in the node environment (`vitest.config.ts`, include `src/**/*.test.ts`), so pure helpers and Jotai store actions are testable without a DOM.

Backend (no change needed):

- `resize_session_terminal` (`pty.rs:2457`), `terminal_focus` (`:2910`), `terminal_attach` (`:2975`) and `terminal_input` (`:2710`) are keyed by session id. The emitter keeps one subscriber per PTY: `attach` replaces the slot (`terminal/emitter.rs:81-86`).

## Execution order

1. `src/lib/paneLayout.ts` + tests: types and pure helpers.
2. `src/stores/workspace.ts`: `paneLayoutAtom` and the derived read-write `activeSessionIdAtom`.
3. `src/stores/panes.ts` + tests: store actions.
4. `src/stores/sessionTabs.ts`, `src/stores/pendingDeletes.ts`, `src/stores/git.ts`: removal hooks, fallback guards, cleanup copy.
5. `src/components/terminal/terminalService.ts`: pane hosts and assignments, synchronous focused key, `showInPane`, `fitPane`, `fitAllPanes`, focus listener, image gating, `cellCssWidth`.
6. `src/components/terminal/TerminalPane.tsx` (new) and `TerminalManager.tsx`: the pane row.
7. `src/components/layout/Workspace.tsx`: halo to the frames, unclipped wrapper, multi-pane layout rule (D12).
8. `src/stores/shortcuts.ts` + `Workspace.tsx`: blur every terminal textarea; pane walk on `Alt+←/→`; `Ctrl+Tab` rule; four leader entries.
9. `src/components/layout/TopBar.tsx`: pane marker.
10. `docs/patterns.md`: navigation tiers (§1.6) and leader list (§1.3).

## Plan

### 1. Pure helpers — `src/lib/paneLayout.ts`

Types from design D9: `Pane`, `PaneLayout`. All functions are pure and return a new layout, or the same object when nothing changes:

- `initialPaneLayout()`: one pane `pane-0`, `sessionId: null`, `size: 100`, `focusedIndex: 0`, `nextPaneId: 1`.
- `focusedSessionId(layout)`, `paneIndexOf(layout, sessionId)`.
- `equalSizes(panes)`: every size `100 / N`.
- `activateSession(layout, id | null)`: the D1 write rule.
- `openPaneBeside(layout, sessionId, capacity)`: returns `{ layout, result: "focused" | "filled" | "opened" | "no-room" }`. `capacity` is the max pane count the row fits.
- `closePane(layout, index)`: the focus rule from the spec, equal sizes, no change with 1 pane.
- `removeSessions(layout, ids)`: removes the panes that hold any id; when no pane remains, returns one empty pane with a new id. Returns `{ layout, closedPane }`, where `closedPane` is true only when at least one pane was removed and the layout had 2 or more panes before.
- `reopenPaneAt(layout, sessionId, index, focus)`: when the session is in a pane, focuses it if `focus`, adds nothing; when the layout is one empty pane, fills it; otherwise inserts at the clamped index with equal sizes and focuses it if `focus`.
- `focusPaneAt(layout, index)`, `neighborPaneIndex(layout, dir)`: `null` at an edge.
- `paneWalk(layout, zone, dir)`: `{ kind: "pane", index }` when `zone` is `"terminal"` and a neighbor exists, else `{ kind: "zone" }` (today's zone cycle).
- `cycleTabForFocusedPane(tabIds, layout, dir)`: the next or previous tab after the focused session, wrapping, whose session is in no other pane, or `null`.
- `setPaneSizes(layout, sizes: Record<paneId, number>)`: ignores the call unless the ids equal the current pane ids.
- `paneMinWidthPx(cellCssWidth)`: `60 * cellCssWidth + 20`. Constants `MIN_PANE_COLS = 60`, `PANE_FRAME_PX = 20`, `PANE_HANDLE_PX = 8`.
- `maxPaneCount(rowWidthPx, minPanePx)`: the largest `N >= 1` with `N * min + (N - 1) * 8 <= row`.
- `clampedPaneMinPx(rowWidthPx, paneCount, minPanePx)`: `min(minPanePx, floor((row - (N - 1) * 8) / N))`.
- `nextTabForPane(tabIds, layout)`: the first tab after the focused session, wrapping, that is in no pane, or `null`.
- `paneTabMarker(tabId, layout)`: `"focused"`, `"other"` or `null`; always `null` with 1 pane.
- `collapseCarry(prev, next, map, keys)`: returns the collapse-map entries to write when the pane count crosses 1 ↔ 2, or `null`. `keys` carries `panes` (`"__panes__"`) and `noSession` (`"__no-session__"`). 1 → 2: `{ [keys.panes]: map[focusedSessionId(prev) ?? keys.noSession] ?? true }`. 2 → 1: `{ [focusedSessionId(next) ?? keys.noSession]: map[keys.panes] ?? true }`.

### 2. `src/stores/workspace.ts`

Replace `:84` with a primitive `paneLayoutAtom = atom<PaneLayout>(initialPaneLayout())` and a derived `activeSessionIdAtom = atom((get) => focusedSessionId(get(paneLayoutAtom)), (get, set, id: string | null) => set(paneLayoutAtom, activateSession(get(paneLayoutAtom), id)))`. One doc comment states the write rule (a WHY: writers rely on it). Add `paneCountAtom` (derived). Nothing else in the file changes.

### 3. Store actions — `src/stores/panes.ts`

Jotai write atoms over `paneLayoutAtom`. None of them calls `terminalService`, so the `pendingDeletes` tests keep their `destroy`-only mock.

Every action that changes the pane count goes through one internal `commitLayout(get, set, next)`. It reads the previous layout, applies `collapseCarry` to `rightPanelCollapsedMapAtom` when it returns entries, and then sets `paneLayoutAtom`. Both writes happen in the same Jotai write, so subscribers see them in one update. The open, close, remove and reopen actions use it.

`src/stores/panelCollapse.ts` (new) holds `rightPanelCollapsedMapAtom`, `NO_SESSION_PANEL_KEY` and `PANES_PANEL_KEY = "__panes__"`, and imports only `./sessionScope`. `rightPanel.ts` re-exports the first two from it, so its importers do not change. `panes.ts` imports `panelCollapse.ts`, never `rightPanel.ts`.

Actions:

- `openInNewPaneAction({ sessionId, capacity })`: applies `openPaneBeside`; on `"no-room"` pushes the info toast from the spec through `toastsAtom`; returns the result. It sets no launch mode: `launchAndConsume` already resolves `continue` for a non-fresh session.
- `replaceFocusedPaneAction(sessionId)`: `set(activeSessionIdAtom, sessionId)`; the setter and this action share `activateSession`, so there is a single way to replace the focused pane's session, and FRI-640 names the tab gesture through it.
- `closePaneAction(index)`, `closeFocusedPaneAction()`.
- `focusPaneAction(index)`, `focusPaneBySessionAction(sessionId)` (no-op for a session in no pane), `focusNeighborPaneAction(dir)`: returns `true` when focus moved.
- `removeSessionsFromPanesAction(ids)`: returns `closedPane`.
- `reopenPaneAction({ sessionId, index, focus })`: applies `reopenPaneAt`.
- `setPaneSizesAction(sizes)`.

`measurePaneCapacity()` in `src/components/terminal/paneRoom.ts` measures outside the store: the current width of `[data-pane-row]`, then `maxPaneCount(width, paneMinWidthPx(terminalService.cellCssWidth()))`. Without the element it returns 1.

### 4. Removal hooks

- `sessionTabs.ts` `softCloseSessionAction`: record `paneIndex` (`paneIndexOf`), `wasMultiPane` (pane count >= 2) and `wasFocusedPane` in `PendingSessionClose`, then call `removeSessionsFromPanesAction([sessionId])`. Run the rightmost-tab fallback (`:103-108`) only when `closedPane` is false. `undoSessionCloseAction`: when `wasMultiPane` and `paneIndex >= 0`, call `reopenPaneAction({ sessionId, index: paneIndex, focus: wasFocusedPane })` instead of the `wasActive` activation.
- `pendingDeletes.ts:120-121` and `:222-223`: call `removeSessionsFromPanesAction` with the removed ids, then run `set(activeSessionIdAtom, null)` only when `wasActive` (or `activeInWs`) is true and `closedPane` is false. After a pane closes, the layout may hold 1 pane, and a `null` write would clear the surviving session.
- `git.ts` `transitionAfterCleanupAction`: read the pane count before the removal, then call `removeSessionsFromPanesAction([deletedSessionId])` at `:326`. When the count was 2 or more, skip both activations (`:351-361`) and show `Session cleaned up` with the description `` `Session removed.${archiveSuffix}${warningSuffix}` ``. With 1 pane, keep today's branches and copy.

### 5. `terminalService.ts`

- Add `paneHosts: Map<string, HTMLDivElement>` and `paneKeys: Map<string, string>` (pane id to entry key) for the `center` region.
- `focusedCenterKey()`: `focusedSessionId(appStore.get(paneLayoutAtom))`, returned only when that key is assigned to a pane. `focusActive`, `fitActive`, `sendSpecialKeyToActive` and `reportRegionUnfocused` use it for `center`; `quake` keeps `activeIds`. Drop `activeIds["center"]` writes.
- `focusActive("center")` with no live entry for `focusedCenterKey()` (no key, or the key is still `pending`): blur the textarea of every `center` entry and report each one unfocused. So keys typed while the new pane spawns never reach the old pane.
- `setPaneHost(paneId, el | null)`: on register, append the assigned entry container when it sits elsewhere. On unregister, report unfocused and hide the entry only when `paneKeys` still maps this pane to it and no other pane holds the key; then drop the pane from `paneKeys`.
- `showInPane(paneId, sessionId, cwd, mode)`:
  1. Remove `sessionId` from any other pane assignment and record `paneKeys.set(paneId, sessionId)`, also while the key is `pending`.
  2. Hide the entry this pane showed before only when no other pane holds it.
  3. For an existing entry: append its container to this pane host, set `display:flex`, then in a rAF `fit` + `paintAll`, and `focusCanvas` only when `focusedCenterKey() === sessionId` at that moment.
  4. For a new entry: create the container inside this pane host and spawn. At the end of the spawn, place the entry by its current assignment: append to the assigned pane's host and show it, or hide it when no pane holds it. Then always `fit(entry)` right after `entries.set` (replaces the reading-flag-only refit at `:578`; `nextResize` dedups), and `focusCanvas` only when `focusedCenterKey() === key`.
- `clearPane(paneId)`: hide the assigned entry when no other pane holds it, and drop the assignment. Used for a single empty pane, a pending delete and a `completed` session.
- `fitPane(paneId)` and `fitAllPanes()`: `fit` + `paintAll` for assigned entries.
- `setCenterFocusListener(fn | null)`: the textarea `focus` handler of a `center` entry calls it with the key, only when the key is assigned to a pane.
- `isOnScreen` through the pure predicate in `src/components/terminal/paneVisibility.ts` replaces the active-id check in `drawImageRuns` and `isAnimationVisible` (design D5). Inputs: region hidden, container displayed, region, is the active quake key, is assigned to a pane.
- `cellCssWidth()`: `measureFont(TERM_FONT.family, TERM_FONT.size, TERM_FONT.lineHeight, dpr).cssWidth`.
- Remove `show`, and stop using `setHost` / `hideAll` for `center`; the quake keeps `setHost(el, "quake")` and `hideAll("quake")` (`QuakeTerminal.tsx:88-99`).

### 6. `TerminalPane.tsx` and `TerminalManager.tsx`

- A pure `paneFrameClass({ focused, zoneFocused, pulseEnabled, pulsing, multiPane, fullscreen })` in `src/components/terminal/paneFrameClass.ts` returns the frame classes of design D4, including `overflow-hidden` on the frame.
- `TerminalPane` props: `pane`, `index`, `focused`, `multiPane`, `fullscreen`. It renders the frame through `paneFrameClass`, the host div, the pending-delete card and the empty state. Its show effect follows `TerminalManager.tsx:46-73` for its own session, with these changes:
  - no session: `clearPane`;
  - `completed` session: `clearPane` (today it returns early and leaves the previous occupant visible);
  - pending delete: `clearPane`;
  - otherwise `launchAndConsume` with a functional update, `setFreshSessions((prev) => { const next = new Set(prev); next.delete(id); return next; })` when the mode is `new`, then `showInPane`, then the env shells.
- The pending-delete button takes focus only when `focused && focusZone === "terminal"`.
- A `ResizeObserver` on the host calls `fitPane(pane.id)` in a rAF. `onMouseDown` calls `focusPaneAction(index)`, `setFocusZone("terminal")` and `focusActive()`; the synchronous key makes this focus the clicked pane.
- `TerminalManager` renders a `ResizablePanelGroup` with `data-pane-row` around one `ResizablePanel` per pane (id = pane id, `defaultSize` = pane size), with a `ResizableHandle` between neighbors. It always renders the group, also for 1 pane, so pane 1 never remounts when a second pane opens.
  - With 2 or more panes, `minSize` is `${clampedPaneMinPx(rowWidth, N, paneMinWidthPx(cellCssWidth()))}px`; `rowWidth` comes from a `ResizeObserver` on the row element.
  - `onLayoutChanged` calls `setPaneSizesAction`; the helper drops layouts whose ids differ from the current panes.
  - An effect keyed on the pane id list calls `groupRef.current.setLayout(...)` with `equalSizes` of the panes of that render.
  - It keeps the reading-mode subscription (now `fitAllPanes`) and the focus-zone effect, and registers the center focus listener (`focusPaneBySessionAction`).

### 7. `Workspace.tsx`

- The wrapper (`:394-407`) keeps `data-focus-zone="terminal"`, the fullscreen classes and its `mousedown`. Its non-fullscreen classes become `flex-1 min-h-0 overflow-visible` (no border, no padding, no clipping), so the frame glow shows as today and the row can still shrink. `TerminalManager.tsx` drops its own `data-focus-zone`.
- The halo computation (`:69-74`) moves into `TerminalPane`. In fullscreen a single frame has no border; with 2 or more panes the frames keep theirs.
- D12, multi-pane layout rule:
  - `collapseKey` (`:92`) becomes `paneCount >= 2 ? PANES_PANEL_KEY : (activeSessionId ?? NO_SESSION_PANEL_KEY)`. No effect copies values; the store actions do it (step 3).
  - The plan-review guards at `:139` and `:287` read `rightCollapsedMap[collapseKey]` instead of `rightCollapsedMap[activeSessionId]`.
- `src/components/layout/RightPanel.tsx`: the empty "No panel open" card (`:287-300`) gets `data-focus-zone="panel"`, `tabIndex={-1}` and `onMouseDown={handlePanelFocus}`, like the tab branch (`:194`) and the view branch (`:256`). With 2 or more panes the panel can be open for a focused session that has no panel view, and without the zone marker `getVisibleZones` (`shortcuts.ts:198`) skips the panel, so `Alt+→` from the last pane could not reach it (scenario "Alt+Right at the last pane leaves the zone").
  - The layout-preset effect (`:173-231`): when `sessionChanged` and `paneCount >= 2`, update `prevSessionRef` / `prevPresetRef` and return before any resize. A preset change within the same session still applies.
  - The plan-review auto-open (`:136-153`) stays.

### 8. Shortcuts

- `focusZone()` (`shortcuts.ts:226-231`) and `Workspace.tsx:297-300`, `:338-341`: blur every `[data-focus-zone='terminal'] textarea` (`querySelectorAll`).
- `focus-left` / `focus-right` (`:431-444`): ask `paneWalk(layout, focusZoneAtom, dir)`. On `"pane"`, call `focusPaneAction(index)` and `focusActive()`. On `"zone"`, run today's zone cycle. The zone cycle into `terminal` already keeps the focused pane.
- `nextSessionTab` / `prevSessionTab` (`:323-345`): with 2 or more panes, use `cycleTabForFocusedPane` and set the result active (it is in no pane, so it replaces the focused pane); do nothing on `null`. With 1 pane, keep today's code.
- `switchToSession` needs no change: the D1 write rule focuses the pane of a session that is in one.
- New entries after `close-session` (`:478`), all `category: "session"`, `group: "session"`: `focus-pane-left` (`leader arrowleft`), `focus-pane-right` (`leader arrowright`), `open-tab-in-pane` (`leader i`) and `close-pane` (`leader u`). The focus entries call `focusNeighborPaneAction(dir)`; on `true` they set the zone to `terminal` and call `focusActive()`; at an edge they do nothing. `open-tab-in-pane` uses `nextTabForPane` and `measurePaneCapacity()`.

### 9. TopBar

In the tab map (`TopBar.tsx:475-490`), use `paneTabMarker` and add `shadow-[inset_0_-2px_0_0_var(--color-primary)]` for `"focused"` and `shadow-[inset_0_-2px_0_0_var(--color-muted-foreground)]` for `"other"`. `handleSelectTab` stays: the D1 write rule already focuses the pane.

### 10. Docs

`docs/patterns.md` §1.3 leader list gains `leader ←/→` (pane focus from any zone) and `leader i/u`. §1.6 states that `Alt+←/→` walks the panes inside the terminal zone and leaves it at the edge panes. Do not touch `docs/shortcuts.md`.

## Builder coordination

One Builder group. The work is frontend only and sequential: the store model (steps 1-4) comes before the service and the components (steps 5-9).

## Per-phase risk

- [Steps 1-3: a writer depends on the old plain atom] → No functional updates exist. Keep `activeSessionIdAtom` exported from `workspace.ts` with the same name. Run the full vitest suite: `sessionActivation.test.ts`, `sessionSwitchFocus.test.ts` and the `pendingDeletes*` tests exercise writers. `panes.test.ts` and `sessionTabs.test.ts` reset `paneLayoutAtom` (and the shared `appStore` atoms they touch) in `beforeEach`.
- [Step 4: the fallback activation pulls a session into a pane] → `closedPane` gates the fallbacks; the cleanup reads the pane count before the removal. Store tests cover soft close, undo, delete and cleanup.
- [Step 5: the click focuses the old pane] → The focused key is read from `paneLayoutAtom` at call time; no effect sits in between. Walk 9.7 clicks the canvas and the frame padding of a pane that is not focused.
- [Step 5: a spawn moves or ends after the user moved on] → The assignment is recorded while pending, the entry is placed by its current assignment at the end, and the deferred focus checks the focused key. Walk 9.7 clicks another pane during a spawn.
- [Step 5: a pane host unmounts while its entry is focused] → `setPaneHost(paneId, null)` reports unfocused first (same reason as `setHost(null)` today: WebKitGTK does not fire `blur` reliably on a detached element).
- [Step 6: the group remounts and re-parents every terminal] → Always render the group; reset sizes through `setLayout` instead of a `key` change.
- [Step 6: impossible minimums overflow the center] → `clampedPaneMinPx` keeps the minimums within the measured row. Walk 9.8 covers 3 panes plus `Ctrl+Shift+B`.
- [Step 7: one pane looks different from today] → The single frame keeps today's class string, and the wrapper no longer clips its glow. Task 5.5 compares screenshots with main.
- [Step 3/7: the shared panel key drifts from the physical panel] → `commitLayout` copies the value in the same write as the layout, seeded from the key in use before the change. Action tests cover both transitions; walk 9.12 covers `leader i` with the panel open and `leader u` on the focused pane.
- [Step 3: an import cycle through `rightPanel.ts`] → `panes.ts` imports only `panelCollapse.ts`.
- [Step 8: a leader arrow continuation is not recognized] → `KEY_TO_CODE` maps `arrowleft`/`arrowright` (`src/lib/keymap.ts:23`) and `resolveContinuation` (`src/stores/leader.ts:89-117`) matches by `event.code` and Shift. A `leader.test.ts` case covers it.
- [Step 8: `Alt+←/→` with the zen overlay open] → The existing zen guard (`useKeyboardShortcuts.ts:263-274`) returns before the registry, so the pane walk never runs under zen.

## Verification

- `cd src-tauri && cargo clippy -- -D warnings && cargo test` (no Rust change; confirms nothing broke).
- `npx tsc --noEmit`, `pnpm test`.
- Format check of touched files only; never a bare `cargo fmt`.
- Manual walk: see `tasks.md` group 9.

## Landed code (path:line)

- Helpers: `src/lib/paneLayout.ts:28-240`; derived atom `src/stores/workspace.ts:90-98`; actions `src/stores/panes.ts:23-110`; layout rule `src/stores/panesLayoutRule.ts:3-25`.
- Removal hooks: `src/stores/sessionTabs.ts:111`, `:191`; `src/stores/pendingDeletes.ts:122`, `:225`; `src/stores/git.ts:333-335`.
- Service: `src/components/terminal/terminalService.ts` `focusedCenterKey` `:337`, `setPaneHost` `:347`, `showInPane` `:377`, `fitPane`/`fitAllPanes` `:410-418`, `cellCssWidth` `:422`, spawn-end placement `:674`, `focusActive` `:754`, `entryOnScreen` `:1654`.
- Rendering: `src/components/terminal/TerminalPane.tsx`, `TerminalManager.tsx`, `paneFrameClass.ts`, `paneRoom.ts`; wrapper `src/components/layout/Workspace.tsx:395`.
- Layout rule wiring: `src/components/layout/Workspace.tsx:88`, `:134`, `:173-177`, `:286`; empty card `src/components/layout/RightPanel.tsx:288`.
- Shortcuts: `src/stores/shortcuts.ts:326-384`, `:477-520`; TopBar `src/components/layout/TopBar.tsx:223`, `:488`.
