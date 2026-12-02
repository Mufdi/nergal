## Context

FRI-639 (`session-panes`) is built and merged. It holds the center layout in `paneLayoutAtom = { panes: [{ id, sessionId, size }], focusedIndex, nextPaneId }` (`src/stores/workspace.ts:90`). Its design D9 shapes the layout so this change can save `panes[].sessionId`, `panes[].size` and `focusedIndex`, and rebuild the pane ids on load. The TopBar tabs live in `sessionTabIdsAtom` (`src/stores/workspace.ts:165`). Both are in-memory atoms today. After a restart the tabs are empty, the layout is one empty pane, and the sidebar holds focus (`Workspace.tsx:229-242`).

Boot order today: `WorkspacesView` runs `get_workspaces` once on mount and fills `workspacesAtom` (`Sidebar.tsx:432-444`). `WorkspacesView` also mounts while the sidebar is collapsed, and it can mount again when the sidebar expands; the effect comments on that re-mount (`:436-437`).

PTYs die with the app. Reopening a session with launch mode `continue` resumes its own conversation (`session-continuity`, "Claude Code sessions resume their own conversation"; `start_claude_session`, `pty.rs:1557`). A pane spawns its terminal when it shows a session: `showInPane` (`terminalService.ts:377-408`) calls `showTerminal` (`:470-718`). `showTerminal` reserves the key, creates the container, measures the grid, awaits `start_claude_session`, attaches a `Channel` and registers the entry.

The pane widths come from `react-resizable-panels` 4.11. Its `Group` fires `onLayoutChanged` for every committed layout, not only for a drag (`node_modules/react-resizable-panels/dist/react-resizable-panels.js`, the `Group` subscription and the `ResizeObserver` in the group mount). A window resize revalidates the layout against the panel `minSize` and fires `onLayoutChanged` with the clamped sizes. FRI-639 writes every `onLayoutChanged` to `paneLayoutAtom` (`TerminalManager.tsx:75`, `panes.ts:97-99`).

Settled with the user (2026-12-01): restore the panes (order and widths), the TopBar tabs and the focused pane. Every pane resumes its session. The agent processes start in a queue, one after another, never together. Sessions gone while the app was closed are skipped.

## Goals / Non-Goals

**Goals:**

- The user finds the same panes, widths, focused pane and tabs after a restart.
- Restored panes resume their own conversations without N agent boots at once.
- Gone sessions never break the restore.
- Saving never costs the user a settings change, and a quit right after a change keeps it.

**Non-Goals:**

- Restoring the right panel state, the sidebar expansion, the quake shells or the window size.
- Starting the restored tabs that are in no pane. They start when the user opens them, as today.
- Several saved layouts or named layouts.

## Decisions

### D1. Storage: a one-row SQLite table

A new table, created by migration `034_session_layout.sql`:

```sql
CREATE TABLE session_layout (
    id         INTEGER PRIMARY KEY CHECK (id = 1),
    layout     TEXT    NOT NULL,
    updated_at INTEGER NOT NULL
);
```

The `layout` column holds the saved layout as JSON (`version`, `panes`, `focused_index`, `tabs`). Two commands own it: `get_session_layout` and `save_session_layout`. The backend checks the shape on save and treats an unparsable row as "no layout" on read, so a bad row never blocks the start. The shape check rejects a pane session id that appears twice.

Why the database and not `config.json`:

- `config.json` has no write lock. `save_config` and every dedicated setter load the file, change it and save it (`config_misc.rs:35-39`, `config.rs:527-535`). A layout writer that fires after every pane, width or tab change makes two writers interleave far more often. The loser's change is gone: a layout save could roll back a settings change made in the same second, or the reverse.
- The layout is runtime state, not a setting. `config.json` is the user's settings file, with backup-on-corrupt rules (`config-persistence`).
- SQLite gives an atomic one-statement upsert. The migration runner applies each file in a transaction (`db/mod.rs:239-248`), and a schema version test guards the registration.

Cost: a schema migration, so the change is risk tier critical. The table is additive and nothing reads it but the two new commands. An older binary ignores it: the runner only applies versions above the stored one (`db/mod.rs:301-306`).

