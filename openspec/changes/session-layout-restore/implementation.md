# Implementation Plan: session-layout-restore

> Grounded in current codebase, symbols verified 2026-12-01 on `mufdidev/fri-641-restore` 111c5311 (Revision 2; anchors re-checked in round 3). FRI-639 (`session-panes`) is built and merged in that HEAD: its symbols below are real code with line refs. FRI-640 (`session-open-side`) code is not in this branch; this change does not depend on it. Behaviour (not just symbol existence) verified for the load-bearing claims below. Revision 2 (user decision): pane widths are not saved; every restored pane gets `100 / N`, and `TerminalManager` sizing is untouched.

## Verified codebase facts (do not re-assume)

Database (`src-tauri/src/db/mod.rs`):

- `migrate()` (`:251`) creates `schema_version`, reads `COALESCE(MAX(version), 0)` (`:259`), and applies each entry of a hard-coded `include_str!` array whose `i + 1` is above the stored version (`:301-306`). The array ends at `033_obsidian_default_pinned_notes.sql` (`:298`). Files are not discovered: a new file must be added to the array. Removing an entry renumbers every later one.
- `apply_migration` (`:239-248`) wraps the SQL and the version insert in one `unchecked_transaction`; a migration file must not contain `BEGIN`/`COMMIT`.
- The test `fresh_db_migrates_to_latest_version_with_022_schema` asserts `MAX(version) == 33` (`:856-864`).
- Submodules hold `impl Database` blocks (`use super::*;`, e.g. `workspaces.rs:1-3`) and are declared at `:382-390`. `#[cfg(test)] pub(crate) fn open_in_memory()` exists for tests (`:204-210`). `now_secs()` (`:109`) and `OptionalExtension` (`:6`) are in scope through `use super::*;`.
- Last migration file on disk: `033_obsidian_default_pinned_notes.sql`. No open change adds `034` (`session-panes` and `session-open-side` add none).

Commands:

- Pattern for a DB command: `#[tauri::command] pub fn reorder_workspaces(ordered_ids: Vec<String>, db: State<'_, SharedDb>) -> Result<(), String>`, locking with `db.lock().map_err(|e| e.to_string())?` (`src-tauri/src/commands/workspaces_sessions.rs:339-343`).
- `src-tauri/src/commands/mod.rs` declares private modules (`:1-13`) and re-exports them with `pub use x::*;` (`:15-27`). Commands are registered in `tauri::generate_handler![...]` in `src-tauri/src/lib.rs`; `commands::reorder_workspaces` is at `:597`.
- `get_workspaces` (`workspaces_sessions.rs:157`) returns every workspace with its sessions and sets `worktree_pending_delete` per session.

Config (why not there): `save_config` merges and saves through `Config::load()` + `save()` (`src-tauri/src/commands/config_misc.rs:35-39`); `Config::save` writes the whole file atomically with no lock (`src-tauri/src/config.rs:527-535`). `BACKEND_OWNED_CONFIG_KEYS` (`config_misc.rs:21`). WebKitGTK flushes `localStorage` lazily (`config.rs:228-229`). The window opens at 1200×800 with no window-state plugin (`src-tauri/tauri.conf.json:21-22`).

Pane layout (FRI-639, built):

