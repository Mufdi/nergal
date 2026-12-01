# Implementation Plan: session-panes

> Grounded in current codebase, symbols verified 2026-12-01 on main a65b7e9c. Behaviour (not just symbol existence) verified for the load-bearing claims below.

## Verified codebase facts (do not re-assume)

Terminal service (`src/components/terminal/terminalService.ts`):

- `Region = "center" | "quake"` (`:62`). Module state: `hosts: Map<Region, HTMLDivElement | null>` (`:178`), `activeIds: Map<Region, string | null>` (`:179`), `hiddenRegions` (`:180`). One host and one active id per region.
- `Entry.region` is fixed at creation; `Entry.ownerSessionId` lets `destroy` retire aux shells (`:76-80`). Each entry owns its container, canvas, textarea, `FontAtlas` and channel (`:420-545`).
- `setHost(el, region)` (`:266`) re-parents every entry of the region into the new host. `hideAll(region)` (`:287`) clears the active id and hides the region's entries. `hideEntry` (`:309`) reports unfocused, sets `display:none` and releases image resources.
- `show(sessionId, cwd, mode)` (`:316`) calls `showTerminal` (`:375`) with `region: "center"` and a `start_claude_session` spawn. Its only caller is `TerminalManager.tsx:64`.
- `showTerminal` sets `activeIds[region] = key` (`:387`), hides every other entry of the region (`:389-393`), and for an existing entry runs `fit`, `paintAll` and `focusCanvas` in a rAF (`:395-403`). A new entry is created inside `hosts.get(region)` (`:405-418`), spawns, sends its size, attaches with a `Channel` (`:551-573`), and is registered in `entries` (`:576`). It hides itself at the end when it is no longer the active id (`:585-587`).
- `fit(entry)` (`:1328`) returns early on a 0x0 container, computes the layout, and calls `sendResize` (`:1309`), which dedups through `nextResize`/`lastRequested` and invokes `resize_session_terminal`.
- `fitActive(region)` (`:633`), `focusActive(region)` (`:642`) and `sendSpecialKeyToActive(..., region)` (`:666`) resolve the entry through `activeIds.get(region)`. `hasTerminal(id)` is `entries.has(id)` (`:658`).
- `focusCanvas(entry)` focuses the hidden textarea (`:1264`). The textarea `focus` listener sends `terminal_focus` true (`:838`); `blur` re-checks after `FOCUS_SETTLE_MS` (`:839`). The canvas `mousedown` calls `focusCanvas(entry)` (`:848-862`) natively, before React's delegated handler runs.
- `drawImageRuns` (`:1535`) and `isAnimationVisible` (`:1574`) skip an entry unless `activeIds.get(entry.region) === entry.sessionId`. `repaintAnimatedImages` (`:1588`) already checks only `display` and `hiddenRegions`.
- `computeLayout` (`:1272`) calls `readingLayout` (`readingCols.ts:5`), which never returns fewer than 10 columns or 3 rows.

React hosts:

- `TerminalManager.tsx`: one `hostRef` div with `data-focus-zone="terminal"` (`:116-128`), `setHost` on mount (`:41-44`), the show effect keyed on the active session (`:46-73`, with `launchAndConsume` at `:60`, pending delete at `:55`, env shells at `:70`), a `ResizeObserver` calling `fitActive` (`:75-84`), the reading-mode subscription calling `fitActive` (`:86-89`), the focus-zone effect calling `focusActive` (`:94-98`), the pending-delete card and the empty state (`:130-157`).
- `Workspace.tsx`: halo classes from `focusZone`, `useFocusPulse` and `config.panel_focus_pulse` (`:69-74`). The terminal wrapper with `data-focus-zone="terminal"`, the halo classes, the fullscreen variant and `mousedown` focus is at `:394-407`. The session-switch effect (`:128-170`) runs on every `activeSessionId` change and ends with a double rAF `setFocusZone("terminal")` + `focusActive()`. The layout-preset effect (`:172-232`) resizes center and right on a session change. `terminalFullscreen` is read at `:318`.
- `QuakeTerminal.tsx` follows `activeSessionIdAtom` (`:32-33`). `RightPanel.tsx` reads it at `:61` and `:526`.
- `src/components/ui/resizable.tsx` wraps `react-resizable-panels` 4.11.0 (`Group`, `Panel`, `Separator`). The handle is `w-2` (8 px). The library exports `useGroupRef()` with `setLayout(layout)` / `getLayout()`, `Group.onLayoutChanged(layout: { [panelId]: number })`, and `Panel.minSize` as `number | string` with units `px | % | em | rem | vh | vw`.

