Linear: FRI-641

Parent: FRI-589. Depends on FRI-639 (change `session-panes`), which adds the pane layout and is built and merged. Built after FRI-640 (change `session-open-side`) in the same batch, but it does not depend on it.

## Why

Today a restart loses every open session tab, and the user rebuilds the view by hand. With panes (FRI-639) that cost grows: the user loses the panes, their order and widths, and which pane had focus. This change saves that layout and restores it at the next start. It is the third part of FRI-589.

## What Changes

- The app saves the pane layout and the TopBar tabs: the pane sessions in order, the pane widths, the focused pane, and the tab order. It saves after each change, debounced, and once more when the window closes.
- The saved widths are the widths the user chose. A small window can squeeze the panes on screen, but it does not change the saved widths.
- At start, after the workspaces load, the app restores the saved layout. Every pane gets its session back, and every saved tab comes back.
- A session that was deleted, completed, or left pending delete while the app was closed is skipped. The remaining panes keep their relative widths.
- Every restored pane resumes its own conversation (launch mode `continue`).
- The agent processes of the restored panes start in a queue, one after another, never together. The focused pane starts first, then the others from left to right. The next start waits until the previous terminal shows its first text, or 8 seconds, or a start failure.
- A pane that waits for its turn shows `Waiting to resume`. A session that leaves its pane while it waits never starts from the queue.
- A restored pane that starts late takes the keyboard focus only when the terminal zone has the focus and no dialog is open.
- Restored tabs that are in no pane start nothing until the user opens them, as today.
- A session that the user opens during the queue starts at once; only restored panes wait.
- The restore runs once per app run, and only while the user has not opened a session yet.
- New SQLite table `session_layout` (migration `034`) holds the saved layout as one row.

## Capabilities

### New Capabilities

- `session-layout-restore`: the saved layout shape and its storage, the save triggers, the restore rules and filters, the queued relaunch, and the waiting placeholder.

### Modified Capabilities

None. `session-continuity` "Claude Code sessions resume their own conversation" already covers the `continue` launch. The start state of `session-panes` (one empty pane) still holds before the restore runs. `session-panes` is an open change, so this change adds its rules in its own capability instead of editing that one.

## Impact

- Backend: migration `src-tauri/migrations/034_session_layout.sql`, registered in the `migrate()` array of `src-tauri/src/db/mod.rs`; the schema version test moves from 33 to 34. New `src-tauri/src/db/session_layout.rs`, new commands `get_session_layout` and `save_session_layout`, registered in `src-tauri/src/lib.rs`.
- Frontend: new `src/lib/layoutPersistence.ts` (pure helpers), `src/lib/launchQueue.ts` (the queue), `src/stores/layoutPersistence.ts` (save and restore).
- `src/components/terminal/gatedSpawn.ts` (new, pure): the gated spawn order. `src/components/terminal/userResize.ts` (new, pure): marks a user resize.
- `src/components/terminal/terminalService.ts`: the pane spawn waits for its turn before it builds the terminal, and reports start, first text and failure to the queue; `destroy` drops a waiting session.
- `src/components/terminal/TerminalPane.tsx` (FRI-639): the `Waiting to resume` placeholder. `src/components/terminal/TerminalManager.tsx` (FRI-639): only a user resize writes the pane sizes, and the size reset applies the stored sizes.
- `src/stores/panes.ts` (FRI-639): one new action that replaces the whole layout.
- `src/components/layout/Sidebar.tsx`: the restore runs after `get_workspaces`. `src/App.tsx`: the close handler flushes a pending save.
- Risk tier critical: this change adds a schema migration. A rollback keeps migration slot `034` registered; the next migration is `035`.
