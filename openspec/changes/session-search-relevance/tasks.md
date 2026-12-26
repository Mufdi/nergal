One builder does all groups, in order. The builder needs cargo, through the batch wrapper.

## 1. Index

- [ ] 1.1 Test (Red): "An upgrade indexes existing summaries", "A regenerated summary replaces the indexed text", "Deleting sessions empties their index entries" (new test module; see plan, "Tests")
- [ ] 1.2 Add `src-tauri/migrations/040_session_summaries_fts.sql`: FTS5 table `session_summaries_fts` (`session_id` unindexed, `summary`; a virtual table has no types or FK), the fill, and three triggers (plan step 1)
- [ ] 1.3 Register it last in `migrate()` and update the version assertion (plan step 2)

## 2. Relevance

- [ ] 2.1 Test (Red): "The most relevant summary comes first", "Words match in any order and all are required", "Accents and word prefixes match"
- [ ] 2.2 Add the index query in `src-tauri/src/db/session_search.rs` (plan step 3)
- [ ] 2.3 Use it in `search_sessions` (plan step 4)

## 3. Order and plain text

- [ ] 3.1 Test (Red): "Name, word and inner text matches keep their order", "Equal relevance puts recent activity first", "Search syntax is plain text"
- [ ] 3.2 Sort by rule, relevance and activity (ended sessions use the transcript marker time), and quote each query word (plan steps 3 and 4)

## 4. Kept behaviour

- [ ] 4.1 Test (Red): "Find an inactive session read-only", "An empty query lists every session" (these pin current behaviour and pass before the change)
- [ ] 4.2 Update the tool description and the `query` description (plan step 5)

## 5. Verification

- [ ] 5.1 `cargo clippy -- -D warnings`, the full Rust suite with `GIT_CONFIG_GLOBAL=/dev/null`, and `cargo fmt --check`, through the batch wrapper
- [ ] 5.2 `npx tsc --noEmit`
- [ ] 5.3 `openspec validate session-search-relevance`
- [ ] 5.4 Merge check: the migration is last in the list, and its number is its position (plan, "Merge")
- [ ] 5.5 Upgrade walk in an isolated profile: start v0.6.0 data with two summaries, start this build, and confirm that the app opens and that `search_sessions` finds each one by two of its words in reversed order. A literal query proves nothing here. Never use the real profile.
