# Implementation Plan: session-layout-restore

> Grounded in current codebase, symbols verified 2026-12-01 on `mufdidev/fri-639-panes` 43b03cc2 (same source tree as main a65b7e9c). FRI-639 symbols are planned, not built yet: they come from `openspec/changes/session-panes/implementation.md` and are marked "(FRI-639)". Build this change after FRI-639.

## Verified codebase facts (do not re-assume)

Database (`src-tauri/src/db/mod.rs`):

- `migrate()` creates `schema_version`, reads `MAX(version)`, and applies each entry of a hard-coded `include_str!` array whose index + 1 is above the stored version (`:251-309`). The array ends at `033_obsidian_default_pinned_notes.sql` (`:298`). Files are not discovered: a new file must be added to the array.
- `apply_migration` wraps the SQL and the version insert in one transaction; a migration file must not contain `BEGIN`/`COMMIT` (`:232-248`).
- The test `fresh_db_migrates_to_latest_version_with_022_schema` asserts `MAX(version) == 33` (`:856-864`).
- Submodules hold `impl Database` blocks (`use super::*;`, e.g. `workspaces.rs:1-3`) and are declared at `:382-390`. `Database::open_in_memory()` exists for tests outside `db/mod.rs` (`:200-209`).
- Last migration file on disk: `033_obsidian_default_pinned_notes.sql`. No open change adds `034`.

Commands:

- Pattern for a DB command: `#[tauri::command] pub fn reorder_workspaces(ordered_ids: Vec<String>, db: State<'_, SharedDb>) -> Result<(), String>`, locking with `db.lock().map_err(|e| e.to_string())?` (`src-tauri/src/commands/workspaces_sessions.rs:339-343`).
- `src-tauri/src/commands/mod.rs` declares private modules (`:1-13`) and re-exports them with `pub use x::*;` (`:15-`). Commands are registered in `tauri::generate_handler![...]` (`src-tauri/src/lib.rs:518`), workspace commands at `:592-597`.
- `get_workspaces` returns every workspace with its sessions and sets `worktree_pending_delete` per session (`workspaces_sessions.rs:157-175`).

Config (why not there): `save_config` merges and saves through `Config::load()` + `save()` (`src-tauri/src/commands/config_misc.rs:35-39`); `Config::save` writes the whole file atomically with no lock (`src-tauri/src/config.rs:527-535`). `BACKEND_OWNED_CONFIG_KEYS` (`config_misc.rs:21-28`). WebKitGTK flushes `localStorage` lazily (`config.rs:229`).

Frontend state and boot:

- `sessionTabIdsAtom = atom<string[]>([])` (`src/stores/workspace.ts:151`), `freshSessionsAtom` (`:164`), `sessionLaunchModeAtom = sessionScopedMapAtom<"new" | "continue">()` (`:165`). `Session.status` is `"idle" | "running" | "needs_attention" | "completed"` (`:40`); `worktree_pending_delete?: boolean` (`:50`).
- `WorkspacesView` runs `get_workspaces` once per mount and sets `workspacesAtom`; it expands the first workspace on first hydration only (`src/components/layout/Sidebar.tsx:432-444`). It mounts hidden while the sidebar is collapsed (`:184-189`).
- `handleSessionClick` sets the launch mode `continue` for a non-fresh session with no terminal (`Sidebar.tsx:606-608`).
- `Workspace.tsx` mount effect collapses the right panel and focuses the sidebar (`:233-247`). The session-switch effect returns on the first activation of a run without focusing the terminal (`:129-133`).
- Close handler: `onCloseRequested` returns when `!hasPendingDeletes()`; else it prevents the close, races `flushPendingDeletes()` against 5 s, and destroys the window (`src/App.tsx:91-122`). `hasPendingDeletes` / `flushPendingDeletes` (`src/stores/pendingDeletes.ts:45-60`).
- `toastsAtom` (`src/stores/toast.ts:18`).

Terminal spawn (`src/components/terminal/terminalService.ts`; FRI-639 moves this path into `showInPane` but keeps its steps):

