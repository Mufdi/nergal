## 1. Storage

- [x] 1.1 Test (Red): "The upgrade keeps every session", "Deleting removes the memory" (`src-tauri/src/db/session_artifacts_tests.rs`; lists through `list_session`, so these turn green at 2.3; create its empty signature here so the crate compiles)
- [x] 1.2 Add `src-tauri/migrations/041_session_artifact_history.sql`. Table `session_conversations`: `session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE`, `conversation_id TEXT NOT NULL`, `chain TEXT`, `scanned_stamp TEXT`, primary key (`session_id`, `conversation_id`). Table `session_publishes`: `session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE`, `artifact_id TEXT NOT NULL`, `published_at TEXT NOT NULL`, `title TEXT`, `version TEXT`, `url TEXT`, `page_named INTEGER NOT NULL DEFAULT 0`, `page_path TEXT`, `ordinal INTEGER NOT NULL DEFAULT 0`, primary key (`session_id`, `artifact_id`, `published_at`, `ordinal`). `page_named` 1 with no path means a dropped page. No `BEGIN`/`COMMIT`. Register it and move the version test to 41
- [x] 1.3 Add `src-tauri/src/db/session_artifacts.rs` (plan step 2)

## 2. Recording

- [x] 2.1 Test (Red): "A new conversation keeps the earlier publishes", "A deleted transcript keeps its remembered publishes" (`src-tauri/src/agents/claude_code/artifact_history_tests.rs`; lists through `list_session`; the `earlier` assertions of group 2 turn green at 3.2, so declare the field here)
- [x] 2.2 Expose the parsed publishes and the skipped-file signal (plan step 3, D3)
- [x] 2.3 `conversation_source`, `list_core`, `learned`, `list_session` and the command (plan step 5, D5)
- [x] 2.4 Test (Red): "A conversation is recorded when the session leaves it", "A conversation is recorded when it ends", "A Codex session records nothing" (drive `record_cc_conversation_id`, then `index_conversation` for each id it returns; create both signatures first, green at 2.5)
- [x] 2.5 Add `index_conversation` and wire it in the hook server (plan step 6)
- [x] 2.6 Test (Red): "A later publish of a left conversation is recorded", "An unreadable subagent transcript is read again"
- [x] 2.7 Scan records: chain ids and the stamp over every scanned file, with the missing-target helper (plan step 4, D6)

## 3. The two groups

- [x] 3.1 Test (Red): "An artifact published again appears once", "A later conversation keeps or drops the page", "A resumed conversation returns to the first group"
- [x] 3.2 Mark fresh publishes of the current chain and set `earlier`; current entries first (D4)
- [x] 3.3 Test (Red): "A resumed conversation does not bring back an old page", "One artifact under two identifiers stays one", "A move to a continuation keeps one group"
- [x] 3.4 Overlay by the publish key and skip conversations of the current chain (D3, D6)
- [x] 3.5 Test (Red): "An unreadable earlier transcript keeps its entries"
- [x] 3.6 Warn and keep the stored rows when an earlier scan fails

## 4. Safety of stored values

- [x] 4.1 Test (Red): "A stored foreign link is not offered", "A stored page path follows the preview rules", "A preview of an earlier entry reads its page"
- [x] 4.2 Filter stored links and paths again; `read_core` and its cache cover both groups, keyed by session

## 5. Panel

- [x] 5.1 Test (Red): "Earlier publishes appear below the current ones", "No earlier publishes shows no headings", "Only earlier publishes" (`src/components/artifacts/ArtifactsHistory.test.tsx`; add `earlier?: boolean` to `Entry` in `src/test/artifactsBackend.ts`)
- [x] 5.2 Headings and the inline empty line
- [x] 5.3 Test (Red): "Arrow keys cross the two groups", "A reload keeps the selection across groups"
- [x] 5.4 One `<ul>` across both groups, rows keyed by entry id
- [x] 5.5 Test (Red): "The gallery control opens the fixed address", "The gallery control shows without publishes"
- [x] 5.6 The `All account artifacts` control (plan step 7)
- [x] 5.7 Update item 8 of `docs/architecture.md`

## 6. Review fixes

- [x] 6.1 Test (Red): "A nested headless run is not a conversation of the session", "The first row brings its heading into view"
- [x] 6.2 On the end of a conversation, index it only when the session already knows its id (the stored one or a remembered one)
- [x] 6.3 Scroll the list to its top when the first row is selected

## 7. Verification

- [x] 7.1 `cd src-tauri && cargo clippy -- -D warnings && GIT_CONFIG_GLOBAL=/dev/null cargo test && cargo fmt --check && cd .. && npx tsc --noEmit`
- [x] 7.2 `npx vitest run` and `pnpm build`; the existing artifacts tests stay unchanged and green
- [ ] 7.3 Walk: publish a page, run `/clear`, and see it under `Earlier in this session` with its preview. Open the panel first only after `/clear`, to cover the hook wiring
- [ ] 7.4 Walk: `All account artifacts` opens the gallery in the external browser and the prompt stays untouched