Stores:

- `activeSessionIdAtom = atom<string | null>(null)` (`src/stores/workspace.ts:84`). `activeSessionAtom` (`:87`) and `activeWorkspaceAtom` (`:99`) derive from it. `sessionTabIdsAtom` is at `:151`.
- No writer uses a functional update on `activeSessionIdAtom` (grep for `activeSessionIdAtom, (` is empty). No component uses `useAtom(activeSessionIdAtom)`.
- `src/stores/layout.ts:3` imports `activeSessionIdAtom` from `./workspace`, so the new base atom must live in `workspace.ts` to avoid a cycle.
- `addAndActivateSessionAtom` (`src/stores/sessionActivation.ts:10`) adds the session to its workspace, marks it fresh, and sets it active.
- Soft close: `softCloseSessionAction` (`src/stores/sessionTabs.ts:91`) removes the tab (`:99-100`) and, when the session was active, activates the rightmost remaining tab (`:103-108`). `PendingSessionClose` (`:43`) stores `tabIndex`, `wasActive`, `prevActiveId`, `closeActiveId`. `undoSessionCloseAction` (`:148`) re-inserts the tab and re-activates when `wasActive` (`:168-170`). `finalizeSessionCloseAction` destroys the terminal.
- Delete: `pendingDeletes.ts` removes the tab (`:120`) and sets null when active (`:121`); undo re-activates (`:148`, `:179`). Workspace delete removes the tabs (`:222`) and sets null (`:223`); undo re-activates (`:249`, `:288`). Its tests mock `terminalService` with only `destroy` (`pendingDeletes.test.ts:13`, `pendingDeletesWorkspace.test.ts:13`, `pendingDeletesNotices.test.ts:13`).
- Cleanup after delete: `transitionAfterCleanupAction` (`src/stores/git.ts:321`) removes the tab (`:326`) and then activates the most recent session of the workspace (`:352`) or sets null (`:361`).
- `launchAndConsume(id, launchModes, fresh)` (`src/lib/launchMode.ts`) returns `"continue"` for a non-fresh session with no explicit mode. `handleSessionClick` (`Sidebar.tsx:596-612`) sets the launch mode to `"continue"` when the session has no terminal and is not fresh.
- TopBar: the effect that appends the active session to the tabs (`TopBar.tsx:292-297`), `handleSelectTab` sets the active session (`:378-380`), the tab strip render (`:475`), `isActive` (`:478`).
- Sidebar active marker: `shadow-[inset_2px_0_0_0_var(--color-primary)]` (`src/components/session/SessionRow.tsx:92`).

Shortcuts:

- `FocusZone` (`src/stores/shortcuts.ts:46`), `focusZoneAtom` (`:65`). `getVisibleZones` (`:198`), `detectCurrentZone` (`:204`), `focusZone(zone)` (`:214`) with the first-textarea blur at `:226-231`. `focus-left` / `focus-right` registry entries (`:431-444`). `nextSessionTab` / `prevSessionTab` set the active session (`:323-345`). Leader entries use `group: "session"` (`:473`, `:478`). Free leader keys: `i`, `j`, `k`, `u`, `y`, `z` (the registry uses `0 a b c d e f g h l m n o p q r s t v w x`, `shift+b`, `shift+w`).
- Leader arrow continuations work: `KEY_TO_CODE` maps `arrowleft`/`arrowright` to `ArrowLeft`/`ArrowRight` (`src/lib/keymap.ts:23`), `parseChord` parses `leader arrowleft` (`keymap.ts:63`), `resolveContinuation` matches a chord entry by `event.code` and Shift, never with Alt (`src/stores/leader.ts:89-117`), and the which-key `Kbd` shows `←`/`→` (`keymap.ts:154`). No entry uses `leader arrowleft`, `leader arrowright`, `leader i` or `leader u`.
- `Workspace.tsx:297-300` and `:338-341` blur `[data-focus-zone='terminal'] textarea` (the first match only).
- `useKeyboardShortcuts.ts:87` (leader raw passthrough) and `:145` (Tab) call `sendSpecialKeyToActive` and `focusActive` for the `center` region.
- vitest runs in the node environment (`vitest.config.ts`, include `src/**/*.test.ts`), so pure helpers and Jotai store actions are testable without a DOM.

Backend (no change needed):

- `resize_session_terminal` (`pty.rs:2457`), `terminal_focus` (`:2910`), `terminal_attach` (`:2975`) and `terminal_input` (`:2710`) are keyed by session id. The emitter keeps one subscriber per PTY (`terminal/emitter.rs:75-80`).