A JSON column instead of normalized rows: the layout is read and written whole, the shape matches FRI-639 D9, and the restore must filter gone sessions anyway (missing, `completed`, pending delete), so foreign keys would cover only one of the three cases.

Alternatives considered:

- A backend-owned `config.json` key with dedicated commands, added to `BACKEND_OWNED_CONFIG_KEYS` (`config_misc.rs:21`). No migration (risk tier medium), and `save_config` would not roll it back. It keeps the unlocked load-modify-save race with every other config writer, at a much higher write rate.
- A frontend-owned key saved through a partial `save_config`, like the Linear panel prefs. The `configAtom` would carry a stale copy, so a later full save from Settings would write an old layout back. It has the same race.
- `localStorage`. WebKitGTK flushes it lazily, so a quit right after a change loses it (`config.rs:228-229`).
- Normalized tables `layout_panes` and `layout_tabs` with foreign keys to `sessions`. More schema for a value that is always read whole.

### D2. Save: debounced on change, flushed on close

`src/stores/layoutPersistence.ts` subscribes to `paneLayoutAtom` and `sessionTabIdsAtom` on the shared `appStore`. A change schedules a save 500 ms later; a newer change replaces it. The pure `serializeLayout(layout, tabs)` builds the saved shape. The save is skipped when the JSON equals the last saved string, so a focus change back and forth costs nothing.

Saves run one after another. A save that starts while another is in flight waits for it, so an older layout never lands after a newer one.

Saving starts only after the restore has run. Otherwise the start state (one empty pane, no tabs) would overwrite the saved layout before the restore reads it. If `get_workspaces` fails, the restore never runs, and the saved layout stays for the next start.

The close handler in `App.tsx` (`:92-122`) prevents the close while deletes are pending, flushes them inside a 5-second race, and destroys the window. It now also prevents the close when a save is scheduled or in flight. Inside the same race it runs the delete flush and the save flush in parallel. The soft delete already removed its session from the tabs and panes (`pendingDeletes.ts:152-154`), so the save does not need to wait for the delete. A slow `delete_session` (worktree removal) then cannot starve the save.

Alternatives considered:

- Save on close only. A crash or a killed process loses the whole session's layout.
- Save on every change without a debounce. A pane drag fires many layout changes.
- Flush the deletes first, then the save. A slow delete can use the whole 5 seconds and skip the save.

### D3. Restore: once, after the workspaces load, only over the start state

`WorkspacesView` calls `restoreLayoutOnce(workspaces)` after `setWorkspaces` (`Sidebar.tsx:435`). It runs once per app run; a re-mount of the sidebar does nothing. It reads `get_session_layout` and applies the pure `planRestore(saved, workspaces)`:

- Keep a session that is in the workspaces, is not `completed`, and is not pending a worktree delete. Apply the filter to the panes and to the tabs.
- Keep the first copy of a session that appears twice in the panes or in the tabs.
- Every kept pane session is also a tab; a missing one is appended in pane order.
- Scale the kept pane sizes so they add up to 100.
- The focused pane is the saved focused session when kept. Otherwise it is the nearest kept pane on its left, else the first pane.
- The queue order is the focused pane first, then the other panes from left to right.

The restore applies only while the app is still in its start state: one empty pane and no tabs. A user who already opened a session keeps it. The saved layout is then not applied, and the app saves the current layout 500 ms later, so the saved row matches what the user sees.

The restore does nothing, and changes no atom, when the plan has no panes and no tabs. A first start with no saved row is then identical to today: no pane remount and no empty row written. When the plan has tabs but no panes, the restore sets the tabs and keeps the empty pane.

Otherwise, in one synchronous action:

1. Set the launch mode `continue` for every pane session (`sessionLaunchModeAtom`, `workspace.ts:179`). `launchAndConsume` already defaults to `continue` for a non-fresh session; the explicit value states the intent, as `handleSessionClick` does (`Sidebar.tsx:606-608`).
2. Set `sessionTabIdsAtom`.
3. Replace the pane layout through a new store action `replaceLayoutAction(next)` in `panes.ts`, which goes through `commitLayout` (`panes.ts:23-32`) so the right-panel carry of FRI-639 D12 stays correct. New pane ids continue from `nextPaneId`, so no id is reused in the run.
4. Queue the pane sessions (D4). The panes spawn from React effects after the action, so they always find their ids queued.
5. Expand the sidebar workspaces of the pane sessions, so the active row shows.

