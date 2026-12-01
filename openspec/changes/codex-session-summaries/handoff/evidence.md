## Red (tasks 1.1, 2.1)

Tests (src-tauri/src/mcp/summary/codex_input_tests.rs): user_and_assistant_text_is_kept_in_order, custom_and_local_shell_tool_calls_keep_their_names, injected_context_is_dropped, developer_and_system_messages_are_dropped, invalid_lines_are_skipped, the_input_keeps_the_last_48000_bytes, a_last_message_longer_than_the_budget_is_not_empty, the_cut_lands_inside_a_multibyte_character, a_rollout_larger_than_the_read_bound_reads_only_the_tail, a_rollout_without_conversation_produces_no_summary, a_tail_with_only_tool_calls_produces_no_summary, codex_conversation_is_empty_for_tool_names_alone, codex_conversation_has_no_trailing_newline, claude_code_input_is_unchanged.

Tests (src-tauri/src/mcp/directory_codex_tests.rs): get_session_on_a_dirty_codex_session_starts_summary_generation, get_session_on_a_live_codex_session_without_a_marker_starts_no_generation.

Command: `cd src-tauri && cargo test --no-run`

Result: the lib test target fails to compile (TranscriptFormat, summary_input, codex_conversation missing; summarize_transcript takes 4 args, not 5). The directory tests cannot run until the API exists, so their Red state is the same compile failure.

```
error[E0425]: cannot find function `codex_conversation` in this scope
error[E0433]: cannot find type `TranscriptFormat` in this scope
error[E0425]: cannot find function `summary_input` in this scope
error: could not compile `nergal` (lib test) due to 10 previous errors
```

## Green (tasks 1.2-2.3)

Commands (run in `src-tauri` with the shared target dir):

- `cargo clippy --all-targets -- -D warnings`: finished clean (only the pre-existing `unused dependency pulldown-cmark` manifest warning).
- `cargo test`: `test result: ok. 1987 passed; 0 failed; 5 ignored` (lib), plus the two single-test targets passing. All 14 `codex_input_tests` and the 2 new `directory_codex_tests` pass.
- `rustfmt --edition 2024 --config skip_children=true` on `summary/mod.rs`, `summary/runner.rs`, `directory.rs`.
- `git hash-object` of both locked test files matches `handoff/.red-tests`.

Deviations: none. Anchors in `implementation.md` that moved were updated.

## Red (review nits)

Command: `cargo test codex_input` in `src-tauri` with the shared target dir.

- `a_rollout_larger_than_the_read_bound_reads_only_the_tail`: rewritten with `function_call_output` filler (dropped by the extractor), so only the 2 MiB bound can exclude the head message. Passes against the current implementation.
- `pasted_image_markers_are_dropped`: new, FAILS (Red) as expected; the `<image ...>` and `</image>` marker parts still reach the input.
- Other 13 `codex_input_tests`: pass. Totals: 14 passed, 1 failed.

## Review fixes

- `cargo clippy --all-targets -- -D warnings`: finished clean.
- `cargo test`: 1990 passed, 5 ignored (5 suites); `pasted_image_markers_are_dropped` green; locked test hashes unchanged.
- `openspec validate codex-session-summaries`: valid (two length warnings on existing requirements).