- `pending.add(key)` before the container is created (`:409`), so a second show of the same key returns early (`:405`).
- `await spawn(cols, rows, geometry)` (`:549`), then `sendResize` (`:553`), then a `Channel<GridUpdate>` whose callback is `applyUpdate(entry, update)` (`:555`), then `terminal_attach` with retries, applying the initial snapshot (`:562-572`), then `entries.set` (`:576`).
- The catch logs, removes the container and shows one `Could not start the terminal` toast per key (`:588-599`); the `finally` clears `pending` (`:600`).
- `destroy(sessionId)` disposes the session's entries and invokes `kill_session_pty` (`:606`).
- `GridUpdate.rows: GridRow[]`, `GridRow.cells: CellSnapshot[]`, `CellSnapshot.ch: string` (`src/lib/types.ts:122-171`).

Tests: vitest runs `src/**/*.test.ts` in the node environment (`vitest.config.ts`); fake timers drive debounces and queues.

FRI-639 symbols used (planned in `openspec/changes/session-panes/implementation.md`):

- `paneLayoutAtom`, `PaneLayout`, `Pane`, `initialPaneLayout()` (`src/stores/workspace.ts`, `src/lib/paneLayout.ts`).
- `commitLayout(get, set, next)` inside `src/stores/panes.ts`: applies the right-panel collapse carry and sets `paneLayoutAtom` in one write.
- `showInPane(paneId, sessionId, cwd, mode)` in `terminalService.ts`, built from today's `showTerminal` steps.
- `TerminalPane.tsx` (the per-pane frame, host, empty state) and `TerminalManager.tsx` (the pane row, with an effect keyed on the pane id list that calls `groupRef.current.setLayout(equalSizes(panes))`).

## Execution order

1. Migration `034` + `db/session_layout.rs` + Rust tests.
2. `commands/session_layout.rs` + registration.
3. `src/lib/layoutPersistence.ts` + tests (`serializeLayout`, `planRestore`, `restoredLayout`, `isStartState`, `gridHasText`).
4. `src/lib/launchQueue.ts` + tests.
5. `src/stores/restoreQueue.ts`, `src/stores/panes.ts` (`replaceLayoutAction`), `src/stores/layoutPersistence.ts` + tests.
6. `terminalService.ts` queue wiring.
7. `TerminalPane.tsx` placeholder, `TerminalManager.tsx` size reset.
8. `Sidebar.tsx` restore call, `App.tsx` close flush, persistence start.

## Plan

### 1. Migration and DB layer

- `src-tauri/migrations/034_session_layout.sql`: one header comment (why a single row and JSON), then the `CREATE TABLE session_layout` of design D1. No `BEGIN`/`COMMIT`.
- `db/mod.rs`: append `include_str!("../../migrations/034_session_layout.sql")` to the array after `:298`; declare `mod session_layout;` with the others (`:382-390`); move the version assertion to 34 (`:858-864`, and its comment).
- `src-tauri/src/db/session_layout.rs`:
  - `#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)] pub struct SavedPane { pub session_id: String, pub size: f64 }` and `pub struct SessionLayout { pub version: u32, pub panes: Vec<SavedPane>, pub focused_index: usize, pub tabs: Vec<String> }` (snake_case JSON, like `Session`).
  - `impl SessionLayout { pub fn validate(&self) -> Result<()> }`: `version == 1`, `panes.len() <= 16`, every `size` finite and `> 0`, `focused_index < panes.len()` or `0` when empty, `tabs.len() <= 500`.
  - `impl Database { pub fn get_session_layout(&self) -> Result<Option<SessionLayout>>; pub fn set_session_layout(&self, layout: &SessionLayout) -> Result<()> }`. Read: `SELECT layout FROM session_layout WHERE id = 1` with `.optional()`; a JSON or validation error logs `tracing::warn!` and returns `Ok(None)`. Write: validate, then `INSERT INTO session_layout (id, layout, updated_at) VALUES (1, ?1, ?2) ON CONFLICT(id) DO UPDATE SET layout = excluded.layout, updated_at = excluded.updated_at` with `now_secs()`.
  - `#[cfg(test)]` tests with `Database::open_in_memory()`: none on a fresh DB, round trip, second save replaces (row count 1), corrupt text reads as none, version 2 rejected and the stored row kept, 17 panes rejected.

