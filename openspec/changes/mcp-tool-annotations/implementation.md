# Implementation Plan: mcp-tool-annotations

> Grounded in current codebase, symbols verified 2026-11-30 on main `b3a6f3f`. Codex behavior verified against `openai/codex` tag `rust-v0.171.0`.

## Verified codebase facts (do not re-assume)

- `tool_definitions()` at `src-tauri/src/mcp/mod.rs:236` returns the 15 tool entries as `serde_json::Value` built with `json!` (entries span `mod.rs:238-397`). Each entry has `name`, `description`, `inputSchema`; none has `annotations`.
- The daemon answers `tools/list` with exactly that list: `mod.rs:414`.
- The degraded shim answers `tools/list` with the same function: `src-tauri/src/mcp/shim.rs:161`. `degraded_response` (`shim.rs:155`) and `Origin` (`shim.rs:134`) are private to `shim`, so a shim test must live in a child module of `shim`.
- Existing name-order test: `tools_list_returns_directory_and_messaging_tools` at `mod.rs:863`. Existing shim parity test compares names only: `degraded_tools_list_matches_registry` at `shim.rs:227`, inside the inline `mod tests` at `shim.rs:198`. A `#[path]` module declared inside that inline module would resolve under `src/mcp/shim/tests/` and not compile, so the drift guard extends the existing test in place.
- `src-tauri/src/mcp/worktree_sessions.rs:1120` also enumerates `tool_definitions()` names; unaffected by an added field.
- Test files attach with `#[cfg(test)] #[path = "<file>.rs"] mod <name>;` (`mod.rs:820-826`).
- `read_messages` marks returned messages delivered: `read_messages` at `src-tauri/src/mcp/messaging.rs:339`, `mark_cross_session_agent_consumed` at `messaging.rs:347` (doc comment "take-on-read" in the tool description, `mod.rs:278`).
- `get_session` (`src-tauri/src/mcp/directory.rs:173`) may call `crate::mcp::summary::runner::maybe_spawn` (`directory.rs:208`), which runs the default agent's headless print command (`src-tauri/src/mcp/summary/runner.rs:130-143`).
- `send_to_session` wakes an idle target through `delivery::drain_idle` (`src-tauri/src/mcp/messaging.rs:323`); `SessionDelivery::wake_idle` (trait at `src-tauri/src/mcp/delivery.rs:40`, app implementation at `delivery.rs:84-94`, which calls `crate::pty::paste_to_session`) pastes a sanitized note into the target PTY and submits it.
- The stdio shim relays one request at a time (`src-tauri/src/mcp/shim.rs:55-115`).
- Codex: `requires_mcp_tool_approval` (`codex-rs/core/src/mcp_tool_call.rs:2855-2868`) and `requires_mcp_tool_approval_for_mode` (`:2870-2882`). Annotations come from `tool_info.tool.annotations` (`:2238`).
- "Accept edits" maps to `--ask-for-approval never --sandbox workspace-write`: `src-tauri/src/agents/codex/adapter.rs:182-188`.

- `whoami` (`src-tauri/src/mcp/directory.rs:96`) calls `get_session` (`directory.rs:97`); `get_session` (`directory.rs:173`) calls `maybe_spawn` when the session is dirty (`directory.rs:205-208`). Existing test helpers: `ctx()` (`directory.rs:311`) and `add_session` (`directory.rs:326`); `get_session_returns_clean_recent_dead_without_triggering` (`directory.rs:453`) shows the marker and summary setup.
- `maybe_spawn` (`src-tauri/src/mcp/summary/runner.rs:57`) debounces, takes the single-flight slot, then spawns `run_generation` with `tauri::async_runtime::spawn` (`runner.rs:86`); `run_generation` loads the user config and may start a real summary backend, so tests must never reach it.

## Execution order

1. Red (test-writer): `src-tauri/src/mcp/annotations_tests.rs` (table test + Codex auto-rule test), attached at file level of `mod.rs`. The test-writer also widens the shim parity test in `shim.rs` (drift guard, green before and after).
2. Green (Builder): add an `"annotations"` object to each of the 15 entries in `tool_definitions()`, per the spec table.
3. Gates: clippy, tests, rustfmt on touched files, tsc unaffected.
4. Revision 1 Red (test-writer): the `#[cfg(test)]` recording seam in `maybe_spawn`, `src-tauri/src/mcp/directory_whoami_tests.rs` attached at file level of `directory.rs`, and the widened daemon `tools/list` test in `mod.rs` (drift guard).
5. Revision 1 Green (Builder): split the descriptor build in `directory.rs` (for example a private builder taking a trigger flag); `get_session` passes trigger on, `whoami` passes it off. Public signatures of `get_session` and `whoami` stay the same.

## Plan

- `src-tauri/src/mcp/mod.rs`, `tool_definitions()`: add `"annotations": { ... }` after `inputSchema` in each entry. Read tools: `{"readOnlyHint": true, "openWorldHint": <bool>}`. State-changing tools: `{"readOnlyHint": false, "destructiveHint": false, "openWorldHint": false}`.
- No other production file changes.

## Per-phase risk

- [A typo in a hint key (`readonlyHint`) silently does nothing in Codex] → the Red test asserts exact camelCase keys and values per tool.
- [The shim drifts from the daemon] → the widened shim test compares whole entries, not only names.
- [A later hint flip silently breaks the Accept-edits preset] → the Codex auto-rule test fails with that reason.
- [Description text drift] → descriptions stay untouched; the diff adds only `annotations`.

## Verification

- `cd src-tauri && cargo clippy -- -D warnings && cargo test && cd .. && npx tsc --noEmit`
- `rustfmt --edition 2024 --config skip_children=true <touched files>` (never bare `cargo fmt`).
- Manual walk: tasks 3.3-3.6 (setup preconditions, Codex Accept edits, Codex default preset, Claude Code unchanged).
