## 1. Key helpers and the shell key space

- [x] 1.1 Test (Red): "Alt+} matches a real Alt key", "Alt+Shift+BracketRight matches by code", "AltGr typing of } does not match", "Ctrl+Alt reports of AltGr do not match", plus `freeShellSpawnArgs("x1", {cols: 80, rows: 24})` returns `sessionId` `free`, `shellId` `x1`, `shellCwd` `~`, `cwd` null, `command` null and `autorun` false, plus `freeShellKey("x1")` returns `free::x1`, `parseFreeShellKey("free::x1")` returns `x1`, and `parseFreeShellKey("s1::shell-1")` returns `null`. Write them in `src/lib/shellPane.test.ts`.
- [x] 1.2 Create `src/lib/shellPane.ts` with `freeShellKey`, `parseFreeShellKey`, `freeShellSpawnArgs`, `isShellAssigned` and `isOpenShellPaneKey`. Test `isShellAssigned` in 1.1 too: true when the shell key is among the assigned keys, false otherwise.

## 2. Pane model

- [x] 2.1 Test (Red): "A shell pane is not an empty pane", "A focused shell pane keeps the last session", "The last session pane is gone", "A session outside the panes never replaces a shell pane", "A session in a pane gets focus from a shell pane", "Open into the empty single pane" with a shell present, "A session opens into the empty session pane beside a shell", "Undo of a close fills the empty session pane", "Deleting the only session leaves an empty session pane", "The last session pane does not close", "Several shell panes coexist", "Undo with a shell focused keeps the last session" (`reopenPaneAt` with `focus` false, `openPaneBeside` and the removal helpers keep `lastSessionPaneId`), "Cleanup beside a shell acts as with one pane" (`sessionPaneCount` is 1 for `[s1, shell]` and 2 for `[s1, shell, s2]`), "Reopen with focus fills and focuses the empty session pane" and the `focus` false variant (`focusedIndex` stays 1), a `removeSessions` case where the focused pane is removed beside a surviving shell (focus moves to the kept empty pane), "A start state with a shell pane" (`isStartState` true), `collapseCarry` returns null when a shell opens or closes (it compares `sessionPaneCount`), `activateSession` keeps the `shellId` of every shell pane on its shell-focused, existing-session and `null` branches, a `removeSessions` case with no shell pane that still returns a new pane id and `closedPane` true, "No room refuses the shell pane" (pure helper result), "Ctrl+Tab from a shell pane cycles the last session pane", "No TopBar marker with one session pane", "TopBar markers count session panes only". Add them to `src/lib/paneLayoutShell.test.ts`.
- [x] 2.2 Add `shellId` to `Pane`, `lastSessionPaneId` to `PaneLayout`, `isShellPane`, the last-session derivation and `focusedPaneKey` in `src/lib/paneLayout.ts`.
- [x] 2.3 Update `focusedSessionId`, `activateSession`, `openPaneBeside`, `reopenPaneAt`, `closePane`, `removeSessions` and `paneTabMarker` as the plan lists. Keep the existing `paneLayout*.test.ts` green.
- [x] 2.3a Add `sessionPaneCount` and switch the consumers of design D10 to it: SessionMenu, SessionRow, `moveSessionToTabAction`, git cleanup, soft close and its undo, `paneSlotOf` and the layout preset in Workspace. Keep the existing tests of those files green.
- [x] 2.3b Test (Red) for the changed consumers, one case each, in the existing harnesses: git cleanup with `[s1, shell]` takes the one-pane branch (`gitCleanupPanes.test.ts`), soft close and undo with `[s1, shell]` (`sessionTabs.test.ts`), and `paneSlotOf` with `[s1, shell]` returns null (`pendingDeletesPanes.test.ts`).
- [x] 2.4 Add `openShellPaneBeside`, `closeShellPane`, `shellIdsOf` and `removedShellIds`.

## 3. Persistence