The action computes every value before its first write. When a write throws, it drops the queued ids, puts back the tabs and the layout it read, and logs a warning. When `get_session_layout` rejects, the restore treats the layout as missing. The start goes on as today in both cases, and nothing throws to the caller.

After the action, when a pane holds a session, the restore sets the focus zone to `terminal` in the next animation frame. The `Workspace.tsx` mount effect sets the zone to `sidebar` in an animation frame (`:229-242`). That frame is requested during the first commit, before any IPC reply can arrive, so it always runs first. Without the delay, a fast `get_session_layout` could land before that frame, and the mount effect would put the zone back to `sidebar`. The session-switch effect skips the first activation of a run (`Workspace.tsx:124-128`), so it does not set the zone either.

### D4. Restored widths: intended sizes, not clamped sizes

`paneLayoutAtom.panes[].size` holds the sizes the user chose: the equal sizes from opening and closing a pane, a drag, or a restore. Only a user resize writes the library's layout back to the atom. A window resize, a `minSize` change or a `setLayout` call from the app can clamp the visible sizes, but it never changes the atom. The save therefore keeps the user's widths, even when a small window squeezes them.

`TerminalManager` marks a user resize with a small pure gate, `createUserResizeGate()`:

- A `pointerdown` or `keydown` on a separator marks it. The handlers use the React capture phase, which runs before the library's own listener on the separator (`keydown`) and before the layout commits.
- `onLayoutChanged` writes the sizes only while the gate is marked. The library fires it once at the end of a drag, and once per arrow key.
- A `pointerup` or `keyup` clears the gate in the next animation frame, after the library committed the release.

`TerminalManager` applies the intended sizes through `groupRef.setLayout` when the pane id list changes and when the pane `minSize` changes (it follows the row width). It reads the sizes through a ref, so the effect keeps its dependencies. A restored 70/30 layout therefore shows as 70/30 when the window allows it, and returns to 70/30 when the user maximizes the window.

This replaces the FRI-639 D11 rule "the reset computes equal sizes from the render". That rule existed because `onLayoutChanged` could store an intermediate layout during a panel registration. With the gate, only a user resize writes sizes, so the stored sizes are reliable. The open and close helpers already store equal sizes, so their behavior does not change.

Alternatives considered:

- Keep writing every `onLayoutChanged`. The app window always opens at 1200×800 (`tauri.conf.json:21-22`). In a small window the `minSize` clamp turns a saved 70/30 into about 50/50, writes it to the atom, and the next save overwrites the saved row.
- Keep a second atom of intended sizes next to the visible sizes. Two size sources that must agree, for no gain: nothing else reads the visible sizes.
- Skip the clamp. Panes would overflow a small window.

### D5. The launch queue

A pure queue in `src/lib/launchQueue.ts`, with an injected timer so vitest drives it with fake timers. One instance lives in `src/stores/restoreQueue.ts`, together with `queuedLaunchIdsAtom` (the waiting ids, for the placeholder). Its API:

- `enqueue(ids)`: the restore order.
- `isQueued(id)`: the id waits or is in flight. `queued()` lists those ids.
- `turn(id): Promise<boolean>`: resolves `true` at once for an id that is not queued; for a queued id, when it reaches the head and nothing is in flight; `false` when the id was dropped.
- `started(id)`: `start_claude_session` returned; arms an 8-second timeout. A no-op for an id that is not in flight.
- `settled(id)`: releases the head; the next id gets its turn. Idempotent, and a no-op for an id that is not in flight.
- `drop(id)`: removes a waiting id and resolves its `turn` with `false`; settles it when it is in flight. A no-op otherwise.

The spawn side is a pure helper, `runGatedSpawn` in `src/components/terminal/gatedSpawn.ts`. It takes the queue, the shared `pending` set, the start body and the failure callback as arguments, so vitest covers the whole order with no DOM and no IPC:

