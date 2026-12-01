Read `implementation.md` first. It holds the verified anchors, the execution order and the per-step plan.

## 1. Pane layout helpers

- [ ] 1.1 Test (Red): `src/lib/paneLayout.test.ts` (node env) for "Start state", "Panes mix workspaces", "A session in a pane gets focus", "A session outside the panes replaces the focused pane", "Null clears a single pane", "Null with two panes changes nothing", "Open beside the focused pane" (`[s1, s2]` focused 0 + `s3` with capacity 3 gives `[s1, s3, s2]`, focused 1, sizes `100 / 3`), "Open a session that is already in a pane", "Open into the empty single pane", "No room refuses the open" (capacity 2), "Close the focused middle pane", "Close the focused first pane", "Close a pane that is not focused", "One pane does not close", "Closing a pane resets the sizes", "A drag stores the sizes" (`setPaneSizes`, and a call with other pane ids is ignored), `removeSessions` (`closedPane: true` only when a pane was removed from 2 or more; `false` for a session in no pane with 2 panes; a single pane cleared with `false`; every pane removed leaves one empty pane with a new id), `reopenPaneAt` ("Undo reopens the pane", "Undo of a session that is already back in a pane", "Undo into a single empty pane", index clamped), `neighborPaneIndex` (`null` at both edges), `paneWalk` for "Alt+Right walks to the next pane", "Alt+Right at the last pane leaves the zone", "Alt+Left at the first pane leaves the zone", "Entering the zone keeps the focused pane" and "One pane cycles zones as before", `cycleTabForFocusedPane` for "Ctrl+Tab skips sessions in other panes" and "Ctrl+Tab with every tab in a pane", "Room for panes with 8 px cells" (`paneMinWidthPx(8) === 500`, `maxPaneCount(1200, 500) === 2`), `clampedPaneMinPx` for "A shrinking row squeezes the panes" (`clampedPaneMinPx(1000, 3, 500) === 328`), `nextTabForPane` for "leader i opens the next tab", "leader i wraps around the tabs" and "leader i with every tab in a pane", and `paneTabMarker` for "Underlines with two panes"
- [ ] 1.2 Implement the types and helpers in `src/lib/paneLayout.ts` (implementation.md step 1), with no Jotai and no DOM import

## 2. Active session and store actions

- [ ] 2.1 Test (Red): `src/stores/panes.test.ts` (node env, no `terminalService` mock needed; `beforeEach` resets `paneLayoutAtom` to `initialPaneLayout()` and clears the other `appStore` atoms it touches) for "Reading the active session", the four write rules through `store.set(activeSessionIdAtom, ...)`, "Clicking a pane tab focuses its pane", "Ctrl+number focuses a pane session" (through `set(activeSessionIdAtom, "s2")`), the `No room for another pane` toast on `"no-room"`, `closeFocusedPaneAction`, `focusPaneBySessionAction` ignoring a session in no pane, `focusNeighborPaneAction` returning `false` at an edge, `reopenPaneAction`, and `setPaneSizesAction`
- [ ] 2.2 In `src/stores/workspace.ts`, replace the plain `activeSessionIdAtom` (`:84`) with `paneLayoutAtom` and the derived read-write `activeSessionIdAtom`; add `paneCountAtom`
- [ ] 2.3 Create `src/stores/panes.ts` with the actions of implementation.md step 3; no action calls `terminalService`
- [ ] 2.4 Run the existing `sessionActivation.test.ts` and `sessionSwitchFocus.test.ts` unchanged; both stay green

## 3. Closed and deleted sessions leave their pane

- [ ] 3.1 Test (Red): a new `src/stores/sessionTabs.test.ts` (`vi.mock("sileo")` with `action` and `dismiss`, fake timers, `beforeEach` resets `paneLayoutAtom`, `sessionTabIdsAtom` and `pendingSessionClosesAtom`) for "Soft close of a pane session" (layout `[s1]`, active `s1`), "Soft close with one pane keeps today's fallback" (layout `[s3]`), "Undo reopens the pane", "Undo of a session that is already back in a pane" and "Undo into a single empty pane"; extend `src/stores/pendingDeletes.test.ts` and `src/stores/pendingDeletesWorkspace.test.ts` (their `terminalService` mock stays `destroy` only) for the delete-with-grace and workspace-delete paths removing their panes; add `src/stores/gitCleanupPanes.test.ts` for "Delete of a pane session" and "Cleanup with two panes does not switch sessions" (toast description starts with `Session removed.`), and for the single-pane cleanup keeping `Switched to "s4".`
- [ ] 3.2 `src/stores/sessionTabs.ts`: record `paneIndex`, `wasMultiPane` and `wasFocusedPane` in `PendingSessionClose`, remove the session from the panes, skip the rightmost-tab fallback when `closedPane` is true, and restore through `reopenPaneAction` on undo
- [ ] 3.3 `src/stores/pendingDeletes.ts` (`:120`, `:222`): call `removeSessionsFromPanesAction`
- [ ] 3.4 `src/stores/git.ts` `transitionAfterCleanupAction`: read the pane count before the removal, call `removeSessionsFromPanesAction` at `:326`, and with 2 or more panes skip the activations and use the `Session removed.` description