- [x] 3.1 Test (Red): "The shell pane never saves", plus a saved layout whose focused pane is a shell pane maps `focused_index` to the last session pane, and `isStartState` is true for `[empty, shell:x1]` with no tabs and false for `[s1, shell:x1]`; `restoredLayout` keeps the shell panes after the restored session panes ("A shell opened before the restore survives it"). Add them to `src/lib/layoutPersistence.test.ts`.
- [x] 3.2 Make `serializeLayout` skip shell panes and map the focused index.

## 4. Pane store actions and teardown

- [x] 4.1 Test (Red): "Alt+} opens a shell pane beside the focused pane" (store level, with a spy disposer and capacity 3; the spawn arguments are pinned in 1.1 through `freeShellSpawnArgs`, because the `invoke` lives in the mocked terminal service), "Leader u closes the focused shell pane and kills its shell", "Exit closes the pane", "Exit of a focused shell pane focuses its left neighbor", "No room refuses the shell pane" (toast copy equals the session no-room copy), and a close through `closePaneAction` also calls the disposer once. Add them to `src/stores/panesShell.test.ts`.
- [x] 4.2 Create `src/stores/shellDisposal.ts` with the disposer registry and `src/stores/shellPanes.ts` with the `shell:exited` handler for `free::` ids.
- [x] 4.3a The disposer registered through `shellDisposal.ts` invokes `kill_aux_shell` and then the registered service disposer. The `shell:exited` handler and the close shortcuts call `focusActive()` after closing a focused shell pane.
- [x] 4.3 Add `openShellPaneAction` and `closeShellPaneAction` to `src/stores/panes.ts`. Call the disposer from `commitLayout`. Share the no-room toast with `openInNewPaneAction`. Make the focus-by-key action accept shell keys.

## 5. Rendering and terminal service

- [x] 5.1 Test (Red): `focusedPaneKey` returns the `free::` key for a focused shell pane and the session id for a session pane. Add it to `src/lib/paneLayoutShell.test.ts`. The DOM parts have no unit test (no jsdom). The walk covers them.
- [x] 5.2 Add `showShellInPane` and `disposeShellPane` to `src/components/terminal/terminalService.ts`. Resolve `focusedCenterKey` through `focusedPaneKey` and `paneKeys`.
- [x] 5.3 Branch `TerminalPane.tsx` for shell panes: spawn effect, no `clearPane`, no empty state, no waiting overlay.
- [x] 5.4 Register the disposer in `TerminalManager.tsx` and route the center focus listener through the key-based action.

## 6. Quake isolation

- [x] 6.1 Test (Red): "Quake ignores a shell pane exit". Import `src/stores/quake.ts` with a mocked `listen`, capture the `shell:exited` callback, call it with `free::x1`, and assert that no `invoke` of `kill_aux_shell` or `update_session_env_shells` runs and `quakeShellsAtom` holds no `free` key. Add it to `src/stores/quakeShellPane.test.ts`.
- [x] 6.2 Return early from the `shell:exited` listener in `src/stores/quake.ts` for `free::` ids.

## 7. Shortcut wiring

- [x] 7.1 Test (Red): "Alt+Arrow walks through shell panes" (`paneWalk` over a layout with a shell pane), "Leader w closes a focused shell pane" and "Ctrl+W closes a focused shell pane" (store level: call the registry handlers through the `press()` pattern of `paneShortcuts.test.ts`, with `sileo.action` mocked, and assert the layout is `[s1]`, `sileo.action` is not called, the disposer runs once and `invoke("kill_aux_shell", {sessionId: "free", shellId: "x1"})` is called; also assert that with the sidebar zone focused, Ctrl+W soft-closes `s1` and keeps the shell pane; and `terminalService.focusActive` is called after a close of the focused shell pane; the pure helper `focusedShellId` returns the shell id to close, or null), and a registry check that `open-shell-pane` exists with keys `alt+}` and that `parseKeys("alt+}")` is `null`. Add them to `src/stores/shellShortcuts.test.ts`.
- [x] 7.2 Add `openShellPane`, the registry entry and the shell-focused branch of `close-session` and `closeCurrentTab` in `src/stores/shortcuts.ts`: when `focusedShellId(layout)` is set, call `closeShellPaneAction` and return.
- [x] 7.3 Add the Alt+} block to `src/hooks/useKeyboardShortcuts.ts`, skipped when `overrides["open-shell-pane"]` is set.
- [x] 7.4 Add one row for `Alt+}` and one line about `Ctrl+W` closing a focused shell pane to `docs/patterns.md` section 1, and name `Alt+}` in the special-cased shortcuts list (section 1.8). Do not edit `docs/shortcuts.md`.

