Linear: FRI-639

## Why

The center area shows one session terminal at a time. A user who runs two or three agents in parallel has to switch tabs to watch each one. This change lets the center show several session terminals side by side, called panes. It is the first part of FRI-589.

## What Changes

- The center area holds an ordered list of 1 to N panes. Each pane shows one live session terminal. Panes are global: one layout can mix sessions from different workspaces.
- Exactly one pane is the focused pane. `activeSessionIdAtom` keeps its meaning: it returns the session of the focused pane. Its readers (right panel, quake, TopBar, status bar) follow the focused pane without changes.
- Activating a session keeps today's tab behavior. When the session is already in a pane, that pane becomes the focused pane. Otherwise the session replaces the session of the focused pane.
- A session is never shown in two panes at the same time.
- Each pane fits its own terminal and sends its own `resize_session_terminal`.
- The focused pane shows the focus halo when the terminal zone has focus. Other panes show the resting border.
- `Alt+←` and `Alt+→` move focus between panes inside the terminal zone. At the first or last pane they leave the zone, as today.
- New leader shortcuts: `leader ←` and `leader →` focus the neighbor pane from any zone. `leader i` opens the next open tab in a new pane beside the focused pane. `leader u` closes the focused pane.
- With 2 or more panes, a pane focus changes the right panel's content but not the layout widths, and `Ctrl+Tab` cycles the focused pane through the tabs that are in no other pane.
- Closing a pane does not close its session. The session stays an open TopBar tab with a live PTY.
- A new pane gets refused with a toast when the center area has no room for one more pane of at least 60 columns.
- Inline images and GIFs draw in every visible pane, not only in the focused one.
- The TopBar marks the tabs whose session is in a pane when more than one pane is open.
- With one pane, everything behaves exactly as today.
- Store actions for the next change: open a session in a new pane, replace the session of the focused pane, close a pane, focus a pane by index or direction. The pane state is an ordered list of session ids and widths plus a focused index, so FRI-641 can save it as is.

Out of scope:

- FRI-640: `Ctrl+click` and `Ctrl+Enter` in the sidebar, the side-or-tab choice in the new-session modal, a session menu, and a shortcut that moves a session between pane and tab.
- FRI-641: saving the pane layout and restoring it after a restart, with a queued relaunch of the Claude Code processes.

## Capabilities

### New Capabilities

- `session-panes`: the pane layout model, focus rules, per-pane fit, pane shortcuts, minimum pane width, the TopBar pane marker, and the store actions that open, replace, close and focus panes.

### Modified Capabilities

- `keyboard-shortcuts`: the requirement "Navigation shortcuts" changes. `Alt+←/→` walks the panes inside the terminal zone before it moves to the next zone, and `leader ←/→` focuses the neighbor pane.
- `terminal-wezterm`: the requirement "The canvas draws inline images" changes. Images and GIFs animate in every visible pane, not only in the active terminal.
- `quake-terminal`: the requirement "Per-region terminal rendering" changes. The `center` region holds one host per pane instead of one host.
- `reading-mode`: the requirement "Reading mode toggle follows the focused surface" changes. A change of the terminal reading flag makes every visible pane fit again, not only the active terminal.

## Impact

- Frontend only. No backend command, migration or config key changes. The backend already resizes, focuses and streams each session by session id.
- `src/components/terminal/terminalService.ts`: per-pane hosts, per-pane fit, image gating by pane visibility.
- `src/components/terminal/TerminalManager.tsx`: renders the pane row; a new `TerminalPane` component holds today's per-session effect.
- `src/components/layout/Workspace.tsx`: the halo border moves from the terminal wrapper to each pane frame; with 2 or more panes a pane focus applies no preset or collapse state.
- `src/stores/workspace.ts`: `activeSessionIdAtom` becomes a read-write atom derived from a new `paneLayoutAtom`.
- New `src/lib/paneLayout.ts` (pure helpers) and `src/stores/panes.ts` (store actions).
- `src/stores/sessionTabs.ts`, `src/stores/pendingDeletes.ts`, `src/stores/git.ts`: closing or deleting a session also removes it from its pane.
- `src/stores/shortcuts.ts`: pane-aware `Alt+←/→` and `Ctrl+Tab`, four leader entries, and a terminal blur that covers every pane.
- `src/components/layout/TopBar.tsx`: the pane marker on tabs.
- `docs/patterns.md`: navigation tiers and leader list.