## 4. Terminal service panes

- [ ] 4.1 Test (Red): `src/components/terminal/paneVisibility.test.ts` for the on-screen predicate behind "A GIF animates in a pane that is not focused": an entry assigned to a pane, displayed, in a visible region, counts as on screen whether or not it is the focused key; a quake entry counts only as the active quake key; a hidden region never counts
- [ ] 4.2 Add the predicate in `src/components/terminal/paneVisibility.ts` and use it in `drawImageRuns` and `isAnimationVisible` (`terminalService.ts:1535`, `:1574`)
- [ ] 4.3 Add `focusedCenterKey` (read from `appStore.get(paneLayoutAtom)` at call time, only for an assigned key) and route `focusActive`, `fitActive`, `sendSpecialKeyToActive` and `reportRegionUnfocused` for `center` through it
- [ ] 4.4 Add `setPaneHost`, `showInPane`, `clearPane`, `fitPane`, `fitAllPanes`, `setCenterFocusListener` and `cellCssWidth` with the assignment invariants of implementation.md step 5 (pending keys recorded, placement by current assignment at spawn end, `fit(entry)` always right after `entries.set`, deferred focus only for the current focused key, listener ignores unassigned keys); keep the quake path on `setHost` / `hideAll` / `showShell`
- [ ] 4.5 Add `measurePaneCapacity()` in `src/components/terminal/paneRoom.ts`

## 5. Pane row rendering and halo

- [ ] 5.1 Test (Red): `src/components/terminal/paneFrameClass.test.ts` for "Single pane frame" (exact class string `rounded-lg border-2 border-primary bg-terminal-surface p-2 nergal-panel-focus` plus `overflow-hidden` with the terminal zone focused), "Only the focused pane shows the halo" (focused pane `border-primary`, others `border-border`, every pane `border-border` when the zone is `panel`), the pulse setting (accent only while pulsing when `panel_focus_pulse` is on), and the fullscreen rule (1 pane: no border; 2 panes: frames kept)
- [ ] 5.2 Create `src/components/terminal/TerminalPane.tsx`: frame, host, per-session show effect (`clearPane` for no session, a `completed` session and a pending delete; functional `setFreshSessions`), `ResizeObserver` with `fitPane`, `mousedown` focus, pending-delete card with button focus only when the pane is focused and the zone is `terminal`, empty state
- [ ] 5.3 Rewrite `src/components/terminal/TerminalManager.tsx` as the pane row: always a `ResizablePanelGroup` with `data-pane-row`, one panel per pane, handles between neighbors, `minSize` from `clampedPaneMinPx` and a row `ResizeObserver` with 2 or more panes, `onLayoutChanged` to `setPaneSizesAction`, `setLayout(equalSizes(panes of this render))` on pane list changes, the center focus listener, `fitAllPanes` on the reading flag, and the focus-zone effect
- [ ] 5.4 `src/components/layout/Workspace.tsx` (`:394-407`): keep the zone wrapper, fullscreen classes and `mousedown`; non-fullscreen classes become `flex-1 overflow-visible`; move the halo logic (`:69-74`) into `TerminalPane`
- [ ] 5.5 Screenshot check: one pane vs main a65b7e9c with the panel glow setting on (same frame, unclipped glow, padding, empty state), and three panes with the halo on the focused one

## 6. Multi-pane layout rule

- [ ] 6.1 Test (Red): a pure helper `panesCollapseKey(paneCount, activeSessionId)` and a transition helper for the shared key copy (1 → 2 seeds `__panes__` from the focused session, 2 → 1 writes it back), covering "Back to one pane keeps the panel state"; a pure `shouldApplyPreset({ sessionChanged, presetChanged, paneCount })` covering "Focusing a pane keeps the widths" (false for a session change with 2 panes) and today's cases with 1 pane (`src/stores/panesLayoutRule.test.ts`)
- [ ] 6.2 Add `PANES_PANEL_KEY` in `src/stores/rightPanel.ts`, the helpers, and wire them into `Workspace.tsx` (`collapseKey` at `:92`, the paneCount transition effect, the early return in the preset effect at `:173-231`); keep the plan-review auto-open (`:136-153`)

