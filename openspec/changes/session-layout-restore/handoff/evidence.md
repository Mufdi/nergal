# Evidence

## Baseline

Merged branch (FRI-639 and FRI-640 code in), gates on 2026-12-02: vitest 1206 green, `npx tsc --noEmit` clean, build green, clippy clean, `cargo test` 2055 green.

## Red

Test-writer run, with minimal neutral stubs so every test compiles and fails on an assertion.

- Rust `src-tauri/src/db/session_layout_tests.rs`: 8 tests, 7 red, 1 green (`first_start_has_no_saved_layout`, vacuous against the stub). Plus the moved version assertion in `db/mod.rs` (`fresh_db_migrates_to_latest_version_with_022_schema`, now 34): red. `cargo test`: 2055 passed, 8 failed.
- vitest: 7 new files, 64 new tests, 52 red, 12 green (vacuous against the stubs: negative or no-op expectations). Full run: 1218 passed, 52 failed; `npx tsc --noEmit` clean.
  - `src/lib/layoutPersistence.test.ts`: 20 tests, 15 red
  - `src/lib/launchQueue.test.ts`: 11 tests, 8 red
  - `src/components/terminal/gatedSpawn.test.ts`: 15 tests, 13 red
  - `src/stores/layoutPersistence.test.ts`: 15 tests, 13 red
  - `src/stores/layoutPersistenceThrow.test.ts`: 1 test, 1 red
  - `src/stores/panesReplaceLayout.test.ts`: 2 tests, 2 red