- `paneLayoutAtom = atom<PaneLayout>(initialPaneLayout())` (`src/stores/workspace.ts:90`); `initialPaneLayout()` is `{ panes: [{ id: "pane-0", sessionId: null, size: 100 }], focusedIndex: 0, nextPaneId: 1 }` (`src/lib/paneLayout.ts:29-31`). `activeSessionIdAtom` writes through `activateSession` (`workspace.ts:94-96`), which replaces the session of the focused pane when the id is in no pane (`paneLayout.ts:58-66`).
- `setPaneSizes(layout, sizes)` returns the same layout when the ids differ from the panes or nothing changed (`paneLayout.ts:199-206`).
- `commitLayout(get, set, next)` (`src/stores/panes.ts:23-32`, module-private) returns on `next === prev`, applies the right-panel collapse carry, and sets `paneLayoutAtom`. `setPaneSizesAction` (`:97-99`), `closePaneAction` (`:55-57`), `removeSessionsFromPanesAction` (`:81-88`) all go through it.
- `TerminalManager.tsx`: `onLayoutChanged={(sizes) => setPaneSizes(sizes)}` (`:75`); the reset effect `groupRef.current?.setLayout(... 100 / ids.length)` keyed on `[idKey, groupRef]` (`:41-44`), with `idKey` the joined pane ids (`:31`); `minSize` from `clampedPaneMinPx(rowWidth, panes.length, paneMinWidthPx(cellCssWidth()))` for 2 or more panes (`:65-67`); `rowWidth` follows a `ResizeObserver` (`:33-39`); `setCenterFocusListener` registration (`:46-49`); the zone effect calls `focusActive()` when the zone becomes `terminal` (`:59-63`). Each `ResizablePanel` gets `defaultSize={`${pane.size}%`}` (`:80`). This change does not touch the reset, `minSize` or `onLayoutChanged`: a restored layout has new pane ids, so the reset gives it equal widths, matching the `100 / N` that `restoredLayout` stores.
- `TerminalPane.tsx`: the host is `<div ref={hostRef} className="relative h-full w-full">` (`:141`) with React children for the pending-delete notice and the empty state (`:142-169`); the spawn effect calls `void terminalService.showInPane(pane.id, sessionId, cwd, mode)` (`:87`).

Frontend state and boot:

- `sessionTabIdsAtom = atom<string[]>([])` (`src/stores/workspace.ts:165`), `expandedWorkspaceIdsAtom` (`:170`), `freshSessionsAtom` (`:178`), `sessionLaunchModeAtom = sessionScopedMapAtom<"new" | "continue">()` (`:179`). `Session.status` is `"idle" | "running" | "needs_attention" | "completed"` (`:46`); `worktree_pending_delete?: boolean` (`:56`).
- `focusZoneAtom` (`src/stores/shortcuts.ts:67`). `shortcuts.ts` imports `terminalService` (`:9`), so `terminalService` must not import `shortcuts.ts`.
- Open-dialog check used elsewhere: `document.querySelector('[data-slot="dialog-content"]')` (`src/hooks/useKeyboardShortcuts.ts:260`) and `[role="dialog"]` (`src/components/ui/select.tsx:50`).
- `WorkspacesView` (`src/components/layout/Sidebar.tsx:328`) runs `get_workspaces` once per mount and sets `workspacesAtom` (`:432-444`, `setWorkspaces(ws)` at `:435`); it expands the first workspace on first hydration only (`:438-440`). It mounts hidden while the sidebar is collapsed (`:184-189`).
- `handleSessionClick` (`Sidebar.tsx:596-611`) sets the launch mode `continue` for a non-fresh session with no terminal (`:606-608`).
- `Workspace.tsx` mount effect (`:229-242`) requests an animation frame that collapses the right panel, sets the zone `sidebar` and focuses the sidebar. The session-switch effect (`:124-128`) returns on the first activation of a run without touching the zone.
- Close handler: `onCloseRequested` (`src/App.tsx:96`) returns when `!hasPendingDeletes()` (`:97`); else it prevents the close, races `flushPendingDeletes()` against 5 s (`:99-102`), and destroys the window (`:107-111`). `hasPendingDeletes` (`src/stores/pendingDeletes.ts:48`), `flushPendingDeletes` (`:57`).
- Soft delete removes the session from the tabs and panes at once (`pendingDeletes.ts:152-154`); a failed backend delete puts them back (`:207-213`).
- Soft tab close removes the session from the panes (`src/stores/sessionTabs.ts:111`).
- `toastsAtom` (`src/stores/toast.ts:18`).

Terminal spawn (`src/components/terminal/terminalService.ts`):