## Execution order

1. `src/lib/paneLayout.ts` + tests: types and pure helpers.
2. `src/stores/workspace.ts`: `paneLayoutAtom` and the derived read-write `activeSessionIdAtom`.
3. `src/stores/panes.ts` + tests: store actions.
4. `src/stores/sessionTabs.ts`, `src/stores/pendingDeletes.ts`, `src/stores/git.ts`: removal hooks and fallback guards.
5. `src/components/terminal/terminalService.ts`: pane hosts, `showInPane`, `fitPane`, `fitAllPanes`, focus listener, image gating, `cellCssWidth`.
6. `src/components/terminal/TerminalPane.tsx` (new) and `TerminalManager.tsx`: the pane row.
7. `src/components/layout/Workspace.tsx`: move the halo to the frames, keep the zone wrapper.
8. `src/stores/shortcuts.ts` + `Workspace.tsx`: blur every terminal textarea; add `leader ←`, `leader →`, `leader i`, `leader u`.
9. `src/components/layout/TopBar.tsx`: pane marker.
10. `docs/patterns.md`: navigation tiers (§1.6) and leader list (§1.3).

## Plan

### 1. Pure helpers — `src/lib/paneLayout.ts`

Types from design D9: `Pane`, `PaneLayout`. Functions, all pure, all returning a new layout or the same object when nothing changes:

- `initialPaneLayout()`: one pane `pane-0`, `sessionId: null`, `size: 100`, `focusedIndex: 0`, `nextPaneId: 1`.
- `focusedSessionId(layout)`, `paneIndexOf(layout, sessionId)`.
- `equalSizes(panes)`: every size `100 / N`.
- `activateSession(layout, id | null)`: the D1 write rule.
- `openPaneBeside(layout, sessionId, capacity)`: returns `{ layout, result: "focused" | "filled" | "opened" | "no-room" }`. `capacity` is the max pane count the row fits.
- `closePane(layout, index)`: the focus rule from the spec, equal sizes, no change with 1 pane.
- `removeSessions(layout, ids)`: removes the panes that hold any id. When no pane remains, returns one empty pane with a new id. Returns `{ layout, closedPane: boolean }`, where `closedPane` is true when the layout had 2 or more panes before.
- `reopenPaneAt(layout, sessionId, index, focus)`: undo helper, clamps the index, equal sizes.
- `focusPaneAt(layout, index)`, `neighborPaneIndex(layout, dir)`: returns `null` at an edge.
- `setPaneSizes(layout, sizes: Record<paneId, number>)`.
- `paneMinWidthPx(cellCssWidth)`: `60 * cellCssWidth + 20`. Constants `MIN_PANE_COLS = 60`, `PANE_FRAME_PX = 20`, `PANE_HANDLE_PX = 8`.
- `maxPaneCount(rowWidthPx, minPanePx)`: the largest `N >= 1` with `N * min + (N - 1) * 8 <= row`.
- `nextTabForPane(tabIds, layout)`: the first tab after the focused session, wrapping, that is in no pane, or `null`.
- `paneTabMarker(tabId, layout)`: `"focused"`, `"other"` or `null`; always `null` with 1 pane.

### 2. `src/stores/workspace.ts`

Replace `:84` with a primitive `paneLayoutAtom = atom<PaneLayout>(initialPaneLayout())` and a derived `activeSessionIdAtom = atom((get) => focusedSessionId(get(paneLayoutAtom)), (get, set, id: string | null) => set(paneLayoutAtom, activateSession(get(paneLayoutAtom), id)))`. One doc comment states the write rule (it is a WHY: writers rely on it). Add `paneCountAtom` (derived). Nothing else in the file changes.

### 3. Store actions — `src/stores/panes.ts`

All actions are Jotai write atoms over `paneLayoutAtom`:

- `openInNewPaneAction({ sessionId, capacity })`: when the session is not in a pane, has no terminal (`terminalService.hasTerminal`) and is not in `freshSessionsAtom`, set `sessionLaunchModeAtom[sessionId] = "continue"` first (same rule as `handleSessionClick`). Then apply `openPaneBeside`. On `"no-room"`, push the info toast from the spec through `toastsAtom`. Returns the result.
- `replaceFocusedPaneAction(sessionId)`: `set(activeSessionIdAtom, sessionId)`; exists so FRI-640 names the tab gesture explicitly.
- `closePaneAction(index)`, `closeFocusedPaneAction()`.
- `focusPaneAction(index)`, `focusPaneBySessionAction(sessionId)`, `focusNeighborPaneAction(dir)`: returns `true` when focus moved.
- `removeSessionsFromPanesAction(ids)`: returns `closedPane`. It must not call `terminalService` (the `pendingDeletes` tests mock it with `destroy` only).
- `setPaneSizesAction(sizes)`.

