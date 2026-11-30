## 1. Tool annotations

- [x] 1.1 Test (Red): in a new `src-tauri/src/mcp/annotations_tests.rs`, attached at file level of `src-tauri/src/mcp/mod.rs` with `#[cfg(test)] #[path = "annotations_tests.rs"] mod annotations_tests;`, assert for every entry of `tool_definitions()` that its whole `annotations` object equals the expected JSON from the spec table (15 tools, no extra keys, `destructiveHint` absent on read-only tools), and that every registry name appears in exactly one table row (spec scenarios "tools/list carries the annotations" and "no tool is left unclassified").
- [x] 1.2 Test (Red): in the same file, replicate Codex 0.171's `auto` approval rule (readOnly true → no approval; otherwise `destructive.unwrap_or(true) || openWorld.unwrap_or(true)`) and assert that no tool in `tool_definitions()` needs approval; the failure message names the tool and says it would break the Codex "Accept edits" preset (spec scenario "no tool needs Codex approval in auto mode").
- [x] 1.3 Drift guard (passes before and after Green, not Red): widen `degraded_tools_list_matches_registry` in `src-tauri/src/mcp/shim.rs` from comparing names to comparing whole tool entries with `tool_definitions()` (spec scenario "the degraded shim returns the same annotations").
- [x] 1.4 Add the `annotations` object to each of the 15 entries of `tool_definitions()` in `src-tauri/src/mcp/mod.rs`, per the spec table. Change nothing else in the entries.

## 2. whoami reads without triggering summary generation

- [x] 2.1 Test (Red): add a test-only seam to `maybe_spawn` in `src-tauri/src/mcp/summary/runner.rs` that, under `#[cfg(test)]`, records the session id and returns before spawning (so no test can start a real summary backend). In a new `src-tauri/src/mcp/directory_whoami_tests.rs` attached at file level of `src-tauri/src/mcp/directory.rs`, assert that `whoami` on a dirty identified session records no trigger and returns the descriptor with a null summary, and that `get_session` on the same dirty session records one (spec scenario "whoami does not trigger summary generation").
- [x] 2.2 Test: extend `tools_list_returns_directory_and_messaging_tools` in `src-tauri/src/mcp/mod.rs` so the tool entries that `dispatch` returns for `tools/list` equal `tool_definitions()` as whole JSON values (drift guard on the daemon path, green before and after).
- [x] 2.3 Split the descriptor build in `src-tauri/src/mcp/directory.rs` so `get_session` keeps triggering generation and `whoami` reads the descriptor without calling `maybe_spawn`.

## 3. Verification

- [x] 3.1 `cd src-tauri && cargo clippy -- -D warnings && cargo test`, then `npx tsc --noEmit`, all green.
- [x] 3.2 `rustfmt --edition 2024 --config skip_children=true --check` on every touched `.rs` file passes.
- [x] 3.3 Manual walk setup: `codex --version` reports 0.171 or later; install with `pnpm tauri build --bundles deb` and `sudo dpkg -i`; restart Nergal; the MCP server and cross-session messaging are enabled in Settings.
- [x] 3.4 Manual walk: a new Codex session launched with the "Accept edits" preset calls `whoami`, sends to a live Claude Code session with `send_to_session`, reads with `read_messages`, calls `create_worktree_session` then `cancel_worktree_request`, and calls `request_session_resume` on an ended session (the request may stay pending at the human gate), with no `MCP tool call requires approval` error (spec scenario "Codex runs state-changing tools without an approval prompt"). Message delivery and wake for Codex targets is out of this change; the walk found it broken and it is tracked as its own issue.
- [x] 3.5 Manual walk: a new Codex session with the default preset calls `list_sessions` and `get_session` without an approval prompt.
- [x] 3.6 Manual walk: a new Claude Code session calls `list_sessions` and `send_to_session` and behaves as before (its own permission rules still apply).
