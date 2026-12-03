# Implementation Plan: free-shell-pane

> Grounded in the codebase of this worktree, symbols verified 2026-12-02. Behavior (not only symbol existence) was read for the load-bearing claims below.

## Verified codebase facts (do not re-assume)

Pane model:
- `Pane` is `{ id, sessionId: string | null, size }` and `PaneLayout` is `{ panes, focusedIndex, nextPaneId }` (src/lib/paneLayout.ts:3-13). Tests build these as literals, so new fields must be optional.
- `focusedSessionId` reads `panes[focusedIndex]?.sessionId` (paneLayout.ts:38-40). `tabAfterFocused` calls it (paneLayout.ts:173-185), so `Ctrl+Tab` follows its result.
- `activateSession` replaces `focusedIndex` with `setSessionAt` when the session is in no pane (paneLayout.ts:58-66). `null` clears only when `panes.length === 1` (paneLayout.ts:59-62).
- `openPaneBeside` fills a lone pane whose session is `null` (paneLayout.ts:75-77). It returns `no-room` when `panes.length + 1 > capacity` (paneLayout.ts:78). New ids are `pane-${nextPaneId}` (paneLayout.ts:81).
- `reopenPaneAt` has the same lone-null fill (paneLayout.ts:145-147).
- `closePane` refuses when `panes.length <= 1` and picks the left neighbor when the focused pane closes (paneLayout.ts:88-95).
- `removeSessions` keeps `sessionId === null` panes in `survivors` (paneLayout.ts:102). A single pane clears to `null` (paneLayout.ts:105-107).
- `paneTabMarker` returns `null` below 2 panes and else compares the index with `focusedIndex` (paneLayout.ts:222-227). TopBar calls it at TopBar.tsx:542.
- `serializeLayout` skips panes with `sessionId === null` (src/lib/layoutPersistence.ts:21-25). `isStartState` needs `panes.length === 1` (layoutPersistence.ts:78-80).
- `commitLayout` is the single write path for pane actions and carries the collapse key (src/stores/panes.ts:23-32). `openInNewPaneAction` sets the no-room toast (panes.ts:34-49). `focusPaneBySessionAction` finds the pane by session id (panes.ts:67-71).
- `activeSessionIdAtom` reads `focusedSessionId(paneLayoutAtom)` and writes through `activateSession` (src/stores/workspace.ts:94-97).
- `measurePaneCapacity` reads `[data-pane-row]` and the right panel width (src/components/terminal/paneRoom.ts:5-14).

Rust (no change planned):
- `spawn_aux_shell` takes `session_id`, `shell_id`, `cwd`, `shell_cwd`, `base_dir`, grid size and `command`, `autorun` (src-tauri/src/pty.rs:1982-1997). `find_session` may return `None` (pty.rs:2001-2004). `refuse_launch(None, None)` passes (src-tauri/src/commands/workspaces_sessions.rs:597-613).
- `shell_cwd` is trimmed, `~`-expanded by `expand_home` and must be a directory (pty.rs:2015-2032).
- The command reserves `session_ptys[term_id]` first, so it is idempotent (pty.rs:2047-2053). It spawns with `agent_session = false` (pty.rs:2057-2070) and pushes `term_id` to `aux_shells[session_id]` (pty.rs:2077-2083).
- `kill_aux_shell` removes `session_ptys`, the line tracker and the `aux_shells` entry (pty.rs:2126-2155).
- `shell:exited` is emitted on EOF with the terminal id (pty.rs:1388). Terminal ids with `::` skip the foreground probe (pty.rs:655, 665).

Terminal service:
- `focusedCenterKey` is `focusedSessionId(layout)` gated by `isAssigned` (src/components/terminal/terminalService.ts:341-344). `isAssigned` scans `paneKeys` values (terminalService.ts:328-331). `activeEntry("center")` uses it (terminalService.ts:346-349).
- `showInPane` sets `paneKeys` and calls `showTerminal` with `gated: true` (terminalService.ts:389-421). `showShell` is the quake variant and builds the key `${sessionId}::${shellId}` (terminalService.ts:447-481).
- `showTerminal` is generic over `key`, `region`, `ownerSessionId`, `paneId`, `gated` and `spawn` (terminalService.ts:483-495). It calls `terminalReadyListener(key)` for center terminals (terminalService.ts:731).
- `dropShellEntry(sessionId, shellId)` disposes one entry by key (terminalService.ts:775-784). `setPaneHost` clears `paneKeys[paneId]` on unmount (terminalService.ts:351-367). `clearPane` deletes `paneKeys[paneId]` (terminalService.ts:381-387).
- `restoreFocusTerminalReady(sessionId)` forwards to `focusClaim.terminalReady` (src/stores/layoutPersistence.ts:51-54). A shell key is never armed, so it is ignored there.

