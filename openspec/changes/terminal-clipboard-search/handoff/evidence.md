## Build

Commands run in the worktree and the tail of their real output.

- `cd src-tauri && cargo clippy --all-targets -- -D warnings`: `Finished dev profile [unoptimized + debuginfo] target(s)`, no warnings from the crate.
- `cd src-tauri && cargo test`: `test result: FAILED. 2540 passed; 1 failed; 6 ignored; 0 measured; 0 filtered out`. The one failure is the locked Red test `terminal::session::search_tests::stable_rows_survive_new_output` (see Deviations). The 6 ignored are the 5 pre-existing plus the new timing spike.
- `cd src-tauri && rtk proxy cargo fmt --check`: no output (clean). Touched files were formatted with `rustfmt --edition 2024 --config skip_children=true <file>`.
- `pnpm exec tsc --noEmit`: `TypeScript: No errors found`.
- `pnpm test`: `Test Files  192 passed (192)`, `Tests  2014 passed (2014)`.
- `openspec validate terminal-clipboard-search`: valid, only the existing "requirement text very long" warnings.

### Lock-budget spike (task 3.8), release build, LTO off, 16 codegen units

Test: `search_spike_lock_budget` in `src-tauri/src/terminal/session_search_spike_tests.rs` (`#[ignore]`), 10,000 rows of 200 columns.

- Single-lock `collect_logical_lines`: 64.17 ms, 85.80 ms and 69.12 ms in three runs (noisy machine). Over the 10 ms budget, so task 3.8b was implemented.
- `find_matches` off the lock: 25.30 ms, 32.72 ms, 25.29 ms.
- Chunked copy at 1,000 rows per chunk: longest lock hold 10.08 ms (11 chunks), at the budget edge.
- Chunked copy at 500 rows per chunk (shipped): longest lock hold 3.90 ms over 21 chunks, total 71.76 ms. Command: `CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 cargo test --release --lib search_spike -- --ignored --nocapture` printed `test result: ok. 1 passed`.

### Task 3.8b

`collect_logical_lines_chunked` in `src-tauri/src/terminal/session.rs`, used by `terminal_search`. New tests (written here, not locked) in `src-tauri/src/terminal/session_search_chunk_tests.rs`: chunked equals single-lock copy, a wrapped chain across a chunk boundary stays one line, a column change between chunks restarts with the new epoch, rows evicted between chunks are skipped without panic, repeated column changes fall back to one full-lock copy.

### Deviations

- `stable_rows_survive_new_output` (locked Red, `session_search_tests.rs:136-143`) contradicts its own spec scenario and cannot pass with a correct implementation. It writes `lines(20)` (`line1` to `line20`), searches `line3`, then appends `lines(5)` (`line1` to `line5`, which contains a new `line3` row) and asserts the match list is identical. The appended output legitimately adds a second match (`[(2,0,4)]` before, `[(2,0,4),(22,0,4)]` after). The spec only requires the old row to stay valid; the test should compare against `before` plus the new match, or search a query the appended lines do not contain. Task 3.1 stays unchecked for this reason.
- Chunk size is 500 rows instead of the 1,000 of design D5, because 1,000 measured 10.08 ms (over the 10 ms gate) and 500 measured 3.90 ms.
- `terminal_clipboard_write` now takes an `AppHandle` (Tauri injects it, the frontend call is unchanged) to reach the single ordered clipboard worker.
- Walk tasks 8.4 to 8.7 are not run (manual).

## Ruling and gates (orchestrator, base 79a491fe)
- Red conflict: `stable_rows_survive_new_output` asserted identical match lists although the appended output legitimately adds a match. Ruled against the spec scenario (only the old stable row must stay valid): the test now asserts the old matches are an unchanged prefix of the new list. Re-locked. Passes.
- work-gates.sh: 5 SKIP, 6a PASS, 6b PASS, 6c PASS, 6d PASS, Red locks PASS (12 files). B5 security REQUIRED by path match: covered by the batch security review (OSC 52 clipboard write is a real boundary).
- Builder: clippy clean, cargo 2540 passed + the ruled test, fmt clean, tsc clean, vitest 192 files / 2014 tests.
