Linear: FRI-640

Parent: FRI-589. Depends on FRI-639 (change `session-panes`), which adds the pane layout and its store actions. This change builds on that API and does not change it.

## Why

FRI-639 shows several session terminals side by side, but the only way to open a pane is `leader i`, which takes the next tab. The user cannot pick which session opens beside, cannot do it from the sidebar or the new-session modal, and has no visible action to send a pane session back to a tab. This change adds those entries. It is the second part of FRI-589.

## What Changes

- A plain click or `Enter` on a sidebar session keeps today's behavior: the session opens in the focused pane.
- `Ctrl+click` on a sidebar session, a collapsed-sidebar session icon or a TopBar tab opens that session beside, in a new pane.
- `Ctrl+Enter` on the selected sidebar session opens it beside. In the sidebar zone, with a session row selected, `Ctrl+Enter` no longer toggles the fullscreen terminal. Everywhere else `Ctrl+Enter` keeps toggling fullscreen.
- The new-session modal (`AgentPickerModal`) creates the session in the focused pane on `Enter`, as today, and beside on `Ctrl+Enter`. Its key hints list both.
- A new session created beside with no room for another pane opens in the focused pane, with an info toast.
- A new session menu opens by right-click on a sidebar session row or a TopBar tab, and, on the sidebar row, a hover button that runs the same first action directly. The menu shows `Open beside` for a session in no pane and `Move to tab` for a session in one of 2 or more panes. The sidebar menu also holds `Rename` and `Delete`. The TopBar menu also holds `Close tab`.
- `Move to tab` closes the session's pane. The session stays an open TopBar tab with its live terminal.
- Keyboard moves reuse the FRI-639 shortcuts: `leader u` moves the focused pane session to a tab, and `leader i` opens the next tab beside. No new registry entry is added.
- A move between pane and tab never restarts the agent and keeps the scrollback. The terminal is the same one, moved to another host.
- A new shared menu primitive `src/components/ui/dropdown-menu.tsx` on `@base-ui/react/menu` and `@base-ui/react/context-menu`. It closes the gap noted in `docs/design.md` §7.2.

## Capabilities

### New Capabilities

- `session-open-side`: the open-beside modifier for the sidebar, the collapsed sidebar and the TopBar tabs; `Ctrl+Enter` in the sidebar zone; the side-or-focused choice in the new-session modal; the session menu and its pane actions; the move from pane to tab.

### Modified Capabilities

None. The keyboard change (`Ctrl+Enter` in the sidebar zone) is an added requirement in `session-open-side`. `keyboard-shortcuts` "Navigation shortcuts" is already modified by the open change `session-panes`, so this change does not edit it a second time.

## Impact

- Frontend only. No backend command, migration or config key changes.
- New `src/lib/sessionOpenIntent.ts` (pure helpers) and `src/stores/sessionPlacement.ts` (store actions).
- New `src/components/ui/dropdown-menu.tsx` and `src/components/session/SessionMenu.tsx`.
- `src/components/session/SessionRow.tsx`: modifier click, `data-session-id`, context menu, quick-action hover button.
- `src/components/layout/Sidebar.tsx`: click and `Ctrl+Enter` routing, the menu guard in the two sidebar key handlers, the new-session placement, the collapsed-sidebar modifier click.
- `src/components/session/AgentPickerModal.tsx`: `onPick` gains a placement argument; `Ctrl+Enter` commits beside.
- `src/components/layout/TopBar.tsx`: modifier click and context menu on session tabs.
- `src/hooks/useKeyboardShortcuts.ts`: the fullscreen entry yields `Ctrl+Enter` to the sidebar when a session row is selected there.
- `docs/patterns.md` and `docs/design.md`: the open-beside modifier and the new menu primitive.