Components and shortcuts:
- `TerminalPane` runs `clearPane(pane.id)` when `sessionId` is null (TerminalPane.tsx:69-73) and shows the empty state when `!sessionId` (TerminalPane.tsx:173-178). Both would break a shell pane.
- `TerminalManager` renders one `TerminalPane` per pane and wires `setCenterFocusListener` to `focusPaneBySession` (TerminalManager.tsx:70-73, 123-141).
- The Ctrl+} block sits at useKeyboardShortcuts.ts:300-317 and reads `overrides` (line 47). The registry loop starts at line 319.
- `toggle-quake` registry entry: shortcuts.ts:482. `toggleQuake` is shortcuts.ts:250 and needs an active session (shortcuts.ts:252-260).
- `walkFocus`, `focusPaneBeside`, `openNextTabInPane`, `closeFocusedPane` are shortcuts.ts:331-365. `closeCurrentTab` is shortcuts.ts:424-449. `close-session` is shortcuts.ts:511-515.
- `shell:exited` listener in quake: quake.ts:165-168. `splitTermId` is quake.ts:156-160. `removeShell` calls `persistShells(sessionId)` (quake.ts:67-82).
- `moveSessionToTabAction` closes a pane when `panes.length >= 2` (src/stores/sessionPlacement.ts:46-52). `paneSlotOf` returns null below 2 panes (src/stores/pendingDeletes.ts:106-110). `softCloseSession` reads `panes.length >= 2` (src/stores/sessionTabs.ts:105).

## Execution order

1. `src/lib/shellPane.ts` (new): key constants, `freeShellKey`, `parseFreeShellKey`, `isOpenShellPaneKey`. Tests first.
2. `src/lib/paneLayout.ts`: model fields and helpers. Tests first.
3. `src/lib/layoutPersistence.ts`: `serializeLayout` rule.
4. `src/stores/shellPanes.ts` (new): the disposer registry. `src/stores/panes.ts`: `openShellPaneAction`, `closeShellPaneAction`, teardown in `commitLayout`, key-based focus.
5. `src/stores/workspace.ts`: no code change expected. Verify `activeSessionIdAtom` follows the new `focusedSessionId`.
6. `src/components/terminal/terminalService.ts`: `showShellInPane`, `disposeShellPane`, `focusedCenterKey` by pane.
7. `src/components/terminal/TerminalPane.tsx`, `TerminalManager.tsx`: shell branch, disposer registration, key-based focus listener.
8. `src/stores/quake.ts`: ignore `free::` exits. New listener for pane shells.
9. `src/hooks/useKeyboardShortcuts.ts`, `src/stores/shortcuts.ts`: key handler, registry entry, shell-focused guards.
10. `docs/patterns.md` section 1: one row. Never edit `docs/shortcuts.md`.
11. Label task (FRI-643 dependent): only after the 643 label helper is in the integration branch.

## Plan

### src/lib/shellPane.ts (new, pure)
- Constants: owner id `free`, key separator `::`.
- `freeShellKey(shellId)` returns `free::<shellId>`. `parseFreeShellKey(termId)` returns the shell id or `null`. Reuse the same split rule as `splitTermId` (quake.ts:156-160) and test both.
- `freeShellSpawnArgs(shellId, grid)` returns the `spawn_aux_shell` argument object: `sessionId` `free`, the shell id, `cwd` null, `shellCwd` `~`, `baseDir` null, `command` null, `autorun` false, plus the grid. `showShellInPane` calls it, so a test can pin the arguments.
- `isOpenShellPaneKey(e)` takes `{ key, code, altKey, ctrlKey, metaKey, shiftKey }`. It returns the D8 rule.

