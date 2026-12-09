## Verified codebase facts (do not re-assume)

- `Database::delete_session(&self, id)` is a single `DELETE FROM sessions` and returns `Result<()>` (`src-tauri/src/db/sessions.rs:179`).
- `Database::delete_workspace(&self, id)` is a single `DELETE FROM workspaces` (`src-tauri/src/db/workspaces.rs:80`). `sessions.workspace_id` has `REFERENCES workspaces(id) ON DELETE CASCADE` (`src-tauri/migrations/001_initial.sql:10`) and `PRAGMA foreign_keys=ON` is set on open (`src-tauri/src/db/mod.rs:225`).
- `Database::delete_cross_session_thread(id)` deletes messages then the thread in one transaction (`src-tauri/src/db/cross_session.rs:172`).
- `cross_session_threads_for(session)` loads all threads and filters `participants` in Rust (`src-tauri/src/db/cross_session.rs:197`); `cross_session_all_threads()` at `:215`.
- Callers of `delete_session`: `delete_workspace` command for partially kept workspaces (`src-tauri/src/commands/workspaces_sessions.rs:348`), `delete_session` command (`:773`), `cleanup_merged_session` (`:991`). Caller of `delete_workspace`: `delete_workspace` command (`:252`, `:343`).
- None of the three commands takes an `AppHandle` today (`delete_workspace` `:229`, `delete_session` `:641`, `cleanup_merged_session` `:911`). Tauri injects `app: tauri::AppHandle` without frontend changes.
- Startup opens the DB at `src-tauri/src/lib.rs:386` (`Database::open().expect(...)`), BEFORE the single-instance plugin (`lib.rs:483`) kills a second instance in setup. The `setup` closure starts at `lib.rs:809`; the sweep goes there.
- `AgentRuntimeState::forget_session` removes the session from `live_ptys` (`src-tauri/src/agents/state.rs:329-343`); `send_to_session` only targets live sessions. `delete_session` calls it (`src-tauri/src/commands/workspaces_sessions.rs:772`); `delete_workspace` and `cleanup_merged_session` do not.
- `SessionDelivery::emit(&self, event, payload)` (`src-tauri/src/mcp/delivery.rs:65`); `AppBridge::new(app)` is the production impl (used by `rename_session`, `workspaces_sessions.rs:786`). Fake impls exist in tests (e.g. `src-tauri/src/mcp/messaging_thread_lifecycle_tests.rs:32`).
- `update_session_status` (`src-tauri/src/db/sessions.rs:90`) is the DB path when a session's terminal ends; it must not touch threads.
- `cross_session_messages.thread_id` has an FK without cascade (`src-tauri/migrations/028_cross_session.sql:34`), so messages must be deleted before their thread.
- Other cross-session UI events are emitted as `crossmsg:*` (`src-tauri/src/mcp/messaging.rs:733`) and refreshed by the loop at `src/stores/crossSession.ts:194-203`. Open-thread map: `crossSessionActiveThreadMapAtom` (`src/stores/crossSession.ts:58`).
- `db/mod.rs` already tests FK cascades on session delete (`deleting_session_cascades_summary_and_transcript`, `src-tauri/src/db/mod.rs:558`).

## Plan (execution order)

1. `db/cross_session.rs`: `pub(crate) delete_threads_of_sessions(&self, tx: &rusqlite::Transaction, session_ids) -> Result<Vec<String>>` takes the caller's transaction so atomicity is enforced by the type: loads all threads, selects those with any participant in `session_ids` (deduped), deletes their messages then rows through `tx`, returns the ids. Public `sweep_orphan_cross_session_threads() -> Result<Vec<String>>`: one IMMEDIATE transaction (`Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)`, so a concurrent writer cannot fail the lock upgrade) that rolls back every delete if any fails; collects ids from `sessions`; deletes threads with any participant not in that set or with empty `participants`.
2. `db/sessions.rs`: `delete_session` → one transaction: helper with `[id]`, then the row; return the deleted thread ids.
3. `db/workspaces.rs`: `delete_workspace` → one transaction: select the workspace's session ids, helper with them, then the workspace row (the cascade removes the sessions); returns `WorkspaceDeletion { thread_ids, session_ids }` (`pub struct` in `db/mod.rs`, re-exported as `crate::db::WorkspaceDeletion`).
4. `commands/workspaces_sessions.rs`: helper `emit_threads_deleted(delivery: &dyn SessionDelivery, ids: &[String])` emits `crossmsg:threads-deleted` with `{ "thread_ids": ids }` only when non-empty, and logs the ids. The three commands take `app: tauri::AppHandle` and call it through `AppBridge::new(app)`. `delete_workspace` partial branch collects ids from each `delete_session` and emits before returning its `Err`. `delete_workspace` calls `agents.forget_session` for every id in `WorkspaceDeletion.session_ids` and emits `thread_ids`; `cleanup_merged_session` calls `agents.forget_session` for its session (`cleanup_merged_session` gains `agents: State<AgentRuntimeState>`).
5. `lib.rs` `setup`: lock the DB and run the sweep; `tracing::info!` each deleted id, `tracing::warn!` on error, never fail setup.
6. Frontend `crossSession.ts`: listen to `crossmsg:threads-deleted`; first remove from `crossSessionActiveThreadMapAtom` every entry whose value is in `payload.thread_ids` (an empty list leaves the map untouched); reset `crossSessionMessagesAtom` when its `threadId` is among the deleted ids; only then call `refresh()` so no fetch targets a deleted thread. `loadCrossSessionThreads` carries a monotonically increasing request token so a stale response that resolves late is dropped.

## Edge cases

- A thread whose two participants are both deleted in one workspace deletion: deleted once (dedupe ids).
- Thread ids listed by the helper but already gone: `DELETE` affects 0 rows; no error.
- A partial `delete_workspace` (some sessions kept): only `removed_ids` go through `delete_session`, so only their threads are deleted.
- Tests build the DB with `Database::open_in_memory()` (`src-tauri/src/db/mod.rs:206`, `pub(crate)`). The `in_memory()`/`seed_session` helpers at `:405`/`:413` are private to that module's tests, so the new test file seeds workspaces and sessions itself.

## Risks per step

- Steps 2–3 change the return types (`Result<Vec<String>>`, `Result<WorkspaceDeletion>`); existing callers use `?`/`if let Err`, so they still compile. Test call sites use `.unwrap()`.
- Step 4 touches three async commands; the emit happens after the DB guard is dropped or while held — `emit` does not take the DB lock, so order is free.
