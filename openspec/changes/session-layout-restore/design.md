## Context

FRI-639 (`session-panes`) holds the center layout in `paneLayoutAtom = { panes: [{ id, sessionId, size }], focusedIndex, nextPaneId }`. Its design D9 shapes the layout so this change can save `panes[].sessionId`, `panes[].size` and `focusedIndex`, and rebuild the pane ids on load. The TopBar tabs live in `sessionTabIdsAtom` (`src/stores/workspace.ts:151`). Both are in-memory atoms today. After a restart the tabs are empty, the layout is one empty pane, and the sidebar holds focus (`Workspace.tsx:233-247`).

Boot order today: `WorkspacesView` runs `get_workspaces` once on mount and fills `workspacesAtom` (`Sidebar.tsx:432-444`). `WorkspacesView` also mounts while the sidebar is collapsed, and it can mount again when the sidebar expands; the effect comments on that re-mount (`:436-437`).

PTYs die with the app. Reopening a session with launch mode `continue` resumes its own conversation (`session-continuity`, "Claude Code sessions resume their own conversation"; `pty.rs:1557`). A pane spawns its terminal when it shows a session: FRI-639's `showInPane` creates the entry, awaits `start_claude_session`, attaches a `Channel` and registers the entry (today's `showTerminal`, `terminalService.ts:375-588`).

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

The `layout` column holds the saved layout as JSON (`version`, `panes`, `focused_index`, `tabs`). Two commands own it: `get_session_layout` and `save_session_layout`. The backend checks the shape on save and treats an unparsable row as "no layout" on read, so a bad row never blocks the start.

Why the database and not `config.json`:

- `config.json` has no write lock. `save_config` and every dedicated setter load the file, change it and save it (`config_misc.rs:35-39`, `config.rs:527-535`). A layout writer that fires after every pane, width or tab change makes two writers interleave far more often. The loser's change is gone: a layout save could roll back a settings change made in the same second, or the reverse.
- The layout is runtime state, not a setting. `config.json` is the user's settings file, with backup-on-corrupt rules (`config-persistence`).
- SQLite gives an atomic one-statement upsert. The migration runner applies each file in a transaction (`db/mod.rs:239-248`), and a schema version test guards the registration.

Cost: a schema migration, so the change is risk tier critical. The table is additive and nothing reads it but the two new commands. An older binary ignores it: the runner only applies versions above the stored one (`db/mod.rs:300-306`).

A JSON column instead of normalized rows: the layout is read and written whole, the shape matches FRI-639 D9, and the restore must filter gone sessions anyway (missing, `completed`, pending delete), so foreign keys would cover only one of the three cases.

Alternatives considered:

- A backend-owned `config.json` key with dedicated commands, added to `BACKEND_OWNED_CONFIG_KEYS` (`config_misc.rs:21-28`). No migration (risk tier medium), and `save_config` would not roll it back. It keeps the unlocked load-modify-save race with every other config writer, at a much higher write rate.
- A frontend-owned key saved through a partial `save_config`, like the Linear panel prefs (`linear.ts:268-283`). The `configAtom` would carry a stale copy, so a later full save from Settings would write an old layout back. It has the same race.
- `localStorage`. WebKitGTK flushes it lazily, so a quit right after a change loses it (`config.rs:229-230`).
- Normalized tables `layout_panes` and `layout_tabs` with foreign keys to `sessions`. More schema for a value that is always read whole.

### D2. Save: debounced on change, flushed on close

`src/stores/layoutPersistence.ts` subscribes to `paneLayoutAtom` and `sessionTabIdsAtom` on the shared `appStore`. A change schedules a save 500 ms later; a newer change replaces it. The pure `serializeLayout(layout, tabs)` builds the saved shape. The save is skipped when the JSON equals the last saved string, so a focus change back and forth costs nothing.

Saving starts only after the restore has run. Otherwise the start state (one empty pane, no tabs) would overwrite the saved layout before the restore reads it. If `get_workspaces` fails, the restore never runs, and the saved layout stays for the next start.