- `pending = new Set<string>()` (`:140`), `failureToasted` (`:180`), `paneHosts` (`:184`), `paneKeys` (`:187`), `assignedPaneOf(key)` (`:329-332`), `focusedCenterKey()` (`:337-340`), `setCenterFocusListener` (`:365`).
- `showInPane(paneId, sessionId, cwd, mode)` (`:377-408`) moves the key to this pane, hides the replaced entry (`:382-391`), and calls `showTerminal` with a `spawn` closure that invokes `start_claude_session` with `resume: mode === "new" ? null : mode` (`:392-407`).
- `showTerminal` (`:470-718`): `mayFocus()` checks only the `focus` flag and the focused center key (`:483`); an existing entry is re-shown (`:494-507`); `if (pending.has(key)) return` (`:509`); the host is read and a missing host returns (`:510-511`); `pending.add(key)` (`:513`); the container (`position:absolute;inset:0;background:...`) is created and appended to the host (`:517-522`); `waitForLayout(container)` (`:524`); `computeLayout` measures `cols/rows` (`:581`); `getContext("2d")` null throws (`:585-586`); `await spawn(...)` (`:652`); `sendResize` (`:656`); `new Channel<GridUpdate>((update) => applyUpdate(entry, update))` (`:658`); `terminal_attach` with retries applies the initial snapshot (`:667-676`); `entries.set(key, entry)` (`:679`); a key in no pane ends hidden (`:681-690`); `if (!hiddenAtEnd && mayFocus()) focusCanvas(entry)` (`:696`); the catch removes the container and toasts once per key (`:704-714`); `finally` clears `pending` (`:715-717`).
- `destroy(sessionId)` (`:722-732`) disposes the session's entries and invokes `kill_session_pty`.
- `GridUpdate.rows: GridRow[]`, `GridRow.cells: CellSnapshot[]`, `CellSnapshot.ch: string` (`src/lib/types.ts:123-171`).
- Pure helpers already extracted from the service and tested in node: `entryLifecycle.ts`, `windowShown.ts`.

Tests: vitest runs `src/**/*.test.ts` in the node environment (`vitest.config.ts:12`); fake timers drive debounces and queues. Store tests mock `@/lib/tauri` (e.g. `src/stores/pendingDeletes.test.ts`).

## Execution order

1. Migration `034` + `db/session_layout.rs` + Rust tests.
2. `commands/session_layout.rs` + registration.
3. `src/lib/layoutPersistence.ts` + tests (`serializeLayout`, `planRestore`, `restoredLayout`, `isStartState`).
4. `src/lib/launchQueue.ts` + tests.
5. `src/components/terminal/gatedSpawn.ts` + tests (`runGatedSpawn`, `gridHasText`, `LaunchDroppedError`).
6. `src/stores/restoreQueue.ts`, `src/stores/panes.ts` (`replaceLayoutAction`), `src/stores/layoutPersistence.ts` + tests.
7. `terminalService.ts` wiring.
8. `TerminalPane.tsx` placeholder, `TerminalManager.tsx` deferred focus guard.
9. `Sidebar.tsx` restore call, `App.tsx` close flush and persistence start.

## Plan

### 1. Migration and DB layer