### 2. Commands

- `src-tauri/src/commands/session_layout.rs`: `get_session_layout(db) -> Result<Option<SessionLayout>, String>` and `save_session_layout(layout: SessionLayout, db) -> Result<(), String>`, both with the `reorder_workspaces` lock pattern. No I/O besides the one statement under the lock.
- `commands/mod.rs`: `mod session_layout;` + `pub use session_layout::*;`. `lib.rs`: register both after `commands::reorder_workspaces` (`:597`).

### 3. Pure helpers — `src/lib/layoutPersistence.ts`

- Types `SavedPane`, `SavedLayout` (snake_case, mirroring Rust).
- `serializeLayout(layout: PaneLayout, tabs: string[]): SavedLayout`: panes with a session, `focused_index` mapped to the index among them (0 when none or when the focused pane is empty), `tabs` as given.
- `planRestore(saved: SavedLayout | null, workspaces: Workspace[])`: returns `{ tabs, panes: { sessionId, size }[], focusedIndex, launchOrder }` by design D3 (keep filter; pane sessions appended to tabs; sizes scaled to 100; focus fallback to the nearest kept pane on the left, else 0; `launchOrder` = focused, then left to right). `null` gives empty tabs and no panes.
- `restoredLayout(plan, nextPaneId): PaneLayout`: ids `pane-${nextPaneId + i}`, sizes from the plan, `nextPaneId + n`; with no panes, one empty pane with a fresh id.
- `isStartState(layout, tabs)`: one pane, `sessionId` null, `tabs` empty.
- `gridHasText(update: GridUpdate)`: some `rows[].cells[].ch` with a non-space character.

### 4. Queue — `src/lib/launchQueue.ts`

`createLaunchQueue({ timeoutMs, setTimer, clearTimer, onChange })` with `enqueue`, `turn`, `started`, `settled`, `drop`, `waiting()`, by design D4. `onChange(waitingIds)` fires when the waiting set changes. No Jotai, no DOM.

### 5. Stores

- `src/stores/restoreQueue.ts`: `RESTORE_LAUNCH_TIMEOUT_MS = 8000`; `queuedLaunchIdsAtom = atom<ReadonlySet<string>>(new Set())`; the singleton `restoreLaunchQueue = createLaunchQueue({ timeoutMs, setTimer: setTimeout, clearTimer: clearTimeout, onChange: (ids) => appStore.set(queuedLaunchIdsAtom, new Set(ids)) })`. Imports only `jotai`, `./jotaiStore` and the lib.
- `src/stores/panes.ts` (FRI-639): add `replaceLayoutAction(next: PaneLayout)` through `commitLayout`.
- `src/stores/layoutPersistence.ts`:
  - `layoutRestoredAtom = atom(false)`; module state `lastSaved: string | null`, `timer`.
  - `restoreSessionLayoutAction` (write atom, args `{ saved, workspaces }`): when `layoutRestoredAtom` is true, return; set it true; when `isStartState` is false, return; `plan = planRestore(...)`; set `sessionLaunchModeAtom` to `continue` for the pane sessions; `restoreLaunchQueue.enqueue(plan.launchOrder)`; set `sessionTabIdsAtom`; `replaceLayoutAction(restoredLayout(plan, layout.nextPaneId))`; add the pane workspaces to `expandedWorkspaceIdsAtom`; when a pane holds a session, set `focusZoneAtom` to `terminal`.
  - `restoreLayoutOnce(workspaces)`: return when the module flag `restoreStarted` is true; set it synchronously before any `await`, so a sidebar re-mount during the read starts nothing; `invoke<SavedLayout | null>("get_session_layout")`, on error use `null`; then `appStore.set(restoreSessionLayoutAction, { saved, workspaces })`.
  - `startLayoutPersistence(store = appStore)`: `store.sub` on `paneLayoutAtom` and `sessionTabIdsAtom`; on change, when `layoutRestoredAtom` is true, (re)arm a 500 ms timer that saves. The tab subscriber also drops from `restoreLaunchQueue` every waiting id that left the tabs. Returns an unsubscribe.
  - `saveNow()`: serialize, skip when equal to `lastSaved`, `invoke("save_session_layout", { layout })`, update `lastSaved` on success; log a failure with `console.warn` (no toast: a failed save must not interrupt work).
  - `hasPendingLayoutSave()`, `flushLayoutSave()`: clear the timer and `await saveNow()`.