## 8. Pane label (depends on FRI-643)

- [x] 8.1 Apply only after the FRI-643 label helper is in the integration branch. Screenshot check: the shell pane label reads `Shell` and shows no status dot, against the scenario "The label of a shell pane". (user walk 2026-12-02, row G1)
- [x] 8.2 Make the label helper return `Shell` and no dot for a pane with `shellId`.

## 9. Verification

- [x] 9.1 `cd src-tauri && cargo clippy -- -D warnings && cargo test` (no Rust change expected). (passed on the batch branch, 2026-12-02)
- [x] 9.2 `npx tsc --noEmit` and `pnpm test`.
- [x] 9.3 Comment audit: `git diff -U0 <base> | grep -nE '^\+\s*(#|//|/\*|\*|\{/\*)'` and drop every comment that restates the code below it.
- [x] 9.4 Path audit: run the repo's local-path check over the diff and the change directory, so no real machine path remains.
- [x] 9.5 Walk, open: press `Alt+}` with two session panes. A shell pane opens to the right of the focused pane. `pwd` prints the home directory. (user walk 2026-12-02, row G1)
- [x] 9.6 Walk, navigation: `Alt+Left` and `Alt+Right` move through the shell pane. With the shell focused, the right panel still shows the last session. (user walk 2026-12-02, row G1 for the right panel; Alt+Left and Alt+Right by the test `src/stores/shellShortcuts.test.ts`, "moves through the shell pane in the terminal zone")
- [x] 9.7 Walk, sidebar: click a session that is in no pane while the shell is focused. The session replaces the last session pane and the shell pane stays. (user walk 2026-12-02, row G2)
- [x] 9.8 Walk, close: `leader u` on the shell pane closes it. Type `exit` in a second shell pane. That pane closes. (user walk 2026-12-02, row G3; test: `src/stores/panesShell.test.ts`, "leader u closes the focused shell pane and kills the shell once")
- [x] 9.9 Walk, AltGr: on a Latin American layout, a plain AltGr `}` types `}` in the shell and opens no pane. (user walk 2026-12-02, row G5; test: `src/lib/shellPane.test.ts`, "does not match AltGr typing of }")
- [x] 9.10 Walk, restart: with a shell pane open, restart the app. The shell pane is gone and the session panes return. (user walk 2026-12-02, row G4; test: `src/lib/layoutPersistence.test.ts`, "never saves the shell pane")
- [x] 9.11 Walk, Ctrl+W: with a shell pane focused and a command running, press `Ctrl+W`. The pane closes and the command dies. Press `leader .` then `Ctrl+W` in a new shell pane to confirm the key reaches the shell. (user walk 2026-12-02, row G3; test: `src/stores/shellShortcuts.test.ts`, "Ctrl+W closes it in the terminal zone")
- [x] 9.12 Walk, writers: with the shell focused, send a command-palette template. The text lands in the last session pane, which the right panel shows. (user walk 2026-12-02, row G1; test: `src/lib/paneLayoutShell.test.ts`, "keeps the last session when the shell pane takes focus")
- [x] 9.13 Walk, refocus: type `exit` in a focused shell pane, then type. The keys reach the pane that got focus, with no click. (test: `src/stores/panesShell.test.ts`, "focuses the left neighbor when the focused shell pane exits and refocuses the terminal")
- [x] 9.14 Walk, sidebar Ctrl+W: with the shell as the focused pane and the sidebar zone focused, `Ctrl+W` soft-closes the session, not the shell. (test: `src/stores/shellShortcuts.test.ts`, "Ctrl+W in the sidebar zone soft-closes the session and keeps the shell pane")