- `src-tauri/migrations/034_session_layout.sql`: one header comment (why a single row and JSON), then the `CREATE TABLE IF NOT EXISTS session_layout` of design D1. No `BEGIN`/`COMMIT`.
- `db/mod.rs`: append `include_str!("../../migrations/034_session_layout.sql")` to the array after `:298`; declare `mod session_layout;` with the others (`:382-390`); move the version assertion to 34 (`:864`, and its comment if it names 33).
- `src-tauri/src/db/session_layout.rs`:
  - `#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)] pub struct SessionLayout { pub version: u32, pub panes: Vec<String>, pub focused_index: usize, pub tabs: Vec<String> }` (snake_case JSON, like `Session`). `panes` holds the pane session ids, left to right; no sizes (design D4).
  - `impl SessionLayout { pub fn validate(&self) -> Result<()> }`: `version == 1`; `panes.len() <= 16`; no session id twice in `panes` (a `HashSet` insert that returns false is an error); `focused_index < panes.len()`, or `0` when empty; `tabs.len() <= 500`. Use `anyhow::bail!`, no `unwrap`.
  - `impl Database { pub fn get_session_layout(&self) -> Result<Option<SessionLayout>>; pub fn set_session_layout(&self, layout: &SessionLayout) -> Result<()> }`. Read: `SELECT layout FROM session_layout WHERE id = 1` with `.optional()`; a JSON or validation error logs `tracing::warn!` and returns `Ok(None)`. Write: validate, then `INSERT INTO session_layout (id, layout, updated_at) VALUES (1, ?1, ?2) ON CONFLICT(id) DO UPDATE SET layout = excluded.layout, updated_at = excluded.updated_at` with `now_secs()`.
  - `#[cfg(test)]` tests with `Database::open_in_memory()`: none on a fresh DB, round trip, second save replaces (row count 1), corrupt text reads as none, version 2 rejected and the stored row kept, 17 panes rejected, a duplicate pane session rejected and the stored row kept.

### 2. Commands

- `src-tauri/src/commands/session_layout.rs`: `get_session_layout(db) -> Result<Option<SessionLayout>, String>` and `save_session_layout(layout: SessionLayout, db) -> Result<(), String>`, both with the `reorder_workspaces` lock pattern. No I/O besides the one statement under the lock.
- `commands/mod.rs`: `mod session_layout;` + `pub use session_layout::*;`. `lib.rs`: register both after `commands::reorder_workspaces` (`:597`).

### 3. Pure helpers — `src/lib/layoutPersistence.ts`

- Type `SavedLayout = { version: 1; panes: string[]; focused_index: number; tabs: string[] }` (snake_case, mirroring Rust).
- `serializeLayout(layout: PaneLayout, tabs: string[]): SavedLayout`: the session ids of the panes with a session, with no sizes, `focused_index` mapped to the index among them (0 when none or when the focused pane is empty), `tabs` as given.
- `planRestore(saved: SavedLayout | null, workspaces: Workspace[])`: returns `{ tabs, panes: string[], focusedIndex, launchOrder }` by design D3: keep filter; first copy of a duplicate in panes and in tabs; pane sessions appended to tabs; focus fallback to the nearest kept pane on the left, else 0; `launchOrder` = focused, then left to right. `null` gives empty tabs and no panes.
- `restoredLayout(plan, nextPaneId): PaneLayout`: ids `pane-${nextPaneId + i}`, each `size` `100 / n`, `focusedIndex` from the plan, `nextPaneId + n`. Called only when the plan has panes.
- `isStartState(layout, tabs)`: one pane, `sessionId` null, `tabs` empty.

### 4. Queue — `src/lib/launchQueue.ts`

`createLaunchQueue({ timeoutMs, setTimer, clearTimer, onChange })` with `enqueue`, `isQueued`, `queued`, `claimNow`, `turn`, `started`, `settled`, `drop`, by design D5 and Revision 3. `claimNow(id)` claims the in-flight slot in the same tick for an id that is not queued or is the head with nothing in flight, else returns `false`. A `drop` of the in-flight id after the body passed `checkLive` holds the release until that start resolves. `queued()` lists the waiting ids and the in-flight id. `onChange(waitingIds)` fires when the waiting set changes (an id moves to in flight, is dropped, or is enqueued). No Jotai, no DOM.

### 5. Gated spawn — `src/components/terminal/gatedSpawn.ts`

