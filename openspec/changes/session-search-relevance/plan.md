# Plan: session-search-relevance

## Decisions

- **A separate FTS5 table that stores the session id and its own copy of the summary.** Rejected: an external-content table over `session_summaries`. That table has a text primary key, so its rowid is implicit and `VACUUM` may renumber it. The index would then point at other sessions. Cost: a second copy of short texts, and a table scan per update or delete (see "Measured").
- **Triggers keep the index in step.** Rejected: index writes in `set_session_summary`. Deletes happen through foreign-key cascades, which no Rust code sees.
- **Keep the substring match beside the index.** FTS5 alone would lose `bar` in `sidebar`, text inside a CJK run, and punctuation-only queries, which all match today. Rejected: the trigram tokenizer. It keeps inner text but ignores queries under three characters and ranks whole words no better.
- **Names stay out of the index.** Rejected: a name column. It needs triggers on `sessions`, and the user asked for an index over summaries. The substring match on names stays as it is.
- **All words are required.** Rejected: any word. It returns almost every session for a query with common words.
- **Global search does not change.** It searches files with ripgrep, and no window surface or ctl command calls `search_sessions`. The MCP tool is the only caller, so it alone meets the acceptance.
- **Fill the index inside the migration.** Rejected: a background fill. It adds a thread and a state "index not ready" to save the time in "Measured".

```mermaid
flowchart LR
  A[Summary created, regenerated or deleted] -->|triggers| B[(Search index)]
  Q[search_sessions query] --> R[Visible sessions]
  Q --> B
  B -->|relevance by session id| S[Match and sort]
  R --> S
```

## Verified codebase facts

Search today:

- `search_sessions` filters the directory list by substring on name and summary, and keeps its order (`src-tauri/src/mcp/messaging.rs:699-729`). It never reads transcripts, although `openspec/specs/cross-session-messaging/spec.md:231` says so.
- Its only caller is the MCP dispatch (`src-tauri/src/mcp/mod.rs:766-772`). The tool texts are at `src-tauri/src/mcp/mod.rs:494-498`.
- `search.global` of agent control and the window use the file search engine (`src-tauri/src/ctl/commands/git_files/search.rs:10`, `:48`). Its session scope reads the transcripts folder (`src-tauri/src/search/mod.rs:201-202`).
- `list_sessions` returns live sessions plus ended ones inside the history window (`src-tauri/src/mcp/directory.rs:118-167`). It releases the database lock before it returns (`:126-136`). Its order is workspace order, then session creation (`src-tauri/src/db/workspaces.rs:17`, `:21`).
- The descriptor carries `name`, `summary` and `last_activity` (`src-tauri/src/mcp/directory.rs:49-72`). An ended session without hook data takes `last_activity` from its row's `updated_at` (`:271-276`). The hook data is in memory only, and `updated_at` moves on creation, rename or branch, never during a turn (`src-tauri/src/agents/state.rs:144-149`). So after a restart that value is not the last activity.
- The transcript marker stores the end of the last turn, `last_stop_at`: on `Stop` (`src-tauri/src/hooks/server.rs:1374-1392`) and on the end of a Codex turn (`src-tauri/src/pty.rs:303-346`). Every ended session in the list has a marker (`src-tauri/src/mcp/directory.rs:146-153`). `get_all_session_transcripts` reads them all (`src-tauri/src/db/transcripts.rs:73-95`).
- `DaemonContext::with_db` runs one closure under the lock (`src-tauri/src/mcp/mod.rs:167-176`).

Storage:

- Summaries are written only by the upsert in `set_session_summary` (`src-tauri/src/db/transcripts.rs:11-28`), called by the runner (`src-tauri/src/mcp/summary/runner.rs:183`). The prompt asks for 2-3 sentences (`src-tauri/src/mcp/summary/mod.rs:32`).
- `session_summaries` cascades from `sessions` (`src-tauri/migrations/022_session_transcripts.sql:26-32`). Session delete and workspace delete rely on it (`src-tauri/src/db/sessions.rs:179-186`, `src-tauri/src/db/workspaces.rs:91`).
- A migration's version is its **position** in the list, not its file number (`src-tauri/src/db/mod.rs:313-316`). The last entry is 038 (`:310`). Each migration runs in one transaction that the runner owns (`:246-255`).
- Migrations run in `Database::open` (`src-tauri/src/db/mod.rs:220-237`), before the window exists. An error there panics (`src-tauri/src/lib.rs:400-402`).
- One test pins the version at 38 (`src-tauri/src/db/mod.rs:908`). Another re-runs 022 on a full database (`:749-764`). That drops `session_summaries` and its triggers, and the test still passes, because it reads only the table.

FTS5 is compiled in:

- `rusqlite` uses `bundled` (`src-tauri/Cargo.toml:28`), with `libsqlite3-sys` 0.41.0 (`src-tauri/Cargo.lock:3025-3026`). The `build.rs` of that crate, line 207, always passes `-DSQLITE_ENABLE_FTS5` to the bundled SQLite 3.55.0.

Measured with that same SQLite source, compiled alone, on throwaway databases:

| Summaries | Words each | Migration | One upsert | One delete | One search |
|---|---|---|---|---|---|
| 5,000 | 60 (real size) | 58 ms | 5 ms | 3 ms | 0.3 ms |
| 5,000 | 400 | 464 ms | 10 ms | 8 ms | 1 ms |
| 20,000 | 60 | 307 ms | 9 ms | 7 ms | 0.6 ms |

- Triggers fire on the upsert's update branch and on the foreign-key cascade. A second run of the migration leaves one entry per summary.
- Raw user text breaks FTS5: `fri-774` gives `no such column: 774`, a NUL gives `unterminated string`, and an empty expression is a syntax error. A word in double quotes, with inner quotes doubled, is plain text. A quoted word with only punctuation is ignored next to other words, and alone it matches nothing. A query of 20,000 words runs without error.
- The delete trigger scans the index once per cascaded row. A workspace that holds all the summaries takes 15 ms with 300 of them, 124 ms with 1,000 and 3.2 s with 5,000. Accepted at real sizes.
- Accepted: the order can tell an agent whether a hidden summary holds a word that two visible summaries also hold, because `bm25` counts every entry. Words of a deleted summary stay in the index blocks of the local file; no tool returns them.
- `bm25()` returns lower values for better matches.
- Every expected order in the delta specs was computed with this SQLite and the rules below.

## Execution order

1. `src-tauri/migrations/040_session_summaries_fts.sql` (new).
   - Drop the table and the three triggers if they exist. Then create FTS5 table `session_summaries_fts` with `session_id` unindexed and `summary`, tokenizer `unicode61 remove_diacritics 2`.
   - Fill it from `session_summaries`. Create triggers after insert, after update of `summary`, and after delete. Update deletes the old entry by session id and inserts the new one.
   - Risk: a failure stops startup. The runner rolls it back, the drops make a second run safe, and no existing table changes.
   - Rebuild: these same statements rebuild the index from `session_summaries`. They run only as a migration. A later change of tokenizer ships them again as a new migration. There is no rebuild at runtime.
2. `src-tauri/src/db/mod.rs`: register the file last, declare the new module, and set the pinned version to 39 (see "Merge").
3. `src-tauri/src/db/session_search.rs` (new): one read that takes the query and returns the `bm25` value per session id.
   - Split the query on whitespace and control characters. Quote each word. Add the prefix mark when the word ends in a letter or digit: FTS5 drops punctuation, so `"C++"*` would find every word with a `c` at its start. Words join with a space, which means "all". Use the first 32 different words of the first 1,024 bytes: `bm25` costs the square of the words, and 5,000 words held the lock for 19 s on 200 summaries.
   - With no words, return an empty map and run no SQL.
   - Database errors propagate. No silent fallback to substring only.
4. `src-tauri/src/mcp/messaging.rs`, `search_sessions`: keep the directory list first, then read the index and the transcript markers in one `with_db` call.
   - An empty trimmed query returns the list as today, before any sort.
   - Give each session its first matching rule, as the spec orders them; rule 2 has two groups, with the query as written first. Drop sessions with none.
   - Stable sort by rule, then `bm25` ascending with a missing value last, then activity time descending. That time is the marker's `last_stop_at` for an ended session, and the later of `last_activity` and `last_stop_at` for a live one. The stable sort leaves directory order as the last tie-break.
   - Do not change `last_activity` in the descriptor: `list_sessions` and `get_session` return it to agents.
   - The result shape and note do not change.
   - Risk: never call `with_db` while a guard is held, or it deadlocks. `list_sessions` has already released its own.
   - Index entries of sessions that the list does not show are ignored, so the visibility rules stay in one place.
5. `src-tauri/src/mcp/mod.rs`, the two tool texts: matches by name and summary, most relevant first, words in any order, plain text, empty means all. Keep the sentences about `messageable`.

## Tests

New file `src-tauri/src/mcp/search_sessions_tests.rs`, declared at the end of `messaging.rs` like its neighbours (`src-tauri/src/mcp/messaging.rs:1413-1415`). Existing test files stay untouched, because archived changes lock several.

- Follow the context and session helpers of `src-tauri/src/mcp/liveness_tests.rs:19-67`. An ended session needs a fresh transcript marker to be visible.
- The upgrade test drops the index table and triggers, writes the summary, and runs the migration file twice. It finds the file at run time by the suffix `_session_summaries_fts.sql`. So the module compiles before the file exists, and a new number at merge does not touch the locked test.
- Index tests query with reversed words. The substring rule would hide an empty index from a literal query.
- The index count reads `session_summaries_fts` through `Database::conn`.

## Merge

- **FRI-771 (`archive-workspaces`) owns 039.** If it merges first, put 040 after it in the list and set the pinned version to 40.
- If this change merges first, rename its file to 039, and FRI-771 takes 040. Never insert a migration before one that already ran on a real database: the runner would skip the inserted one.
- Until then this branch registers 040 at position 39. Do not run its build on the real profile, or that profile would skip the 039 of FRI-771.
- FRI-771 hides archived workspaces. If it filters `list_sessions`, search follows with no extra work. At merge, confirm that filter and add one search test with an archived workspace.
- `ctl-notices` also edits `src-tauri/src/mcp/mod.rs`, and `picker-context` edits `src-tauri/src/db/sessions.rs`. Neither touches the lines of this plan.
