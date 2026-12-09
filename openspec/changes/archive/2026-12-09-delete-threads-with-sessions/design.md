## Context

Cross-session threads live in `cross_session_threads` and `cross_session_messages` (`nergal.db`). `participants` is a JSON array of Nergal session ids, so there is no foreign key from a thread to `sessions`. Deleting a session (`delete_session`, `cleanup_merged_session`) or a workspace (`delete_workspace`, whose FK cascade removes its sessions) leaves the threads behind. The UI keeps listing them and the other session's row keeps its chat icon.

User decisions: delete, never archive (2026-12-03); sweep the orphans that already exist at startup (2026-12-09).

## Goals / Non-Goals

**Goals:**
- A session deletion and the deletion of its threads commit or roll back together.
- Workspace deletion covers the sessions its FK cascade removes.
- Existing orphans disappear on the next startup.
- The UI drops deleted threads without a restart.

**Non-Goals:**
- Manual "clear conversations" from the sidebar (FRI-657, reuses the same DB deletion).
- Any schema change or migration.
- Deleting threads when a session's terminal merely closes.

## Decisions

### D1. Delete threads inside the DB deletion functions, in one transaction

`Database::delete_session` and `Database::delete_workspace` open one transaction: delete the threads (and messages) of the affected session ids, then delete the row. Both return the ids of the deleted threads (`Result<Vec<String>>`), so callers can log them and send them to the UI.

- Alternative: delete threads in the Tauri commands before calling the DB. Rejected: two lock scopes, and a crash between them leaves orphans or loses threads of a session that was not deleted.
- Alternative: a SQLite trigger on `sessions` delete. Rejected: `participants` is JSON and the project avoids a JSON1 dependency (`cross_session_threads_for` filters in Rust for that reason).

### D2. Match participants in Rust

The affected thread ids are found by loading every thread and checking `participants` in Rust, like `cross_session_threads_for`. The table is small (349 threads measured on 2026-12-03).

- Alternative: `LIKE '%"<id>"%'` on the JSON text. Rejected: fragile against escaping and id prefixes.

### D3. Startup sweep inside `setup`

`sweep_orphan_cross_session_threads()` runs once inside the Tauri `setup` closure (`src-tauri/src/lib.rs:809`). The single-instance plugin kills a second instance before `setup`, so a launcher click or a `nergal://` link never sweeps while another instance is live. Running right after `Database::open()` (`lib.rs:386`) would let a doomed second instance write to the live app's database. The sweep deletes threads with any participant missing from `sessions`, and threads whose `participants` is empty or unparsable. Errors are logged; startup continues. Every deleted thread id is logged.

- Alternative: a one-time migration. Rejected: a migration runs once, but orphans can also appear after a crash or from an older build; a per-startup sweep is cheap and idempotent.

### D4. One UI event after deletions, carrying the deleted ids

The three commands emit `crossmsg:threads-deleted` with payload `{ "thread_ids": [...] }` when the DB call deleted at least one thread. The partial branch of `delete_workspace` emits before it returns its `Err`. A helper `emit_threads_deleted(delivery: &dyn SessionDelivery, ids)` owns the "emit only when non-empty" rule and is tested with a fake delivery. The frontend reloads threads and unread counts, and drops only the open-thread entries whose id is in `thread_ids`.

- Alternative: prune the open-thread map against the reloaded list. Rejected: a `crossmsg:new` arriving during the reload, or a stale response from an earlier unawaited reload, would wrongly prune or restore entries.
- Alternative: reuse `crossmsg:thread-closed`. Rejected: a closed thread still exists and keeps its history; the UI must treat a deleted one differently (drop the open-thread entry).

### D5. A deleted session stops being a send target

`delete_session` already calls `agents.forget_session`, which drops the session from `live_ptys`. `delete_workspace` and `cleanup_merged_session` will do the same for every session they delete. `send_to_session` checks the target against `live_ptys`, so no new thread can name a deleted session afterwards. The startup sweep stays the backstop for anything that slips through.

- Alternative: reject in `record_cross_session_send` when a participant has no `sessions` row. Rejected for now: dozens of locked tests record sends without session rows, and the live check already covers the real path.

```mermaid
flowchart LR
  A[delete_session / cleanup_merged_session / delete_workspace] --> B[DB tx: delete threads of affected sessions + delete row]
  B -->|count > 0| C[emit crossmsg:threads-deleted]
  C --> D[UI reload threads + unread, prune open-thread map]
  E[startup] --> F[sweep orphans: participant not in sessions]
```

## Risks / Trade-offs

- [Irreversible history loss] → Approved by the user. Each message also lives in both sessions' transcripts.
- [A pending wake note in the other session points to deleted message ids] → `requeue_cross_session_messages` updates 0 rows for missing ids, so nothing breaks; covered by a test.
- [Sweep deletes a thread whose participant is a session being created right now] → The sweep runs in `setup` of the single surviving instance, before the UI can create sessions.
- [Thread with corrupt `participants` JSON] → Treated as an orphan and deleted, with a warning that names the thread id.
