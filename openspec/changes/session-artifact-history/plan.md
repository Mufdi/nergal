# Plan: session-artifact-history

## Decisions

### D1. Persist the publishes, not only the conversation ids

Alternative: store only the ids and rescan on demand. It lost: Claude Code deletes old transcripts, and the entries go with them.

### D2. Record at three moments

The moments: the panel list, a replaced conversation id (`SessionStart`) and `SessionEnd`. Alternative: record on every `Stop`. It lost: a long transcript takes seconds to parse, on every turn. Accepted loss: a conversation that was never listed, left or ended (Nergal killed) and that Claude Code then deletes.

### D3. Store each publish as parsed, never a merged artifact

One row per publish holds the raw values: title, version, link, page state. Its key is (session, artifact id, publish time, ordinal). The ordinal counts publishes of one scan that share id and time, which happens without a timestamp. The read drops stored rows whose key a fresh scan produced, sorts by time, then ordinal, and runs the existing merge. Accepted loss: records without a timestamp from two different scans can share a key, and one replaces the other. It never drops a publish of the current chain, nor two publishes of one scan. So the merge rules, the id and link aliases and the time of each page stay as they are. Alternative: store merged artifacts. It lost: a kept page takes a newer time and can win again, and alias ids and links are lost.

Writes only upsert. A rescan never deletes a row.

### D4. A flag on each entry

`ArtifactEntry` gets `earlier: bool`; entries stay one array, current first. Alternative: a second array. It lost: the keyboard code and the test fixtures assume one list. `earlier` is false only for an entry that a fresh scan of the current chain produced. So a current conversation whose transcript is gone shows its remembered entries as earlier, and the existing "no transcript, no publishes" rule holds.

### D5. `list_core` stays pure; `list_session` stores

`list_core` returns the list plus a non-serialized `learned` field: the parsed publishes and one scan record per conversation. `list_session(db: &SharedDb, session_id, base_dirs: &[PathBuf])` locks and loads, unlocks, calls `list_core`, locks and stores. The command and the tests call it. Alternative: `list_core` writes the database. It lost: it would hold the lock during the scan and change a signature that locked tests use.

### D6. A stamp over every scanned file

A scan of a conversation covers its chain and the subagent files of each member. For an earlier conversation, the chain also holds every recorded member still on disk, and the walk follows continuations from each of them. So a deleted first transcript drops neither old nor new continuations. The current chain stays as today, so D4 holds when its first transcript is gone. Its record holds the chain ids, a continuation target without a file included, and a stamp: path, length and mtime of each of those files, taken before the reading. An earlier conversation is rescanned when the stamp of its recorded chain differs or is empty. A new continuation appends a marker to a member, so the stamp differs. A missing target counts as absent in the stamp, so its file triggers a rescan. A remembered conversation that belongs to the current chain is not scanned again. A scan that skipped an unreadable file stores an empty stamp. The check stats files only; it does not search for predecessors. Alternative: stamp the main transcript. It lost: subagent and continuation publishes would be missed for ever.

```mermaid
flowchart TD
  H[SessionStart / SessionEnd, top level] --> R[remember conversation ids]
  R --> B[background: scan left or ended conversation]
  P[panel list] --> S[scan current chain + changed earlier ones]
  B --> DB[(session_publishes)]
  S --> DB
  DB --> M[merge stored + fresh] --> UI[This conversation / Earlier]
```

## Verified codebase facts (do not re-assume)

