Linear: FRI-644

## Why

The user often needs a quick shell next to the agent panes, for example to run `git log` or check a path. Today the only shells are the quake overlay, which is tied to a session and hides the panes, and an external terminal. A plain shell in a pane keeps the agent visible while the user types.

## What Changes

- `Alt+}` opens a new pane beside the focused pane. The pane hosts a plain shell in the user's home directory.
- The shell pane is not a session. It has no database row, no TopBar tab and no entry in the saved layout. The app never restores it.
- Closing the pane kills its shell. When the shell exits (the user types `exit`), the pane closes.
- The shell pane takes part in pane focus, `Alt+Left` and `Alt+Right` navigation, `leader u` and the no-room capacity rule. Several shell panes can coexist.
- With a shell pane focused, the right panel and the quake overlay keep following the last focused session pane.
- A sidebar open, `Ctrl+Tab` and the other session writers never replace a shell pane. They target the last focused session pane.
- The layout always keeps at least one session pane, so a shell pane never stands alone and the start state stays reachable.
- A shell pane label reads `Shell` with no status dot, once the pane legend of FRI-643 exists.
- `Alt+}` is a rebindable action `open-shell-pane`. It matches a real Alt key only, so an AltGr-typed `}` never triggers it.
- The pane model gets a distinct shell marker. `sessionId: null` keeps meaning "empty session pane".
- The Rust side needs no change. It reuses `spawn_aux_shell` and `kill_aux_shell` with a non-session key.

## Capabilities

### New Capabilities

None. The behavior extends the pane model.

### Modified Capabilities

- `session-panes`: adds the requirements "Plain shell pane", "Shell pane lifecycle" and "Shell panes stay out of session flows". Modifies "Pane layout model", "The focused pane defines the active session", "Activating a session keeps the tab behavior", "Open a session in a new pane", "Close a pane without closing its session" and "A closed or deleted session leaves its pane", whose text becomes false once a pane can hold a shell.

## Impact

- `src/lib/paneLayout.ts`: shell marker on `Pane`, last-session memory on `PaneLayout`, and shell-aware helpers.
- `src/lib/layoutPersistence.ts`: `serializeLayout` skips shell panes explicitly.
- `src/stores/panes.ts`, `src/stores/shellDisposal.ts` (new, the disposer registry), `src/stores/shellPanes.ts` (new, the exit listener), `src/stores/shortcuts.ts`, `src/stores/quake.ts`: the open and close actions, the disposer, the exit listener, a keymap entry and the close-shortcut branch. `src/stores/workspace.ts` needs no change.
- `src/lib/shellPane.ts` (new): the shell key, spawn arguments and key matcher.
- Consumers that count panes switch to `sessionPaneCount`: `SessionMenu.tsx`, `SessionRow.tsx`, `src/stores/sessionPlacement.ts`, `src/stores/git.ts`, `src/stores/sessionTabs.ts`, `src/stores/pendingDeletes.ts`, `Workspace.tsx` and `panesLayoutRule.ts`.
- `src/hooks/useKeyboardShortcuts.ts`: the `Alt+}` handler.
- `src/components/terminal/terminalService.ts`, `TerminalPane.tsx`: render a shell in a center pane and resolve the focused terminal by pane id.
- `src/components/layout/TopBar.tsx` through `paneTabMarker`: shell panes add no marker.
- `src-tauri`: no change.
- Specs: `session-panes` delta. `session-layout-restore` already covers the saved shape and stays valid.