### src/lib/paneLayout.ts (pure)
- Add `shellId?: string` to `Pane` and `lastSessionPaneId?: string` to `PaneLayout`. Add `isShellPane`.
- Add `sessionPaneIndexes`/`lastSessionPaneIndex(layout)`: focused index when it holds a session pane, else the index of `lastSessionPaneId`, else nearest left session pane, else nearest right.
- `focusedSessionId`: session of `lastSessionPaneIndex`. This keeps one definition for every reader.
- A private `remember(layout)` sets `lastSessionPaneId` when the focused pane is a session pane. Call it on every return that changes `focusedIndex` or the panes: `focusPaneAt`, `openPaneBeside`, `closePane`, `removeSessions`, `reopenPaneAt`, `activateSession`.
- `activateSession`: when the focused pane is a shell pane and the session is in no pane, write the session into `lastSessionPaneIndex` and set `focusedIndex` to it. The `null` branch stays.
- `openPaneBeside` and `reopenPaneAt`: replace "one pane, null session" with "the only session pane has a null session". After the fill, focus that pane in `openPaneBeside` and in `reopenPaneAt` with `focus` true. `reopenPaneAt` with `focus` false keeps `focusedIndex`.
- `closePane`: refuse when the target is the only session pane. Keep the left-neighbor focus rule.
- `focusedShellId(layout)` returns the focused shell pane's id or null. `isStartState` (layoutPersistence.ts:78-80) counts session panes only.
- `collapseCarry` and the collapse key in Workspace.tsx:91 and panesLayoutRule.ts use `sessionPaneCount`.
- `removeSessions`: only when a shell pane survives and no session pane would, keep the first removed pane (set to `null`) and drop the other removed panes, with `closedPane: false`. With no shell pane the function returns what it returns today (paneLayout.test.ts:179-183 requires a new pane id).
- `openPaneBeside`, `reopenPaneAt` and the empty branch of `removeSessions` spread the previous layout so `lastSessionPaneId` survives (paneLayout.ts:83, 110-114, 153 build new objects today).
- Add `sessionPaneCount(layout)` and use it in the consumers listed in design D10: SessionMenu.tsx:37, SessionRow.tsx:105, sessionPlacement.ts:50, git.ts:334, sessionTabs.ts:105, pendingDeletes.ts:107 and Workspace.tsx `paneCount` for the preset.
- New: `openShellPaneBeside(layout, shellId, capacity)` returns `{ layout, result: "opened" | "no-room" }`. It inserts at `focusedIndex + 1`, sets equal sizes, focuses it and keeps `lastSessionPaneId` as the current last session pane. `shellIdsOf(layout)` and `removedShellIds(prev, next)` return shell ids. `closeShellPane(layout, shellId)` finds the index and calls `closePane`.
- `paneTabMarker`: return `null` when the layout has fewer than 2 session panes.
- `collapseCarry` compares `sessionPaneCount(prev)` with `sessionPaneCount(next)`. `restoredLayout` appends the current shell panes after the restored session panes. Leave `paneCapacity`, `neighborPaneIndex`, `paneWalk`, `setPaneSizes` as they are. They count all panes by design (capacity) or do not read the count.

### src/lib/layoutPersistence.ts
- `serializeLayout`: skip shell panes explicitly. When the focused pane is a shell pane, `focused_index` is the position of `lastSessionPaneIndex` among the saved panes.

### src/stores/panes.ts, shellPanes.ts
- `shellPanes.ts` exports `setShellDisposer(fn | null)` and `disposeShells(ids)`.
- `commitLayout` calls `disposeShells(removedShellIds(prev, next))` after the set. This is the only teardown call site.
- `openShellPaneAction({ shellId, capacity })` mirrors `openInNewPaneAction`, with the same toast copy. Extract the toast to a shared function so the two cannot drift.
- `closeShellPaneAction(shellId)` closes the pane by shell id.
- `focusPaneBySessionAction` becomes `focusPaneByKeyAction`: it accepts a session id or a `free::` key. Keep the old export name as an alias if other files import it.

