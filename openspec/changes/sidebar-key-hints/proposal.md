Linear: FRI-649, FRI-650

## Why

Sidebar row actions (`Enter`, `Ctrl+Enter`, `r`, `d`) have no on-screen hint, so users do not discover them. The Tasks panel has a `leader t` shortcut to clear completed tasks, also with no hint. Both gaps are discoverability problems.

## What Changes

- FRI-649: while the sidebar has focus, a hint strip at the bottom of the workspaces card lists the main row actions. It shows only after keyboard use, not after a mouse press. It uses the existing `HintBar` and `Hint` components.
- FRI-650: the Tasks panel header shows the key of the existing `clear-completed-tasks` shortcut next to the clear-completed button. The key comes from the resolved registry, so a rebind updates it.
- No new shortcut and no change to any key handling.
- The expanded sidebar only. The collapsed icon rail has no hint strip.

## Capabilities

### New Capabilities
- `sidebar-key-hints`: the sidebar row-action hint strip and the Tasks header shortcut hint.

### Modified Capabilities

None. No existing requirement changes. The nearest spec, `session-open-side`, keeps owning the `Ctrl+Enter` behavior; the new spec only displays it.

## Impact

- `src/components/layout/Sidebar.tsx`: renders the hint strip.
- `src/components/tasks/TasksIsland.tsx`: renders the shortcut chip.
- New pure helper `src/lib/sidebarHints.ts` and its vitest file.
- No Rust, no database, no new shortcut, no config key.