- `export class LaunchDroppedError extends Error`.
- `export function gridHasText(update: GridUpdate): boolean`: some `rows[].cells[].ch` with a non-space character.
- `export async function runGatedSpawn(opts: { key: string; gated: boolean; queue: Pick<LaunchQueue, "isQueued" | "turn" | "started" | "settled" | "drop">; pending: Set<string>; body: (report: SpawnReport) => Promise<void>; onFailure: (err: unknown) => void }): Promise<void>` with `SpawnReport = { queued: boolean; checkLive(): void; started(): void; output(update: GridUpdate): void }`. Steps by design D5: pending guard; `queued = gated && queue.isQueued(key)`; `turn` when gated, `LaunchDroppedError` on `false`; `body(report)`; `report.checkLive` throws `LaunchDroppedError` when `queued` and `!queue.isQueued(key)` (the queue dropped the id after its turn; before `started` nothing else removes an in-flight id), else does nothing; `report.started` calls `queue.started(key)` when gated; `report.output` never settles (Revision 3; `gridHasText` stays exported); a `false` turn for an id that is still queued stops silently with no `drop` and no `onFailure`; a `checkLive` that passes marks the start in progress so a later `drop` holds the queue until the start resolves; catch: `queue.drop(key)` when gated, `onFailure(err)` unless it is a `LaunchDroppedError`; finally `pending.delete(key)`.
- Imports only types from `@/lib/types` and `@/lib/launchQueue`. Its tests build a fresh `createLaunchQueue` per test and never use the `restoreQueue.ts` singleton.

### 6. Stores

- `src/stores/restoreQueue.ts`: `RESTORE_LAUNCH_TIMEOUT_MS = 8000`; `queuedLaunchIdsAtom = atom<ReadonlySet<string>>(new Set())`; the singleton `restoreLaunchQueue = createLaunchQueue({ timeoutMs, setTimer: setTimeout, clearTimer: clearTimeout, onChange: (ids) => appStore.set(queuedLaunchIdsAtom, new Set(ids)) })`. Imports only `jotai`, `./jotaiStore` and the lib. Export `resetRestoreQueueForTests()`: drops every `restoreLaunchQueue.queued()` id and sets `queuedLaunchIdsAtom` to an empty set.
- `src/stores/panes.ts`: add `replaceLayoutAction = atom(null, (get, set, next: PaneLayout) => commitLayout(get, set, next))`.
- `src/stores/layoutPersistence.ts`:
  - `layoutRestoredAtom = atom(false)`; module state `lastSaved: string | null`, `timer`, `inFlight: Promise<void> | null`, `restoreStarted`. Export `resetLayoutPersistenceForTests()`: clears the timer and sets `lastSaved`, `timer`, `inFlight` to `null` and `restoreStarted` to `false`. Store tests call it and `resetRestoreQueueForTests()` in `beforeEach`; the app never calls them.
  - `restoreSessionLayoutAction` (write atom, args `{ saved, workspaces }`, returns `{ focusTerminal: boolean }`):
    1. When `layoutRestoredAtom` is true, return `{ focusTerminal: false }`. Set it true.
    2. Read `layout` and `tabs`. When `isStartState(layout, tabs)` is false, call `scheduleSave()` and return (design D3: the current layout replaces the saved one).
    3. `plan = planRestore(saved, workspaces)`. When the plan has no panes and no tabs, return with no write.
    4. Compute `next = plan.panes.length > 0 ? restoredLayout(plan, layout.nextPaneId) : null` and the launch-mode map before any write.
    5. In a `try`: set `sessionLaunchModeAtom` to `continue` for the pane sessions; set `sessionTabIdsAtom`; when `next`, `set(replaceLayoutAction, next)`; `restoreLaunchQueue.enqueue(plan.launchOrder)`; add the pane workspaces to `expandedWorkspaceIdsAtom`.
    6. In the `catch`: `drop` every id of `plan.launchOrder`, set the read `tabs` back, `set(replaceLayoutAction, layout)`, `console.warn`, return `{ focusTerminal: false }`.
    7. Return `{ focusTerminal: plan.panes.length > 0 }`.
  - `restoreLayoutOnce(workspaces, nextFrame = requestAnimationFrame)`: return when `restoreStarted` is true; set it synchronously before any `await`, so a sidebar re-mount during the read starts nothing. `try { saved = await invoke<SavedLayout | null>("get_session_layout") } catch { saved = null }`. Then, inside a second `try`, `const { focusTerminal } = appStore.set(restoreSessionLayoutAction, { saved, workspaces })`; when `focusTerminal`, `nextFrame(() => appStore.set(focusZoneAtom, "terminal"))`. Its `catch` logs `console.warn` and does nothing else; a throw in `planRestore` or `restoredLayout` lands there, with `layoutRestoredAtom` already true, so saving stays enabled (design D3). Never throws.
  - `startLayoutPersistence(store = appStore)`: `store.sub` on `paneLayoutAtom` and `sessionTabIdsAtom`; on change, when `layoutRestoredAtom` is true, `scheduleSave()`. The pane subscriber also drops every id of `restoreLaunchQueue.queued()` that is in no pane. Returns an unsubscribe.
  - `scheduleSave()`: (re)arm a 500 ms timer that calls `saveNow()`.
  - `saveNow()`: `inFlight = (inFlight ?? Promise.resolve()).then(doSave).finally(...)` so saves run in order. `doSave` returns at once while `layoutRestoredAtom` is false (a close during the restore must not save the start state). It serializes, skips when equal to `lastSaved`, invokes `save_session_layout`, updates `lastSaved` on success, and logs a failure with `console.warn` (no toast: a failed save must not interrupt work). Clear `inFlight` when the chain it set settles.
  - `hasPendingLayoutSave()`: `timer !== null || inFlight !== null`.
  - `flushLayoutSave()`: clear the timer, `await saveNow()`, which also waits for a save already in flight. It never rejects: `doSave` catches the `invoke` error, and the chain ends in a `catch` that logs. Like `flushPendingDeletes`, it must not end the close handler before `destroy()`.

