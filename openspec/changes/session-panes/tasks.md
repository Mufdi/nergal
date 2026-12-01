Read `implementation.md` first. It holds the verified anchors, the execution order and the per-step plan.

## 1. Pane layout helpers

- [ ] 1.1 Test (Red): `src/lib/paneLayout.test.ts` (node env) for "Start state", "Panes mix workspaces", "A session in a pane gets focus", "A session outside the panes replaces the focused pane", "Null clears a single pane", "Null with two panes changes nothing", "Open beside the focused pane" (`[s1, s2]` focused 0 + `s3` with capacity 3 gives `[s1, s3, s2]`, focused 1, sizes `100 / 3`), "Open a session that is already in a pane", "Open into the empty single pane", "No room refuses the open" (capacity 2), "Close the focused middle pane", "Close the focused first pane", "Close a pane that is not focused", "One pane does not close", "Closing a pane resets the sizes", "A drag stores the sizes" (`setPaneSizes`), `removeSessions` (pane closed with 2 panes and `closedPane: true`; single pane cleared and `closedPane: false`; every pane removed leaves one empty pane with a new id), `reopenPaneAt` (index clamped, focus kept or moved), `neighborPaneIndex` (`null` at both edges), "Room for panes with 8 px cells" (`paneMinWidthPx(8) === 500`, `maxPaneCount(1200, 500) === 2`), and `nextTabForPane` for "leader i opens the next tab", "leader i wraps around the tabs" and "leader i with every tab in a pane"
- [ ] 1.2 Implement the types and helpers in `src/lib/paneLayout.ts` (implementation.md step 1), with no Jotai and no DOM import

## 2. Active session and store actions

- [ ] 2.1 Test (Red): `src/stores/panes.test.ts` (node env, `vi.mock` of `@/components/terminal/terminalService` with `hasTerminal`) for "Reading the active session" (`activeSessionIdAtom` reads the focused pane), the four write rules through `store.set(activeSessionIdAtom, ...)`, `openInNewPaneAction` setting `sessionLaunchModeAtom[s5] = "continue"` for "Open an idle session resumes it" and leaving it unset for a fresh session, the `No room for another pane` toast on `"no-room"`, `closeFocusedPaneAction`, `focusNeighborPaneAction` returning `false` at an edge, and `setPaneSizesAction`
- [ ] 2.2 In `src/stores/workspace.ts`, replace the plain `activeSessionIdAtom` (`:84`) with `paneLayoutAtom` and the derived read-write `activeSessionIdAtom`; add `paneCountAtom`
- [ ] 2.3 Create `src/stores/panes.ts` with the actions of implementation.md step 3; keep `removeSessionsFromPanesAction` free of `terminalService` calls
- [ ] 2.4 Run the existing `sessionActivation.test.ts` and `sessionSwitchFocus.test.ts` unchanged; both stay green

## 3. Closed and deleted sessions leave their pane

- [ ] 3.1 Test (Red): store tests for "Soft close of a pane session" (`[s1, s2]` focused 1, tabs `[s1, s2, s3]`: layout `[s1]`, active `s1`), "Soft close with one pane keeps today's fallback" (layout `[s3]`), "Undo reopens the pane" (`[s1, s2]`, focused 1), "Delete of a pane session" through `transitionAfterCleanupAction` (`s4` in no pane), and the delete-with-grace and workspace-delete paths in `pendingDeletes.ts` removing their panes (extend the existing `pendingDeletes*.test.ts` files; their `terminalService` mock stays `destroy` only)
- [ ] 3.2 `src/stores/sessionTabs.ts`: record `paneIndex` and `wasMultiPane` in `PendingSessionClose`, remove the session from the panes, skip the rightmost-tab fallback when a pane closed, and reopen the pane on undo
- [ ] 3.3 `src/stores/pendingDeletes.ts` (`:120`, `:222`) and `src/stores/git.ts` (`:326`, guard on `:352`): call `removeSessionsFromPanesAction` and skip the cleanup activation when a pane closed

## 4. Terminal service panes

- [ ] 4.1 Test (Red): a pure predicate for "A GIF animates in a pane that is not focused": an entry assigned to a pane, displayed, in a visible region, counts as on screen whether or not it is the focused key; a quake entry counts only as the active quake key; a hidden region never counts (`src/components/terminal/paneVisibility.test.ts`)
- [ ] 4.2 Add the predicate in `src/components/terminal/paneVisibility.ts` and use it in `drawImageRuns` and `isAnimationVisible` (`terminalService.ts:1535`, `:1574`)
- [ ] 4.3 Add `setPaneHost`, `showInPane`, `clearPane`, `setFocusedPaneKey`, `fitPane`, `fitAllPanes`, `setCenterFocusListener` and `cellCssWidth` to `terminalService.ts` (implementation.md step 5); keep the quake path on `setHost` / `hideAll` / `showShell`
- [ ] 4.4 Add `measurePaneCapacity()` in `src/components/terminal/paneRoom.ts`

## 5. Pane row rendering and halo