The close handler in `App.tsx` (`:91-122`) already prevents the close while deletes are pending, flushes them, and destroys the window. It now also prevents the close when a save is scheduled. It flushes the deletes first, because a flushed delete removes its session from the tabs and panes, and then flushes the save. Both run inside the existing 5-second cap.

Alternatives considered:

- Save on close only. A crash or a killed process loses the whole session's layout.
- Save on every change without a debounce. A pane drag fires many layout changes.

### D3. Restore: once, after the workspaces load, only over the start state

`WorkspacesView` calls `restoreLayoutOnce(workspaces)` after `setWorkspaces` (`Sidebar.tsx:434-435`). It runs once per app run; a re-mount of the sidebar does nothing. It reads `get_session_layout` and applies the pure `planRestore(saved, workspaces)`:

- Keep a session that is in the workspaces, is not `completed`, and is not pending a worktree delete. Apply the filter to the panes and to the tabs.
- Every kept pane session is also a tab; a missing one is appended in pane order.
- Scale the kept pane sizes so they add up to 100.
- The focused pane is the saved focused session when kept. Otherwise it is the nearest kept pane on its left, else the first pane.
- No kept pane gives one empty pane.
- The queue order is the focused pane first, then the other panes from left to right.

The restore applies only while the app is still in its start state: one empty pane and no tabs. A user who already opened a session keeps it, and the saved layout is dropped for this run.

Then, in one store write:

1. Set the launch mode `continue` for every pane session (`sessionLaunchModeAtom`, `workspace.ts:165`). `launchAndConsume` already defaults to `continue` for a non-fresh session; the explicit value states the intent, as `handleSessionClick` does (`Sidebar.tsx:606-608`).
2. Queue the pane sessions (D4), before the panes render.
3. Set `sessionTabIdsAtom`.
4. Replace the pane layout through a new FRI-639 store action `replaceLayoutAction(next)`, which goes through `commitLayout` so the right-panel carry of FRI-639 D12 stays correct. New pane ids continue from `nextPaneId`, so no id is reused in the run.
5. Expand the sidebar workspaces of the pane sessions, so the active row shows.
6. Set the focus zone to `terminal` when a pane holds a session. The session-switch effect skips the first activation of a run (`Workspace.tsx:129-133`), so without this the sidebar keeps the focus that the mount effect gave it.

The restored widths must survive the first render. FRI-639 resets the panel sizes on every pane list change with `equalSizes(panes)` of the render (its D11). Its open and close helpers already store equal sizes, so the reset can apply the sizes of the render's panes instead. That keeps FRI-639's behavior and lets a restored layout keep its widths. No room check runs at restore: a smaller window squeezes the panes by the FRI-639 shrink rule, and nothing overflows.

Alternatives considered:

- Restore from `App.tsx` right after `get_config`. The workspaces are not loaded there, so the filter has no data.
- Add the panes one at a time as each agent starts. The layout would jump on every start, and the widths would reset each time (FRI-639 D11).
- Restore over a session the user already opened. It would replace what the user is looking at.

### D4. The launch queue

A pure queue in `src/lib/launchQueue.ts`, with an injected timer so vitest drives it with fake timers. One instance lives in `src/stores/restoreQueue.ts`, together with `queuedLaunchIdsAtom` (the waiting ids, for the placeholder). Its API:

- `enqueue(ids)`: the restore order.
- `turn(id): Promise<boolean>`: resolves `true` at once for an id that is not queued; for a queued id, when it reaches the head and nothing is in flight; `false` when the id was dropped.
- `started(id)`: `start_claude_session` returned; arms an 8-second timeout.
- `settled(id)`: releases the head; the next id gets its turn. Idempotent, and a no-op for an id that is not in flight.
- `drop(id)`: removes a waiting id and resolves its `turn` with `false`; settles it when it is in flight.

`terminalService` wires it into the pane spawn of FRI-639 (`showInPane`):

