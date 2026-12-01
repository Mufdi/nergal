## 1. Codex rollout input

- [x] 1.1 Test (Red): the session-summary scenarios "User and assistant text is kept in order", "Injected context is dropped", "Developer and system messages are dropped", "Invalid lines are skipped", "The input keeps the last 48,000 bytes", "A last message longer than the budget", "The cut lands inside a multibyte character", "A rollout larger than the read bound", "A rollout without conversation produces no summary", "A tail with only tool calls produces no summary" and "Claude Code input is unchanged" (through the pure `summary_input(path, format)` seam), with rollout fixtures written in the test
- [x] 1.2 Add `TranscriptFormat` and the pure Codex extractor in `src-tauri/src/mcp/summary/mod.rs`, with the 2 MiB seek bound and the 48,000-byte trim
- [x] 1.3 Give `summarize_transcript` the format argument; keep the empty-input bail before any backend call

## 2. Directory trigger

- [x] 2.1 Test (Red): flip `get_session_on_a_codex_session_does_not_spawn_summary_generation` in `src-tauri/src/mcp/directory_codex_tests.rs` to the session-directory scenario "A dirty Codex session starts summary generation", and add "A Codex session without a marker starts no generation" with a LIVE Codex session that has no marker
- [x] 2.2 Forward the format through `maybe_spawn` and `run_generation` in `src-tauri/src/mcp/summary/runner.rs`
- [x] 2.3 Remove the Codex skip in `describe_session` (`src-tauri/src/mcp/directory.rs`) and map `agent_id` to the format

## 3. Verification

- [x] 3.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test`; rustfmt with `--edition 2024 --config skip_children=true` on the touched files
- [x] 3.2 Walk: in the installed `.deb`, a Codex session that finished a turn returns a summary from `get_session` shortly after the first call
