## 1. Delete threads with their sessions (DB)

- [x] 1.1 Test (Red): scenarios "Deleting a session deletes its threads for both sides", "Deleting a workspace deletes the threads of its sessions", "A failed session deletion keeps the threads" (install a test trigger `BEFORE DELETE ON sessions ... SELECT RAISE(ABORT, 'x')`, assert the thread and its messages remain), "Closing a session keeps its threads" (through `update_session_status`, the real DB path when a terminal ends); plus `requeue_cross_session_messages` on deleted message ids updates 0 rows. Assert the returned thread ids. File `src-tauri/src/db/cross_session_delete_tests.rs`.
- [x] 1.2 Add the helper `delete_threads_of_sessions` in `src-tauri/src/db/cross_session.rs` (participants matched in Rust, deduped, messages then threads, returns the ids).
- [x] 1.3 `Database::delete_session` deletes the session's threads and the row in one transaction and returns the deleted thread ids (`src-tauri/src/db/sessions.rs`).
- [x] 1.4 `Database::delete_workspace` deletes the threads of the workspace's sessions and the row in one transaction and returns the ids (`src-tauri/src/db/workspaces.rs`).

## 2. Startup sweep of orphan threads

- [x] 2.1 Test (Red): scenarios "Startup removes a thread whose participant was deleted earlier", "A second sweep deletes nothing" and "A thread with no readable participants is swept", in the same test file.
- [x] 2.2 Add `Database::sweep_orphan_cross_session_threads() -> Result<Vec<String>>` in `src-tauri/src/db/cross_session.rs`.
- [x] 2.3 Run the sweep once inside the Tauri `setup` closure in `src-tauri/src/lib.rs` (after the single-instance check); log each deleted id, log and continue on error.

## 3. Event and UI refresh

- [x] 3.1 Test (Red): Rust test of `emit_threads_deleted` with a fake `SessionDelivery`: non-empty ids emit `crossmsg:threads-deleted` once with `{ "thread_ids": [...] }`; empty ids emit nothing (scenarios "Deleting a session with threads emits the event" / "without threads emits nothing").
- [x] 3.2 Test (Red): vitest for `src/stores/crossSession.ts`: on `crossmsg:threads-deleted` with `{ thread_ids: ["t1"] }` the store reloads threads and unread counts, removes only the open-thread map entries equal to `t1`, and keeps an entry for `t2` set by a concurrent `crossmsg:new` (scenario "Deleting a session removes its threads from the panel").
- [x] 3.3 Add `emit_threads_deleted`; `delete_session`, `cleanup_merged_session` and `delete_workspace` take `app: tauri::AppHandle` and call it; the partial branch of `delete_workspace` emits before its `Err`. `delete_workspace` and `cleanup_merged_session` call `agents.forget_session` for each deleted session.
- [x] 3.4 Listen to `crossmsg:threads-deleted` in `setupCrossSessionListeners`: refresh, then prune the open-thread map by `thread_ids`.

## 4. Verification

- [x] 4.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && cargo fmt --check`
- [x] 4.2 `npx tsc --noEmit && pnpm test`
- [x] 4.3 The /work gates script: `work-gates.sh main delete-threads-with-sessions`
- [x] 4.4 Manual (walk): delete a session that has a thread with another live session; the other session's chat icon and the thread disappear from the panel without a restart.
- [x] 4.5 Manual (walk): after installing the build, the first start removes the old orphan threads (the panel no longer lists threads whose session was deleted earlier).
