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

Command (from `src-tauri`, shared cargo target dir): `cargo test --lib -- agents::claude_code::cost mcp::summary`

```
test result: FAILED. 25 passed; 24 failed; 0 ignored; 0 measured; 1613 filtered out; finished in 0.10s
```

`cargo fmt --check`: exit 0. `cargo clippy --all-targets -- -D warnings`: exit 0 (one pre-existing manifest warning, unused `pulldown-cmark`).