1. Return when `pending` has the key, so a second show of the same session never starts a second spawn. Else add the key.
2. When the spawn is gated, await `turn(key)`. On `false`, stop with a `LaunchDroppedError`.
3. Run the start body. It reports `started()` after `start_claude_session` resolves and `output(update)` for the attach snapshot and every channel update.
4. Settle the key once, on the first `output` whose grid has a non-blank cell (`gridHasText`). Later updates skip the check.
5. On any failure, `drop(key)`. That covers a failure before `started` and a failure in flight, so a failure never leaves the queue stuck. Call the failure callback, except for a `LaunchDroppedError`.
6. Remove the key from `pending` at the end.

`showTerminal` uses the helper for every center spawn; `showInPane` passes `gated: true`. The gate sits before the container is created. A waiting pane therefore holds no terminal container, so the `Waiting to resume` placeholder shows. The grid size is measured after the wait, in the pane's current size. After the wait, `showTerminal` reads the pane host again; when the session is in no pane, it stops with a `LaunchDroppedError`. Quake shells are never gated.

A spawn that went through the queue focuses its terminal only when the focus zone is `terminal` and no dialog is open at that moment. The wait can last many seconds, and the user can be in the sidebar, the command palette or a modal by then. `TerminalManager` registers that check with the service (`setDeferredFocusGuard`), as it already registers the focus listener (`TerminalManager.tsx:46-49`). The service cannot import the shortcuts store, because that store imports the service.

The restore store drops a queued id when it leaves the panes. That covers a closed tab (`softCloseSessionAction` removes it from the panes, `sessionTabs.ts:111`), a delete, a plain click that replaces the session of the focused pane (`activateSession`, `paneLayout.ts:58-66`) and `leader u`. A session that leaves its pane never starts hidden later. When the user shows it again, a normal spawn starts it at once. `destroy` drops it too.

"First text" is the release signal because it is cheap, agent-neutral, and close to "the agent has booted": the Claude Code and Codex TUIs draw their frame once the process is up. A startup prelude that prints first releases the next one early, which only weakens the spacing. The 8-second timeout covers a silent agent; a failure releases at once.

A pane that waits shows `Waiting to resume`, centered, `text-xs text-muted-foreground` (the empty-state standard of `docs/design.md` §7.4), instead of a blank terminal.

Alternatives considered:

- Release when `start_claude_session` returns. The PTY exists then, but the agent is still booting, so N boots would still overlap.
- Release on the agent's `SessionStart` hook. A stronger signal, but it ties the queue to the hook pipeline and to each agent's hook support.
- A fixed delay between starts. It waits too long on a fast machine and too little on a slow one.
- Queue every spawn in the app. A session the user opens during the restore would wait behind the restored panes.
- Wait inside the spawn closure, after the container exists. The opaque container would cover the placeholder, and the grid size would be measured before a long wait.

### Flow

```mermaid
flowchart TD
  B[App start: one empty pane, no tabs] --> W[get_workspaces resolves]
  W --> O{first restore of the run?}
  O -- no --> X[nothing]
  O -- yes --> G["get_session_layout (rejects: no layout)"]
  G --> S{still the start state?}
  S -- no --> K[enable saving, save the current layout]
  S -- yes --> P[planRestore: filter gone sessions, dedupe, scale sizes, pick focus]
  P --> M{plan has panes or tabs?}
  M -- no --> E[enable saving, change nothing]
  M -- yes --> A[launch modes continue, set tabs, replace layout, enqueue, expand workspaces]
  A --> F[next frame: zone terminal]
  A --> E
  A --> PANES[each TerminalPane calls showInPane]
  PANES --> T{"turn(id)"}
  T -- waiting --> PH[Waiting to resume]
  PH --> T
  T -- dropped --> DR[no spawn, no toast]
  T -- head --> C[create container, measure grid]
  C --> SP[start_claude_session]
  SP --> ST["started(id): arm 8 s timeout"]
  ST --> R{first text, failure or timeout}
  R --> NX["settled or drop: next id gets its turn"]
  E --> SV[changes to panes or tabs: save 500 ms later]
  SV --> CL[window close: flush deletes and save in parallel]
```

## Risks / Trade-offs