- [ ] 5.1 Test (Red): a pure `paneFrameClass` helper for "Single pane frame" (exact class string `rounded-lg border-2 border-primary bg-terminal-surface p-2 nergal-panel-focus` with the terminal zone focused), "Only the focused pane shows the halo" (focused pane `border-primary`, others `border-border`, every pane `border-border` when the zone is `panel`), the pulse setting (accent only while pulsing when `panel_focus_pulse` is on), and the fullscreen rule (1 pane: no border; 2 panes: frames kept)
- [ ] 5.2 Create `src/components/terminal/TerminalPane.tsx` (frame, host, per-session show effect, `ResizeObserver` with `fitPane`, `mousedown` focus, pending-delete card, empty state)
- [ ] 5.3 Rewrite `src/components/terminal/TerminalManager.tsx` as the pane row: always a `ResizablePanelGroup` with `data-pane-row`, one panel per pane, handles between neighbors, `minSize` in px with 2 or more panes, `onLayoutChanged` to `setPaneSizesAction`, `setLayout` on pane list changes, `setFocusedPaneKey`, the center focus listener, `fitAllPanes` on the reading flag, and the focus-zone effect
- [ ] 5.4 `src/components/layout/Workspace.tsx` (`:394-407`): keep the zone wrapper, fullscreen classes and `mousedown`; drop its border and padding; move the halo logic (`:69-74`) into `TerminalPane`
- [ ] 5.5 Screenshot check: one pane vs main a65b7e9c (same frame, halo, padding, empty state), and three panes with the halo on the focused one

## 6. Pane shortcuts and focus routing

- [ ] 6.1 Test (Red): store tests for "Leader Right focuses the next pane", "Leader Left at the first pane changes nothing", "Leader Right from another zone", "leader Left focuses the previous pane" and "leader Right at the last pane does not wrap" through the registry handlers; a `leader.test.ts` case where `ArrowRight` and `ArrowLeft` resolve to `focus-pane-right` and `focus-pane-left` via `resolveContinuation`; a registry test that `focus-pane-left`, `focus-pane-right`, `open-tab-in-pane` and `close-pane` use `leader arrowleft`, `leader arrowright`, `leader i` and `leader u` in group `session`, that no other entry uses those keys, and that `focus-left` / `focus-right` keep `alt+arrowleft` / `alt+arrowright` unchanged ("Alt+Right still cycles zones with two panes")
- [ ] 6.2 `src/stores/shortcuts.ts`: add the `focus-pane-left`, `focus-pane-right`, `open-tab-in-pane` and `close-pane` entries after `close-session`; leave `focus-left` / `focus-right` unchanged
- [ ] 6.3 Blur every terminal textarea in `focusZone()` (`shortcuts.ts:226-231`) and in `Workspace.tsx:297-300`, `:338-341`; confirm by grep that no other first-textarea selector remains

## 7. TopBar pane marker

- [ ] 7.1 Test (Red): a pure `paneTabMarker(tabId, layout)` for "Underlines with two panes" (`"focused"`, `"other"`, `null`) and `null` for every tab with one pane; "Clicking a pane tab focuses its pane" through `store.set(activeSessionIdAtom, "s2")`
- [ ] 7.2 `src/components/layout/TopBar.tsx` (`:475-490`): add the inset underline classes from design D10

## 8. Docs

- [ ] 8.1 `docs/patterns.md`: add `leader ←/→`, `leader i` and `leader u` to the leader list (§1.3) and a pane row (`leader ←/→`) to the navigation tiers (§1.6); do not touch `docs/shortcuts.md`

## 9. Verification

- [ ] 9.1 `cd src-tauri && cargo clippy -- -D warnings && cargo test` (no Rust change expected; must stay green)
- [ ] 9.2 `npx tsc --noEmit` and `pnpm test`
- [ ] 9.3 Comment audit: `git diff -U0 a65b7e9c | grep -nE '^\+\s*(#|//|/\*|\*|\{/\*)'`; every added comment states a WHY
- [ ] 9.4 Path check: no real machine path in the change directory or the diff
- [ ] 9.5 Walk, one pane: switch tabs with clicks, `Ctrl+Tab` and `Ctrl+1..9`, close and undo a tab, toggle fullscreen; everything looks and behaves as on main
- [ ] 9.6 Walk, three panes: open 3 tabs, press `leader i` twice; three live terminals render side by side; typing in each reaches only its own session
- [ ] 9.7 Walk, focus: click each pane and use `leader ←/→`; the halo, the right panel, the TopBar workspace name and the quake overlay (`Ctrl+}`) follow the focused pane; `leader →` on the last pane does nothing; the which-key popover lists `←` and `→`; `Alt+←/→` still cycles sidebar, terminal and panel
- [ ] 9.8 Walk, resize: drag the handles; each Claude Code session redraws at its new width; a drag stops at about 60 columns; `leader f` caps every pane at 100 columns
- [ ] 9.9 Walk, close: `leader u` closes the focused pane and the session stays a TopBar tab; `leader i` brings it back with its scrollback and no restart; `Ctrl+W` on a pane session closes its pane and pulls no other session in; `Ctrl+Shift+T` reopens the pane
- [ ] 9.10 Walk, limits and images: with the right panel open on a narrow window, `leader i` shows `No room for another pane`; an animated GIF in a pane keeps playing after another pane takes focus
- [ ] 9.11 Walk, mixed workspaces: sessions from two workspaces sit side by side; the right panel and the TopBar workspace name switch with the focused pane
