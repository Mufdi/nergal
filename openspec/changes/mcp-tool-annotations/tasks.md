## 1. Tool annotations

- [ ] 1.1 Test (Red): in a new `src-tauri/src/mcp/annotations_tests.rs`, attached at file level of `src-tauri/src/mcp/mod.rs` with `#[cfg(test)] #[path = "annotations_tests.rs"] mod annotations_tests;`, assert for every entry of `tool_definitions()` that its whole `annotations` object equals the expected JSON from the spec table (15 tools, no extra keys, `destructiveHint` absent on read-only tools), and that every registry name appears in exactly one table row (spec scenarios "tools/list carries the annotations" and "no tool is left unclassified").
- [ ] 1.2 Test (Red): in the same file, replicate Codex 0.171's `auto` approval rule (readOnly true → no approval; otherwise `destructive.unwrap_or(true) || openWorld.unwrap_or(true)`) and assert that no tool in `tool_definitions()` needs approval; the failure message names the tool and says it would break the Codex "Accept edits" preset (spec scenario "no tool needs Codex approval in auto mode").
- [ ] 1.3 Drift guard (passes before and after Green, not Red): widen `degraded_tools_list_matches_registry` in `src-tauri/src/mcp/shim.rs` from comparing names to comparing whole tool entries with `tool_definitions()` (spec scenario "the degraded shim returns the same annotations").
- [ ] 1.4 Add the `annotations` object to each of the 15 entries of `tool_definitions()` in `src-tauri/src/mcp/mod.rs`, per the spec table. Change nothing else in the entries.

## 2. Verification

- [ ] 2.1 `cd src-tauri && cargo clippy -- -D warnings && cargo test`, then `npx tsc --noEmit`, all green.
- [ ] 2.2 `rustfmt --edition 2024 --config skip_children=true --check` on every touched `.rs` file passes.
- [ ] 2.3 Manual walk setup: `codex --version` reports 0.171 or later; install with `pnpm tauri build --bundles deb` and `sudo dpkg -i`; restart Nergal; the MCP server and cross-session messaging are enabled in Settings.
- [ ] 2.4 Manual walk: a new Codex session launched with the "Accept edits" preset calls `whoami`, answers a message from an idle Claude Code session with `send_to_session` (status `delivered`), reads with `read_messages`, calls `create_worktree_session` then `cancel_worktree_request`, and calls `request_session_resume` on an ended session (the request may stay pending at the human gate), with no `MCP tool call requires approval` error (spec scenario "Codex runs state-changing tools without an approval prompt").
- [ ] 2.5 Manual walk: a new Codex session with the default preset calls `list_sessions` and `get_session` without an approval prompt.
- [ ] 2.6 Manual walk: a new Claude Code session calls `list_sessions` and `send_to_session` and behaves as before (its own permission rules still apply).