### 7. `terminalService.ts`

- Add `export function setDeferredFocusGuard(fn: (() => boolean) | null)` next to `setCenterFocusListener` (`:365`), stored in a module variable.
- `showTerminal` gets an option `gated?: boolean`; only `showInPane` passes `true`. Keep the steps up to the host check (`:509-511`). Replace `pending.add(key)` (`:513`) and the `try/catch/finally` (`:516-717`) with one `runGatedSpawn({ key, gated, queue: restoreLaunchQueue, pending, body, onFailure })` call:
  - `body(report)` first reads the host again: for `center`, `paneHosts.get(assignedPaneOf(key))`; when none, throw `LaunchDroppedError`. Then it runs today's steps from the container creation (`:517`) to the end of the try (`:703`), with four additions: `report.checkLive()` right before `await spawn(...)` (`:652`), after `waitForLayout` and `waitForConfig` (`:524-525`); `report.started()` after `await spawn(...)`; `report.output(update)` inside the `Channel` callback after `applyUpdate` (`:658`); `report.output(initial)` after the attach snapshot (`:670`). The focus at `:696` also needs `!report.queued || (deferredFocusGuard?.() ?? false)`.
  - The container removal of today's catch (`:706`) moves into `body`: a `try/catch` around the steps that removes the container and rethrows.
  - `onFailure(err)` keeps today's log and the one-toast-per-key rule (`:705-713`).
- `destroy(sessionId)` (`:722`): `restoreLaunchQueue.drop(sessionId)` first.
- Quake shells (`showShell`) never pass `gated`.

### 7b. Review fixes (Revision 3)

- `src/lib/agentReady.ts`: `settleOnAgentReady(queue: Pick<LaunchQueue, "settled">, event: { event_type: string; nergal_session_id?: string | null })` calls `queue.settled(event.nergal_session_id)` only for `event_type === "session_start"` with a session id. The `hook:event` listener (`src/stores/hooks.ts:112`) calls it with `restoreLaunchQueue`; the helper ignores an event with no Nergal session id.
- `gatedSpawn.ts`: `output` no longer settles; the `claimNow` stale case and the drop-during-start hold as in step 5.
- `src/lib/dialogOpen.ts`: `hasOpenDialog()`; used by the `TerminalManager` focus guard and by the restore frame callback in `layoutPersistence.ts`.
- `TerminalPane.tsx`: placeholder wrapper `role="status"`, text `text-terminal-foreground/70`, `PulseDots` after the label.
- `App.tsx`: second close entry skips the prevent (module flag); comments rewritten as WHY.
- Anchor each change with `path:line` in `tasks.md` 8b.