The capacity is measured outside the store by `measurePaneCapacity()` in `src/components/terminal/paneRoom.ts`: it reads the width of `[data-pane-row]` and calls `maxPaneCount(width, paneMinWidthPx(terminalService.cellCssWidth()))`. Without the element it returns 1.

### 4. Removal hooks

- `sessionTabs.ts` `softCloseSessionAction`: before the fallback, record `paneIndex` (`paneIndexOf`) and `wasMultiPane` (pane count >= 2) in `PendingSessionClose`, then call `removeSessionsFromPanesAction([sessionId])`. Run the rightmost-tab fallback (`:103-108`) only when no pane closed. `undoSessionCloseAction`: when `wasMultiPane` and `paneIndex >= 0`, apply `reopenPaneAt(layout, sessionId, paneIndex, wasActive)` instead of the `wasActive` activation.
- `pendingDeletes.ts:120-121` and `:222-223`: call `removeSessionsFromPanesAction` with the removed ids. Keep the `set(activeSessionIdAtom, null)` calls: with 2 or more panes they are no-ops by the D1 rule.
- `git.ts:326`: call `removeSessionsFromPanesAction([deletedSessionId])` and skip the activation at `:352` when it returns `true`. Keep the toast.

### 5. `terminalService.ts`

- Add `paneHosts: Map<string, HTMLDivElement>` and `paneKeys: Map<string, string>` (pane id to entry key) for the `center` region.
- `setPaneHost(paneId, el | null)`: on register, append the assigned entry container when it is elsewhere. On unregister, report unfocused and hide the pane's entry, and drop the pane from `paneKeys`.
- `showInPane(paneId, sessionId, cwd, mode, { focus })`: a center variant of `showTerminal`. It hides only the entry previously assigned to this pane, moves an existing container into this pane host, sets `display:flex`, records `paneKeys`, and runs `fit` + `paintAll` (+ `focusCanvas` when `focus`). For a new entry it creates the container inside this pane host. The end-of-create check (`:585-587`) becomes "hide when this key is no longer assigned to any pane".
- `clearPane(paneId)`: hide the assigned entry and drop the assignment (single empty pane, pending delete).
- `setFocusedPaneKey(key | null)`: sets `activeIds["center"]`. `TerminalManager` calls it whenever the focused pane changes, so `focusActive`, `fitActive` and `sendSpecialKeyToActive` keep their behavior.
- `fitPane(paneId)` and `fitAllPanes()`: `fit` + `paintAll` for assigned entries.
- `setCenterFocusListener(fn | null)`: the textarea `focus` handler of a `center` entry calls it with the entry key.
- A pure predicate in `src/components/terminal/paneVisibility.ts` replaces the active-id check in `drawImageRuns` and `isAnimationVisible` (design D5). Inputs: region hidden, container displayed, region, is the active quake key, is assigned to a pane.
- `cellCssWidth()`: `measureFont(TERM_FONT.family, TERM_FONT.size, TERM_FONT.lineHeight, dpr).cssWidth`.
- Remove `show`, `setHost` and `hideAll` for the `center` region only if no caller remains; the quake keeps `setHost(el, "quake")` and `hideAll("quake")` (`QuakeTerminal.tsx:88-99`).

### 6. `TerminalPane.tsx` and `TerminalManager.tsx`

- A pure `paneFrameClass({ focused, zoneFocused, pulseEnabled, pulsing, multiPane, fullscreen })` in `src/components/terminal/paneFrameClass.ts` returns the frame classes of design D4.
- `TerminalPane` props: `pane`, `index`, `focused`, `multiPane`. It renders the frame through `paneFrameClass`, the host div, the pending-delete card and the empty state. It runs today's show effect for its own session (`TerminalManager.tsx:46-73`), with `showInPane(..., { focus: focused })` and `clearPane` instead of `show` and `hideAll`. Session and workspace come from `workspacesAtom`. It owns a `ResizeObserver` that calls `fitPane(pane.id)` in a rAF, and `onMouseDown` that calls `focusPaneAction(index)`, `setFocusZone("terminal")` and `focusActive()`.
- `TerminalManager` renders a `ResizablePanelGroup` with `data-pane-row` around one `ResizablePanel` per pane (id = pane id, `defaultSize` = pane size, `minSize` = `${paneMinWidthPx}px` when 2 or more panes), with a `ResizableHandle` between neighbors. It always renders the group, also for 1 pane, so pane 1 never remounts when a second pane opens. `onLayoutChanged` calls `setPaneSizesAction`. An effect keyed on the pane id list calls `groupRef.current.setLayout(...)` from the stored sizes. It keeps the reading-mode subscription (now `fitAllPanes`) and the focus-zone effect, calls `setFocusedPaneKey` when the focused session changes, and registers the center focus listener (`focusPaneBySessionAction`).

