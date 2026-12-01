# Evidence: incremental-transcript-reads (FRI-633)

## Red

Files (locked in `.red-tests`):

- `src-tauri/src/agents/claude_code/cost_scan_tests.rs`, wired from `cost.rs` as `scan_tests`
- `src-tauri/src/mcp/summary/read_tail_tests.rs`, wired from `mcp/summary/mod.rs` as `read_tail_tests`

Stubs added in production code (no behavior, tests fail on assertions): in `cost.rs`, `SCAN_BLOCK_BYTES`, `MAX_CACHED_TRANSCRIPTS`, `ScanState`, `needs_parse`, `scan_from`, `file_identity`, and the `cfg(test)` accessors `cached_offset` and `cache_len`; in `mcp/summary/mod.rs`, a `cfg(test)` `read_tail_from`. The Builder removes the `cfg(test)` gate on `read_tail_from` when `read_tail` delegates to it. `full_scan_reference` lives in the locked test file, not in `cost.rs`, so the oracle cannot drift.

Failing by assertion (24):

- scan_tests: incremental_scan_equals_full_scan_and_reads_only_the_tail, second_scan_ignores_bytes_before_the_offset, effort_survives_an_append_without_effort, shrunk_file_resets_to_zero, replaced_file_with_a_new_inode_resets_to_zero, file_identity_is_the_inode_on_unix_and_absent_elsewhere, final_record_without_a_newline_counts, truncated_trailing_line_is_not_consumed_and_counts_once_when_completed, complete_unterminated_record_is_not_counted_twice_after_its_newline, unterminated_object_without_usage_or_effort_is_not_consumed, single_usage_line_over_one_block_matches_reference, invalid_utf8_line_is_skipped, line_rules_apply_together, read_error_after_block_one_keeps_the_last_committed_state_and_resumes, read_error_on_the_first_read_leaves_the_state_untouched, needs_parse_accepts_usage_and_effort_and_rejects_api_requests, multi_block_file_matches_reference_through_both_entry_points, random_growth_matches_reference_and_offset_at_every_step, cache_evicts_the_oldest_touched_beyond_the_cap, missing_file_after_a_scan_yields_an_empty_scan_and_drops_the_entry
- read_tail_tests: a_file_that_grew_after_the_length_read_never_exceeds_the_budget, a_small_file_that_grew_is_returned_only_up_to_the_pinned_length, invalid_utf8_before_the_window_does_not_fail_the_read, cut_inside_a_multibyte_character_starts_at_the_next_line

Passing already (regression guards against the old algorithm): ascii_files_match_the_previous_algorithm_for_any_budget, budget_equal_to_the_length_returns_the_whole_file, missing_file_is_an_error. All 22 pre-existing tests in `agents::claude_code::cost` and `mcp::summary` still pass.

Correction: `invalid_utf8_before_the_window_does_not_fail_the_read` miscounted its fixture (21 bytes, not 20); it now uses budget 13, keeps the invalid bytes before the window, and guards the length.

Correction 2: `cache_evicts_the_oldest_touched_beyond_the_cap` now runs on its own `ScanCache::new(64)` instance; filling the process-wide cache evicted other tests' slots in parallel runs. 200 runs of the cost tests with 32 threads: 0 failures.

Command (from `src-tauri`, shared cargo target dir): `cargo test --lib -- agents::claude_code::cost mcp::summary`

```
test result: FAILED. 25 passed; 24 failed; 0 ignored; 0 measured; 1613 filtered out; finished in 0.10s
```

`cargo fmt --check`: exit 0. `cargo clippy --all-targets -- -D warnings`: exit 0 (one pre-existing manifest warning, unused `pulldown-cmark`).

## Green

Implementation: `src-tauri/src/agents/claude_code/cost.rs` (path-keyed cache of `Arc<Mutex<ScanState>>` slots, `scan_from` over 1 MiB blocks with a carry buffer, inode identity on unix) and `src-tauri/src/mcp/summary/mod.rs` (`read_tail` delegating to `read_tail_from`, `take(budget)` pinned to the length read).

Commands run from `src-tauri` with the shared cargo target dir:

- `cargo test`: `1659 passed, 5 ignored (5 suites)`. The 24 Red tests pass, including the corrected `invalid_utf8_before_the_window_does_not_fail_the_read`.
- `cargo clippy --all-targets -- -D warnings`: exit 0 (one pre-existing manifest warning, unused `pulldown-cmark`).
- `rustfmt --edition 2024 --config skip_children=true` on both changed files, then `cargo fmt --check`: exit 0.
- Locks: `git hash-object` of both locked test files equals `handoff/.red-tests`.
- `~/.claude/skills/work/scripts/work-gates.sh main incremental-transcript-reads`: gates 2, 5, 6a-6d PASS or SKIP.
- `openspec validate incremental-transcript-reads`: valid.
- Comment audit: every added comment states a why (lock order, `touched` placement, carry buffer, unterminated tail, pinned length, newline cut).
- Task 3.5 is covered by the scan tests that compare totals with `full_scan_reference` on grown files; no task measures time on a large synthetic file. Task 3.4 (`npx tsc --noEmit`) has no frontend change in this diff.

## Review fixes

`cost.rs` now holds the cache in `pub(crate) struct ScanCache { slots, cap, clock }` with `new(cap)`, `scan(path)` and `cfg(test)` `cached_offset`/`len`. Production keeps one `static` instance (cap `MAX_CACHED_TRANSCRIPTS`) and `scan_transcript` delegates to it, so a test can evict from its own instance without disturbing parallel scan tests. Lock order unchanged. After the change: `cargo test` 1659 passed, 5 ignored; `cargo clippy --all-targets -- -D warnings` exit 0; `cargo fmt --check` exit 0; locks and gates PASS. The locked eviction test still targets the static instance until the test-writer switches it to `ScanCache::new(64)`.

## Walk record (2026-12-01)

The user walked the reduced review table (walk 1 on the 2026-11-30 integration build, walk 2 on the follow-up builds) and approved it. The manual steps the reduced table left out (edge cases and obvious checks) were closed on the user's explicit decision of 2026-12-01 that the automated tests cover them; they were not walked.
