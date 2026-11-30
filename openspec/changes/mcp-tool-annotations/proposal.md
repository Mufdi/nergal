Linear: FRI-631

## Why

Codex 0.171 decides whether an MCP tool call needs approval from the tool's MCP annotations. Nergal's 15 tools declare no annotations, so Codex treats every one as destructive. With the "Accept edits" preset Codex runs with `--ask-for-approval never` and rejects every Nergal tool call. With the default preset it asks for approval on every call, even `whoami`.

## What Changes

- Each tool in the Nergal MCP registry declares the MCP `annotations` object that matches what the tool does.
- Read tools declare `readOnlyHint: true`: `whoami`, `list_sessions`, `get_session`, `search_sessions`, `list_threads`, `get_worktree_request_status`, `list_tracker_tasks`, `get_tracker_task`, `get_pr_status`, `get_git_status`.
- Tools that change local Nergal state declare `readOnlyHint: false`, `destructiveHint: false` and `openWorldHint: false`: `send_to_session`, `read_messages` (it marks returned messages as delivered), `create_worktree_session`, `request_session_resume`, `cancel_worktree_request`.
- `openWorldHint` is `true` on two read tools that reach an outside service: `get_pr_status` reads GitHub through `gh`, and `get_session` can start a headless agent call to regenerate a stale summary. Every other tool declares `false`.
- The degraded `tools/list` of the stdio shim returns the same annotations, because it already vendors the daemon registry.
- Nergal does not write `default_tools_approval_mode` into the user's Codex config.
- `whoami` stops triggering summary generation: it reads its own descriptor without the refresh that only `get_session` may start, as the session-directory and session-summary specs already require.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nergal-mcp-server`: the tool registry gains a requirement that every tool declares MCP annotations, with the classification above.
- `session-directory`: the `get_session` requirement states that other tools building the same descriptor, such as `whoami`, never trigger summary generation.

## Impact

- Code: `src-tauri/src/mcp/mod.rs` (`tool_definitions`), `src-tauri/src/mcp/directory.rs` (`whoami` and `get_session` descriptor build), and a test-only seam in `src-tauri/src/mcp/summary/runner.rs`. The shim (`src-tauri/src/mcp/shim.rs`) reuses the tool list and needs no change.
- Agents: Codex runs Nergal tools without approval in its default `auto` tool-approval mode, including `send_to_session`, which starts a turn in another session (risk accepted by the user, see design). Claude Code treats read-only tools as read-only and concurrency-safe; its permission rules do not change.
- Rollout: the app must restart after install, and open agent sessions keep the old tool list until they restart. A revert undoes the change.
- No config migration, no schema change, no new dependency.
- FRI-622 (parked, unmerged) also edits `tool_definitions`; its branch must rebase over this change.