### 7. `Workspace.tsx`

The wrapper (`:394-407`) keeps `data-focus-zone="terminal"`, the fullscreen classes and its `mousedown`. Its non-fullscreen classes become `flex-1 overflow-hidden` (no border, no padding). The halo computation (`:69-74`) moves into `TerminalPane`. `TerminalManager.tsx` drops its own `data-focus-zone` (the wrapper owns it). In fullscreen a single pane frame has no border; with 2 or more panes the frames keep theirs.

### 8. Shortcuts

- `focusZone()` (`shortcuts.ts:226-231`) and `Workspace.tsx:297-300`, `:338-341`: blur every `[data-focus-zone='terminal'] textarea` (`querySelectorAll`).
- `focus-left` / `focus-right` (`:431-444`) stay unchanged: `Alt+←/→` cycles zones only.
- New entries after `close-session` (`:478`), all `category: "session"`, `group: "session"`: `focus-pane-left` (`leader arrowleft`), `focus-pane-right` (`leader arrowright`), `open-tab-in-pane` (`leader i`) and `close-pane` (`leader u`). The focus entries call `focusNeighborPaneAction(dir)`; when it returns `true` they set the zone to `terminal` and call `focusActive()` in a rAF; at an edge they do nothing. `open-tab-in-pane` uses `nextTabForPane` and `measurePaneCapacity()`.

### 9. TopBar

In the tab map (`TopBar.tsx:475-490`), use `paneTabMarker` and add `shadow-[inset_0_-2px_0_0_var(--color-primary)]` for the focused pane session and `shadow-[inset_0_-2px_0_0_var(--color-muted-foreground)]` for other pane sessions. `handleSelectTab` stays: the D1 write rule already focuses the pane.

### 10. Docs

`docs/patterns.md` §1.3 leader list gains `leader ←/→` (pane focus) and `leader i/u`. §1.6 gains a row for moving between session panes (`leader ←/→`) and keeps `Alt+←/→` for modules. Do not touch `docs/shortcuts.md`.

## Builder coordination

One Builder group. The work is frontend only and sequential: the store model (steps 1-4) comes before the service and the components (steps 5-9).

## Per-phase risk

- [Steps 1-3: a writer depends on the old plain atom] → No functional updates exist. Keep `activeSessionIdAtom` exported from `workspace.ts` with the same name. Run the full vitest suite: `sessionActivation.test.ts`, `sessionSwitchFocus.test.ts` and the `pendingDeletes*` tests exercise writers.
- [Step 4: the fallback activation pulls a session into a pane] → `removeSessionsFromPanesAction` returns `closedPane`, and the callers skip their fallback on `true`. Store tests cover soft close, undo, delete and cleanup.
- [Step 5: a container moves while a spawn for it is pending] → `showInPane` returns early while the key is in `pending`, as `showTerminal` does. The pane effect re-runs when the spawn ends because the session object changes.
- [Step 5: a pane host unmounts while its entry is focused] → `setPaneHost(paneId, null)` reports unfocused first (same reason as `setHost(null)` today: WebKitGTK does not fire `blur` reliably on a detached element).
- [Step 6: the group remounts and re-parents every terminal] → Always render the group; reset sizes through `setLayout` instead of a `key` change.
- [Step 7: one pane looks different from today] → The single frame keeps today's class string. The walk compares it side by side.
- [Step 8: a leader arrow continuation is not recognized] → `KEY_TO_CODE` maps `arrowleft`/`arrowright` (`src/lib/keymap.ts:23`) and `resolveContinuation` (`src/stores/leader.ts`) matches by `event.code` and Shift. A `leader.test.ts` case covers `ArrowRight` resolving to `focus-pane-right`.

## Verification

- `cd src-tauri && cargo clippy -- -D warnings && cargo test` (no Rust change; confirms nothing broke).
- `npx tsc --noEmit`, `pnpm test`.
- Format check of touched files only; never a bare `cargo fmt`.
- Manual walk: see `tasks.md` group 9.