- [The start state overwrites the saved layout] → Saving starts only after the restore has run. A store test covers "No save before the restore".
- [A layout save races a settings save] → The layout lives in SQLite, not in `config.json` (D1).
- [A small window overwrites the saved widths] → Only a user resize writes sizes (D4). Walk 8.5 starts maximized, restarts at 1200×800, and maximizes again.
- [A failed spawn blocks the queue] → `runGatedSpawn` drops the key on any failure, and `planRestore` and the backend shape check remove duplicate pane sessions.
- [A queued spawn starts after its session left its pane] → The restore store drops an id that leaves the panes, and `destroy` drops it too. The dropped spawn stops with no toast.
- [A queued spawn steals the focus seconds later] → It focuses only when the zone is `terminal` and no dialog is open.
- [A session never shows text] → The 8-second timeout releases the queue.
- [The restore fights a user who clicks fast at start] → The restore applies only over the start state.
- [Migration 034 collides with another branch] → No other open change adds a migration today. The builder re-checks the last file in `src-tauri/migrations/` before naming it.
- [Many restored panes in a small window] → The FRI-639 shrink rule squeezes them without overflow; `leader u` closes extra panes.

## Migration Plan

- Migration `034_session_layout.sql` creates the table on the first start of the new build. Register it in the `migrate()` array (`db/mod.rs:265-299`); migrations are not discovered by file name. Move the schema version test from 33 to 34 (`db/mod.rs:856-864`).
- First start after the update: no row, so the app starts as today. The first change after that creates the row.
- Rollback keeps slot 34. The runner numbers a migration by its index in the array and applies only indexes above the stored `MAX(version)` (`db/mod.rs:301-306`). A database that ran this build stores version 34. If a revert removed the entry, the next migration would take index 34, and every such database would skip it in silence.
- A rollback therefore keeps `034_session_layout.sql` registered in the array, or replaces its content with a no-op statement in the same slot. The commands and the frontend code can go; the table stays, and nothing reads it.
- The next migration after this change is `035`, with or without a rollback.

## Open Questions

None blocking. The storage choice (D1) adds a schema migration, so the risk tier is critical; a backend-owned config key is the medium-risk alternative if the user prefers no migration. Reversible defaults to confirm in the walk: the 500 ms save debounce, the 8-second queue timeout, focused-first start order, and `Waiting to resume`.

## Revision 1: plan review round 1

The round-1 review found 3 high, 5 medium and 6 low items. All 14 are addressed:

1. A failed spawn left its id in the queue, and a duplicate pane session never called `turn`. `runGatedSpawn` now drops the key on any failure (D5). `planRestore` keeps the first copy of a duplicate, and the backend shape check rejects duplicate pane sessions (D1, D3).
2. The library clamp overwrote the saved widths. `onLayoutChanged` from the library fires for clamps too, verified in the 4.11 source. Only a user resize now writes sizes, and `TerminalManager` re-applies the intended sizes (new D4). Walk 8.5 covers maximized, then 1200×800, then maximized.
3. A rollback freed migration slot 34. The Migration Plan now keeps the slot registered and names `035` as the next migration.
4. The opaque container covered the placeholder. The gate now sits in `showTerminal` before the container exists, and the grid is measured after the wait (D5).
5. A queued session that left its pane but stayed in the tabs started hidden. The store now drops an id that leaves the panes, not the tabs (D5).
6. A queued spawn could steal the focus. It focuses only when the zone is `terminal` and no dialog is open (D5). Walk 8.6 covers it.
7. The spawn wiring had no automatic test. The pure `runGatedSpawn` helper carries the order, with vitest cases (tasks 5.1).
8. Line anchors were stale and FRI-639 was described as not built. All anchors are refreshed against HEAD. The size reset reads the sizes through a ref (D4).
9. The close flushed the save after the deletes. They now run in parallel (D2).
10. A save in flight did not count as pending. The store tracks it, chains saves, and the close waits for it (D2).
11. The mount effect could override the restored focus zone. The restore sets the zone in the next animation frame (D3).
12. A first start remounted the empty pane and could write an empty row. The restore now changes nothing when the plan is empty (D3).
13. "Dropped for this run" did not match the behavior. A skipped restore now saves the current layout 500 ms later, and the text says so (D3).
14. A failed restore had no handling. The action rolls back its writes, and a rejected read counts as no layout; a store test covers it (D3).
