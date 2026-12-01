# Implementation Plan: codex-session-summaries

> Grounded in current codebase, symbols verified 2026-12-01 on main 1dcd0a4b.

## Verified codebase facts (do not re-assume)

- `summarize_transcript(backend, cfg, agent_cmd, transcript_path)` reads `read_tail(transcript_path, TRANSCRIPT_BUDGET_BYTES)` and bails on an empty result before matching the backend (`src-tauri/src/mcp/summary/mod.rs:68-77`). `TRANSCRIPT_BUDGET_BYTES` is 48,000 (`mod.rs:37`).
- `read_tail` / `read_tail_from` seek to `len - window` and drop the first partial line when the file is larger than the budget (`mod.rs:302-338`). Locked tests for it live in `src-tauri/src/mcp/summary/read_tail_tests.rs` (`mod.rs:415-417`).
- `summarize_transcript` has one production caller: `run_generation` (`src-tauri/src/mcp/summary/runner.rs:161-163`), spawned by `maybe_spawn(db, agents, session_id, project, transcript_path, consumed_last_stop_at)` (`runner.rs:69-118`). Under `cfg(test)` `maybe_spawn` records the session id in `test_triggers` and returns (`runner.rs:78-83`); `was_triggered` reads it (`runner.rs:46-48`).
- `describe_session` filters the trigger with `trigger_summary && s.agent_id != "codex"` (`src-tauri/src/mcp/directory.rs:216-219`) and calls `maybe_spawn` only when the session is dirty (`directory.rs:216-233`). `maybe_spawn` has no other caller.
- `src-tauri/src/mcp/directory_codex_tests.rs:76-87` asserts that `get_session` on a Codex session does NOT trigger generation (FRI-635). This change reverses that requirement, so the test must flip to assert the trigger. `directory_codex_tests.rs:63-74` asserts `summary.is_none()` for a closed Codex session with no stored summary; that stays true (generation is detached).
- Agent ids are the strings `"claude-code"` and `"codex"` on `Session::agent_id` (`directory.rs:218`).
- Rollout line envelope: `{timestamp, type, payload}` (`src-tauri/src/agents/codex/rollout_tail.rs:6`).

## Execution order

1. `mod.rs`: add `pub enum TranscriptFormat { ClaudeCode, CodexRollout }` and a pure `fn codex_conversation(tail: &str) -> String` (extract + label + tool names). It skips lines that do not contain `"response_item"` before parsing JSON, and returns an empty string when no `User:` or `Assistant:` line was produced (tool names alone count as empty). Lines are joined with `\n` and the result has NO trailing newline: with a trailing newline, a last line longer than 48,000 bytes would make the trim return an empty string.
2. `mod.rs`: `fn condense_codex_rollout(path) -> Result<String>` opens the file, takes `len` from `metadata()` once (same pattern as `read_tail`, `mod.rs:303-311`), calls `read_tail_from(&mut file, len, CODEX_ROLLOUT_WINDOW_BYTES)` with 2 MiB, runs `codex_conversation`, then trims with `read_tail_from(&mut std::io::Cursor::new(bytes), bytes_len, TRANSCRIPT_BUDGET_BYTES)`. Never slice the `String` by byte index: a multibyte cut would panic inside the detached task and leave `in_flight` holding the session (`runner.rs:106-117`).
3. `mod.rs`: a pure seam `fn summary_input(path: &Path, format: TranscriptFormat) -> Result<String>`: `ClaudeCode` → `read_tail(path, TRANSCRIPT_BUDGET_BYTES)`, `CodexRollout` → `condense_codex_rollout(path)`. `summarize_transcript` takes `format`, calls `summary_input` inside `tokio::task::spawn_blocking` (move `transcript_path.to_path_buf()` into the closure) (map a join error to `anyhow`), and keeps the empty-input bail before the backend match.
4. `runner.rs`: `maybe_spawn` and `run_generation` take and forward the format.
5. `directory.rs`: drop the `!= "codex"` filter; map `s.agent_id` to the format (`"codex"` → `CodexRollout`, anything else → `ClaudeCode`). Update the WHY comment above it (the Codex sentence no longer holds).
6. Update the two existing `summarize_transcript` test calls in `mod.rs` with `TranscriptFormat::ClaudeCode`.

## Plan

- Output format of the condensed input, one line per item: `User: <text>`, `Assistant: <text>`, `Tool: <name>`. Newlines inside a message text are kept (the trim works on line boundaries; a message spanning lines can lose its first lines at the cut, which is acceptable).
- Text parts of one message are joined with a newline. Image or audio parts are ignored.
- Tag rule: trimmed text starts with `<`, the tag name up to the first `>` is non-empty and only `[a-z_]`, and the trimmed text ends with `</name>`.

## Per-phase risk

- [Signature change breaks callers] → only `run_generation` and two unit tests call `summarize_transcript`; the compiler lists them.
- [Claude Code input drifts] → the `ClaudeCode` arm of `summary_input` calls the unchanged `read_tail`; a test compares `summary_input(path, ClaudeCode)` with `read_tail(path, TRANSCRIPT_BUDGET_BYTES)`.
- [Directory test for a markerless Codex session passes for the wrong reason] → a dead session without a marker returns `Ok(None)` before the trigger (`directory.rs:198-206`). The test must use a LIVE Codex session without a marker: add a test helper in `directory_codex_tests.rs` that builds the context without writing the marker and registers the session as live through the same `AgentRuntimeState` API that `make_live` in `directory.rs`'s own test module uses (read that helper and replicate its calls; do not make the private helper public).
- [Memory on huge rollouts] → the 2 MiB seek bound.

## Verification

- `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test`
- `rustfmt --edition 2024 --config skip_children=true` on the touched files.
- Manual (walk): a Codex session that ran a turn shows a summary in `get_session` a moment after the first call.