### 6. `terminalService.ts`

In the `showInPane` spawn closure (FRI-639), before `invoke("start_claude_session", ...)`: `if (!(await restoreLaunchQueue.turn(sessionId))) throw new LaunchDroppedError(sessionId);`, and after it resolves `restoreLaunchQueue.started(sessionId)`. In the shared spawn path: call `restoreLaunchQueue.settled(key)` when `gridHasText` is true for the attach snapshot (`:566-568`) or for a channel update (the `Channel` callback at `:555`; stop checking once settled through an entry flag `launchSettled`). In the catch (`:588`): `settled(key)`, and skip the error toast for a `LaunchDroppedError`. In `destroy(sessionId)` (`:606`): `restoreLaunchQueue.drop(sessionId)`. Quake shells never call `turn`.

### 7. Pane components (FRI-639)

- `TerminalPane.tsx`: when `useAtomValue(queuedLaunchIdsAtom).has(pane.sessionId)`, render a centered `Waiting to resume` (`text-xs text-muted-foreground`) over the host. The host stays mounted, so the entry lands in it when its turn comes.
- `TerminalManager.tsx`: the effect keyed on the pane id list calls `setLayout` with the sizes of that render's panes (`Object.fromEntries(panes.map((p) => [p.id, p.size]))`) instead of `equalSizes(panes)`. FRI-639's open and close helpers already store equal sizes, so their behavior is unchanged.

### 8. Wiring

- `Sidebar.tsx` (`:434-435`): after `setWorkspaces(ws)`, call `void restoreLayoutOnce(ws)`.
- `App.tsx`: call `startLayoutPersistence()` in a mount effect and unsubscribe on unmount. In the close handler (`:96-97`), return only when `!hasPendingDeletes() && !hasPendingLayoutSave()`; inside the existing 5 s race run `await flushPendingDeletes(); await flushLayoutSave();` in that order.

## Per-phase risk

- [Step 1: the migration is not registered] → The version test moves to 34 and fails until the array entry exists. A Rust test round-trips the table.
- [Step 1: a corrupt row blocks the start] → The read returns `None` on any parse or validation error; a test covers `{not json`.
- [Step 5: the start state is saved over the saved layout] → `layoutRestoredAtom` gates every save; a test covers "No save before the restore".
- [Step 5: the restore runs twice on a sidebar re-mount] → `restoreLayoutOnce` sets its module flag before its first `await`, and the action also checks `layoutRestoredAtom`; a test covers "The restore runs once".
- [Step 6: a dropped spawn shows an error toast] → `LaunchDroppedError` skips the toast and still removes the container.
- [Step 6: the release check slows the hot update path] → After the first release the entry flag skips `gridHasText`.
- [Step 7: restored widths reset to equal] → The reset applies the render's pane sizes; walk 8.4 checks a 70/30 restore.
- [Step 8: the close waits too long] → Both flushes run inside the existing 5 s cap.

## Verification

- `cd src-tauri && cargo clippy -- -D warnings && cargo test && cargo fmt --check` (format check of touched files only; never a bare `cargo fmt`).
- `npx tsc --noEmit` and `pnpm test`.
- Manual walk: `tasks.md` group 8.