- The spawn closure awaits `turn(sessionId)` before `start_claude_session`. The wait sits after `pending.add(key)`, so a re-render cannot start a second spawn. On `false`, the spawn throws a `LaunchDroppedError`; the catch removes the container quietly, with no error toast.
- After `start_claude_session` resolves: `started(sessionId)`.
- On the attach snapshot and on each channel update: `settled(sessionId)` when the pure `gridHasText(update)` finds a cell whose `ch` is not blank.
- In the catch: `settled(sessionId)`.
- `destroy(sessionId)`: `drop(sessionId)`.

The restore store drops a queued id when it leaves the TopBar tabs (a soft close or a delete), so a closed session never starts later. An undo shows it again through a normal spawn, which is not queued and starts at once.

"First text" is the release signal because it is cheap, agent-neutral, and close to "the agent has booted": the Claude Code and Codex TUIs draw their frame once the process is up. A startup prelude that prints first releases the next one early, which only weakens the spacing. The 8-second timeout covers a silent agent; a failure releases at once.

A pane that waits shows `Waiting to resume`, centered, `text-xs text-muted-foreground` (the empty-state standard of `docs/design.md` §7.4), instead of a blank terminal.

Alternatives considered:

- Release when `start_claude_session` returns. The PTY exists then, but the agent is still booting, so N boots would still overlap.
- Release on the agent's `SessionStart` hook. A stronger signal, but it ties the queue to the hook pipeline and to each agent's hook support.
- A fixed delay between starts. It waits too long on a fast machine and too little on a slow one.
- Queue every spawn in the app. A session the user opens during the restore would wait behind the restored panes.

### Flow

```mermaid
flowchart TD
  B[App start: one empty pane, no tabs] --> W[get_workspaces resolves]
  W --> O{first restore of the run?}
  O -- no --> X[nothing]
  O -- yes --> G[get_session_layout]
  G --> S{still the start state?}
  S -- no --> E[enable saving, skip restore]
  S -- yes --> P[planRestore: filter gone sessions, scale sizes, pick focus]
  P --> A[launch modes continue, enqueue focused then left to right, set tabs, replace layout, zone terminal]
  A --> E
  A --> PANES[each TerminalPane calls showInPane]
  PANES --> T{"turn(id)"}
  T -- head --> SP[start_claude_session]
  T -- waiting --> PH[Waiting to resume]
  PH --> T
  SP --> ST["started(id): arm 8 s timeout"]
  ST --> R{first text, failure or timeout}
  R --> NX["settled(id): next id gets its turn"]
  E --> SV[changes to panes or tabs: save 500 ms later]
  SV --> CL[window close: flush deletes, then flush save]
```

## Risks / Trade-offs

- [The start state overwrites the saved layout] → Saving starts only after the restore has run. A store test covers "No save before the restore".
- [A layout save races a settings save] → The layout lives in SQLite, not in `config.json` (D1).
- [The FRI-639 size reset flattens the restored widths] → The reset applies the sizes of the render's panes, which the open and close helpers already make equal. Walk 8.4 checks restored widths.
- [A queued spawn starts after its session was closed or deleted] → The restore store drops an id that leaves the tabs, and `destroy` drops it too. The dropped spawn aborts with no toast.
- [A session never shows text] → The 8-second timeout releases the queue.
- [The restore fights a user who clicks fast at start] → The restore applies only over the start state.
- [Migration 034 collides with another branch] → No other open change adds a migration today. The builder re-checks the last file in `src-tauri/migrations/` before naming it.
- [Many restored panes in a small window] → The FRI-639 shrink rule squeezes them without overflow; `leader u` closes extra panes.

## Migration Plan

- Migration `034_session_layout.sql` creates the table on the first start of the new build. Register it in the `migrate()` array (`db/mod.rs:265-299`); migrations are not discovered by file name. Move the schema version test from 33 to 34 (`db/mod.rs:858-864`).
- First start after the update: no row, so the app starts as today. The first change after that creates the row.
- Rollback: revert the change. The table stays and nothing reads it. An older binary does not touch it.

## Open Questions

None blocking. The storage choice (D1) adds a schema migration, so the risk tier is critical; a backend-owned config key is the medium-risk alternative if the user prefers no migration. Reversible defaults to confirm in the walk: the 500 ms save debounce, the 8-second queue timeout, focused-first start order, and `Waiting to resume`.