## 7. Shortcuts and focus routing

- [ ] 7.1 Test (Red): store tests through the registry handlers for "Alt+Right walks to the next pane", "Alt+Left at the first pane leaves the zone" (with `document` stubbed for `getVisibleZones`, or by testing the handler's use of `paneWalk`), "Leader Right from another zone", "Leader Left at the first pane changes nothing", "leader Left focuses the previous pane", "leader Right at the last pane does not wrap", and "Ctrl+Tab skips sessions in other panes" through `nextSessionTab`; a `src/stores/leader.test.ts` case where `ArrowRight` and `ArrowLeft` resolve to `focus-pane-right` and `focus-pane-left`; a registry test that `focus-pane-left`, `focus-pane-right`, `open-tab-in-pane` and `close-pane` use `leader arrowleft`, `leader arrowright`, `leader i` and `leader u` in group `session`, and that no other entry uses those keys
- [ ] 7.2 `src/stores/shortcuts.ts`: `paneWalk` in `focus-left` / `focus-right`; `cycleTabForFocusedPane` in `nextSessionTab` / `prevSessionTab` with 2 or more panes; the four leader entries after `close-session`
- [ ] 7.3 Blur every terminal textarea in `focusZone()` (`shortcuts.ts:226-231`) and in `Workspace.tsx:297-300`, `:338-341`; confirm by grep that no other first-textarea selector remains

## 8. TopBar marker and docs

- [ ] 8.1 Test (Red): covered by the `paneTabMarker` cases in 1.1 ("Underlines with two panes", `null` with 1 pane)
- [ ] 8.2 `src/components/layout/TopBar.tsx` (`:475-490`): add the inset underline classes from design D10 through `paneTabMarker`
- [ ] 8.3 `docs/patterns.md`: add `leader ←/→`, `leader i` and `leader u` to the leader list (§1.3) and the pane walk of `Alt+←/→` to the navigation tiers (§1.6); do not touch `docs/shortcuts.md`

## 9. Verification

- [ ] 9.1 `cd src-tauri && cargo clippy -- -D warnings && cargo test` (no Rust change expected; must stay green)
- [ ] 9.2 `npx tsc --noEmit` and `pnpm test`
- [ ] 9.3 Comment audit: `git diff -U0 a65b7e9c | grep -nE '^\+\s*(#|//|/\*|\*|\{/\*)'`; every added comment states a WHY
- [ ] 9.4 Path check: no real machine path in the change directory or the diff
- [ ] 9.5 Walk, one pane: switch tabs with clicks, `Ctrl+Tab` and `Ctrl+1..9`, close and undo a tab, toggle fullscreen, open and close the right panel with the panel glow on; everything looks and behaves as on main
- [ ] 9.6 Walk, three panes: open 3 tabs, press `leader i` twice; three live terminals render side by side; typing in each reaches only its own session
- [ ] 9.7 Walk, focus: click the canvas of a pane that is not focused, then the frame padding of another one; each click focuses that pane and typing goes there. Press `leader i` on a tab with no terminal and, while it spawns, click another pane; the keyboard stays in the clicked pane when the spawn ends. Use `Alt+←/→`: it walks the panes and leaves to the sidebar or the right panel at the edges; `leader ←/→` moves between panes from the sidebar and stops at the edges; the which-key popover lists `←` and `→`
- [ ] 9.8 Walk, resize and limits: drag the handles; each Claude Code session redraws at its new width and a drag stops at about 60 columns. With 3 panes at the minimum, press `Ctrl+Shift+B`; the panes shrink, nothing paints over the right panel, and `leader i` shows `No room for another pane`. `leader f` caps every pane at 100 columns
- [ ] 9.9 Walk, close: `leader u` closes the focused pane and the session stays a TopBar tab; `leader i` brings it back with its scrollback and no restart; `Ctrl+W` on a pane session closes its pane and pulls no other session in; `Ctrl+Shift+T` reopens the pane
- [ ] 9.10 Walk, cycling: with tabs `[s1, s2, s3, s4]` and panes `[s1, s2]` focused on pane 1, `Ctrl+Tab` shows `s3`, then `s4` in pane 1 while pane 2 keeps `s2`; `Ctrl+1..9` on a session in pane 2 focuses pane 2
- [ ] 9.11 Walk, images and workspaces: an animated GIF in a pane keeps playing after another pane takes focus; sessions from two workspaces sit side by side, and the TopBar workspace name and the quake overlay (`Ctrl+}`) follow the focused pane
- [ ] 9.12 Walk, right panel: with 2 panes and the right panel open, focusing the other pane changes the panel content and keeps every width; closing a pane back to 1 keeps the panel open; with 1 pane, a session switch applies the session's preset as on main