### 8. Pane components

- `TerminalPane.tsx` (placeholder reworked in 7b: `role="status"`, `text-terminal-foreground/70`, `PulseDots`): `const waiting = useAtomValue(queuedLaunchIdsAtom).has(pane.sessionId ?? "")`; when `waiting`, render inside the host (`:141`) a `div` `absolute inset-0 flex items-center justify-center` with a `span` `text-xs text-muted-foreground` reading `Waiting to resume`. No terminal container exists while the id waits (design D5), so nothing covers it.
- `TerminalManager.tsx`: only one addition. Register `terminalService.setDeferredFocusGuard(() => appStore.get(focusZoneAtom) === "terminal" && !document.querySelector('[data-slot="dialog-content"], [role="dialog"]'))` in an effect next to `setCenterFocusListener` (`:46-49`), and unregister on unmount.

### 9. Wiring

- `Sidebar.tsx` (`:435`): after `setWorkspaces(ws)`, call `void restoreLayoutOnce(ws)`.
- `App.tsx`: call `startLayoutPersistence()` in a mount effect and unsubscribe on unmount. In the close handler (`:97`), return only when `!hasPendingDeletes() && !hasPendingLayoutSave()`. Inside the existing 5 s race (`:99-102`), replace `flushPendingDeletes()` with `Promise.all([flushPendingDeletes(), flushLayoutSave()])`.

## Per-phase risk

- [Step 1: the migration is not registered] → The version test moves to 34 and fails until the array entry exists. A Rust test round-trips the table.
- [Step 1: a rollback frees slot 34] → Design Migration Plan: a rollback keeps the array entry (or a no-op in that slot), and the next migration is `035`.
- [Step 1: a corrupt row blocks the start] → The read returns `None` on any parse or validation error; a test covers `{not json`.
- [Step 5: a failure leaves the queue stuck] → `runGatedSpawn` drops the key on every failure; a test fails the body before `started` and checks that the next id gets its turn.
- [Step 6: the start state is saved over the saved layout] → `layoutRestoredAtom` gates the scheduling and `doSave`; tests cover "No save before the restore" and "A close during the restore saves nothing".
- [Step 6: the restore runs twice on a sidebar re-mount] → `restoreLayoutOnce` sets its module flag before its first `await`, and the action also checks `layoutRestoredAtom`; a test covers "The restore runs once".
- [Step 6: a failed restore leaves partial state or throws] → The action computes before writing and rolls back in its `catch`; a rejected read counts as no layout; `restoreLayoutOnce` catches a throw of the whole action. Tests cover the rejected read and a throwing `planRestore`.
- [Step 7: a dropped spawn shows an error toast] → `LaunchDroppedError` skips `onFailure` and the body still removes its container.
- [Step 7: the queue releases on the shell prompt] → Revision 3: only the agent's first hook event or the 8 s timeout releases; tests inject the signal through `settleOnAgentReady`.
- [Step 7: a drop during the start releases the next id early] → The queue holds the release until the start resolves.
- [Step 7: a deferred spawn steals the focus] → The deferred focus guard; walk 8.5.
- [Step 7: a drop between the turn and the start boots two agents] → `report.checkLive()` right before `spawn`; a `gatedSpawn` test covers it.
- [Step 9: the close waits too long or stays open] → Both flushes run in parallel inside the existing 5 s cap, and neither rejects.

## Verification

- `cd src-tauri && cargo clippy -- -D warnings && cargo test`.
- `cd src-tauri && rustfmt --check --edition 2024 --config skip_children=true` on each touched Rust file (never a bare `cargo fmt`).
- `npx tsc --noEmit` and `pnpm test`.
- Manual walk: `tasks.md` group 8.