### Terminal service and components
- `terminalService.showShellInPane(paneId, shellId)`: sets `paneKeys[paneId] = freeShellKey(shellId)` and calls `showTerminal` with `region: "center"`, `ownerSessionId: "free"`, `gated: false` and a spawn that invokes `spawn_aux_shell` with `sessionId: "free"`, `shellCwd: "~"`, `cwd: null`, `command: null`, `autorun: false`.
- `terminalService.disposeShellPane(shellId)`: calls `dropShellEntry("free", shellId)` only. The `kill_aux_shell` invoke (ignore errors, as quake does at quake.ts:70) lives in the `shellPanes.ts` disposer, so store tests can see it.
- In `showShellInPane`, after `await showTerminal(...)` (the entry exists by then, `runGatedSpawn` never rejects): when `isShellAssigned(paneKeys.values(), shellId)` is false, invoke `kill_aux_shell` and call `dropShellEntry`. Also delete any `paneKeys` entry for that key.
- `focusedCenterKey`: resolve the focused pane, then use `paneKeys.get(pane.id)` for a shell pane and `sessionId` for a session pane. A small pure helper `focusedPaneKey(layout)` in paneLayout.ts returns the key, and the service keeps the `isAssigned` check.
- `TerminalPane`: split the effects. For `pane.shellId`, one effect calls `showShellInPane`. The session effect must return before `clearPane`. The empty state renders only for non-shell panes. `waiting` stays false for shells.
- `TerminalManager`: register `setShellDisposer(terminalService.disposeShellPane)`.
- Listener on `shell:exited` (put it in `shellPanes.ts` or `panes.ts`, not in the component): parse with `parseFreeShellKey` and set `closeShellPaneAction`.

### Quake and shortcuts
- quake.ts:165: return early when `parseFreeShellKey(termId)` is not null.
- useKeyboardShortcuts.ts: add the Alt+} block after the Ctrl+} block. It is skipped when `overrides["open-shell-pane"]` is set. It calls `preventDefault`, `stopPropagation` and the handler.
- shortcuts.ts: export `openShellPane()`. It generates the shell id with `crypto.randomUUID()`, reads `measurePaneCapacity()`, sets the action and calls `focusZone("terminal")` unless the result is `no-room`. Add the registry entry `open-shell-pane` with `keys: "alt+}"`, category `navigation`, handler `openShellPane`. In `close-session` and `closeCurrentTab`, close the focused shell pane when `focusedShellId(layout)` is set and `focusZoneAtom` is `"terminal"`. After the close, call `terminalService.focusActive()`. The `shell:exited` handler does the same when the closed pane was focused and the zone is `terminal`. docs/patterns.md section 1 also notes that Ctrl+W closes a focused shell pane and that `leader .` passes a key to the terminal.
- Check `parseKeys("alt+}")` returns `null` like `ctrl+}` (keymap.ts:68-82). Check the palette and Settings keymap list accept the entry.
- docs/patterns.md section 1: add one row for `Alt+}`. Do not touch docs/shortcuts.md.

## Per-phase risk

- [Optional fields leave the new `lastSessionPaneId` unset after `restoredLayout`] → `lastSessionPaneIndex` derives from the focused pane first. The memory only matters with a shell focused, and a shell cannot exist before the first open.
- [A helper forgets `remember` and the memory goes stale] → Tests walk each helper with a shell pane. The derivation falls back to the nearest session pane, so the result is never a shell.
- [`TerminalPane` effect order: `setPaneHost` runs before `showShellInPane`] → Follow the existing session path. `showTerminal` returns when the host is missing (terminalService.ts:524-525), so call it from an effect that runs after `setPaneHost`.
- [Double teardown: close path and `shell:exited` both call `kill_aux_shell`] → The command is idempotent for a missing id (pty.rs:2132-2143). `dropShellEntry` returns when the entry is gone (terminalService.ts:777).
- [Rename of `focusPaneBySessionAction` breaks imports] → Grep the importers before renaming. Keep the old name if more than TerminalManager uses it.
- [AltGr layouts] → Unit tests on `isOpenShellPaneKey`, plus one walk step on a Latin American layout.
- [rustfmt] → No Rust file changes, so no rustfmt run is needed. If a Rust file changes, run `rustfmt --edition 2024 --config skip_children=true <files>`.
- [Comments] → WHY-only. Audit with `git diff -U0 <base> | grep -nE '^\+\s*(#|//|/\*|\*|\{/\*)'` before closing.

## Verification

- `cd src-tauri && cargo clippy -- -D warnings && cargo test` (no Rust change, run to confirm).
- `npx tsc --noEmit`
- `pnpm test`
- Manual walk in the built app: see the last group of tasks.md.