- The session stores one conversation id, overwritten on a new `SessionStart` (`src-tauri/src/hooks/server.rs:1228-1255`). The function returns early when the id is unchanged (`src-tauri/src/hooks/server.rs:1246-1248`) and ignores non-Claude rows.
- Its caller runs only for a top-level event and holds the database lock (`src-tauri/src/hooks/server.rs:1496-1502`).
- Claude Code sends `SessionStart` and `SessionEnd` to Nergal (`src-tauri/src/setup.rs:9`, `src-tauri/src/setup.rs:17`). `SessionStart` carries only the id (`src-tauri/src/hooks/events.rs:61`), and so does `SessionEnd` plus a reason (`src-tauri/src/hooks/events.rs:63-67`).
- Existing tests call `record_cc_conversation_id` as a statement (`src-tauri/src/hooks/server_identity_tests.rs:179-219`).
- The chain of a conversation is its continuations and predecessors, at most 10 hops each way (`src-tauri/src/commands/artifacts.rs:65-85`).
- `continuation_ids` drops a target without a file (`src-tauri/src/agents/claude_code/conversation.rs:172`), and the launch path uses it (`src-tauri/src/pty.rs:1983-1990`). The marker reader is private (`src-tauri/src/agents/claude_code/conversation.rs:75`).
- `collect` also reads `subagents/`, and only warns for an unreadable one; it fails only on an unreadable main transcript (`src-tauri/src/agents/claude_code/artifacts.rs:41-55`).
- `merge` joins publishes by id or link, newest values win, and a publish without a page keeps the earlier one (`src-tauri/src/agents/claude_code/artifacts.rs:213-253`). The default title is set inside it (`src-tauri/src/agents/claude_code/artifacts.rs:221`).
- A link passes only as `https` on `claude.ai` without user or port (`src-tauri/src/agents/claude_code/artifacts.rs:203-211`). A path passes parsing only when absolute (`src-tauri/src/agents/claude_code/artifacts.rs:196-201`).
- The page check (extension, regular file, size) runs at list and at read (`src-tauri/src/commands/artifacts.rs:93-101`, `src-tauri/src/commands/artifacts.rs:169`).
- The projects dirs include the one of the session's transcript marker (`src-tauri/src/commands/artifacts.rs:186-188`, `src-tauri/src/agents/claude_code/conversation.rs:203-219`). The command takes `State`, so tests cannot call it (`src-tauri/src/commands/artifacts.rs:190-199`).
- The initial selection writes only a DOM attribute (`src/components/artifacts/ArtifactsPanel.tsx:151-157`).
- The preview cache is keyed by projects dirs and conversation id (`src-tauri/src/commands/artifacts.rs:134-151`).
- `conversation_source` returns nothing for another agent (`src-tauri/src/commands/artifacts.rs:46-52`).
- A conversation id is validated before it forms a file name (`src-tauri/src/agents/claude_code/conversation.rs:12-16`, `src-tauri/src/agents/claude_code/conversation.rs:56-66`).
- Migrations are a positional array, the last is 040 (`src-tauri/src/db/mod.rs:272-313`); a test pins version 40 (`src-tauri/src/db/mod.rs:912`).
- Foreign keys are on (`src-tauri/src/db/mod.rs:230`). Session delete and workspace delete rely on cascades (`src-tauri/src/db/sessions.rs:195-202`, `src-tauri/src/db/workspaces.rs:85-97`).
- The upgrade test of an older change dumps only the tables that existed before (`src-tauri/src/db/workspace_archive_tests.rs:102-134`).
- `SharedDb` is `Arc<Mutex<Database>>` (`src-tauri/src/db/mod.rs:110`).
- The panel reloads on `session_start` (`src/components/artifacts/ArtifactsPanel.tsx:40`). The hook server records the id before it emits events, so that reload sees it.
- The panel renders without a session through a separate branch (`src/components/artifacts/ArtifactsPanel.tsx:85`). Links open with the shell plugin (`src/components/artifacts/ArtifactsPanel.tsx:56-58`), already permitted (`src-tauri/capabilities/default.json:7`).
- The key handler ignores `Enter` on a button, so a focused button activates natively (`src/components/artifacts/ArtifactsPanel.tsx:221-227`).
- Rows are found by `data-nav-item`, so headings are skipped (`src/components/artifacts/ArtifactsPanel.tsx:159-161`).

## Execution order

1. `src-tauri/migrations/041_session_artifact_history.sql` (next free number; recheck after merges) and its line in `migrate()`; move the version test to 41. Schema in task 1.2. Risk: low, additive. An older build ignores the tables.
2. `src-tauri/src/db/session_artifacts.rs` (new): remember a conversation, read the memory of a session, upsert publishes and scan records in one transaction. Register the module in `db/mod.rs`.
3. `src-tauri/src/agents/claude_code/artifacts.rs`: expose the parsed publishes of a set of transcripts, and whether a file was skipped. `collect` keeps its result. A publish carries a "current" mark that the merge joins with OR. Stored links pass `claude_link` again and stored paths the absolute check.
4. `src-tauri/src/agents/claude_code/conversation.rs`: add a helper that returns the marker targets of chain members that have no file. `continuation_ids` keeps its result.
5. `src-tauri/src/commands/artifacts.rs`: `conversation_source` loads the memory and drops ids that fail validation. `list_core` scans the current chain first, then only the remembered conversations outside it, merges and fills `learned`. Add `list_session` (D5) and `index_conversation(db, session_id, conversation, base_dirs)`, which scans one chain and stores it. Both read the transcript marker under the lock and add its projects dir to `base_dirs`; the command and the hook pass `conversation::projects_dirs(None)`. A failed store warns and the computed list still returns. The cache key adds the session id. `read_core` uses the same merge. Risk: an error on an earlier transcript must only warn.
6. `src-tauri/src/hooks/server.rs`: `record_cc_conversation_id` remembers the new and the replaced id, also on `SessionEnd`, and returns the ids to scan. The caller drops the database guard, then runs `index_conversation` with `spawn_blocking`. Risk: a deadlock if it runs under the guard. A session deleted meanwhile fails the foreign key: log and continue.
7. `src/components/artifacts/ArtifactsPanel.tsx`: one `<ul>` whose headings and rows form a single children array, rows keyed by entry id, so a row that changes group keeps its DOM node and selection. Headings, the inline empty line, the gallery control in every state but the preview. The URL is a constant. After a click, call `keepKeyboard`; a button that did not take focus changes nothing. No new shortcut. Without a session the control renders too.
8. `docs/architecture.md` item 8: the index and its three moments.

Security notes. A stored path can later hold another file. The preview runs no script and loads nothing remote, so the file only shows in the frame. Nergal reads no credential and sends nothing.
