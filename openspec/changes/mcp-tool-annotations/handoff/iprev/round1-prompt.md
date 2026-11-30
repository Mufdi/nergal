You are a senior engineer performing an independent review of a proposed implementation plan.

Evaluate it for:
1. Correctness — does the approach actually solve the stated problem?
2. Completeness — missing steps, edge cases, failure modes
3. Concurrency / state integrity — races, stale reads, lock ordering
4. Test coverage — is there a clear way to verify each change?
5. Security — auth, input validation, secret handling, injection surfaces
6. Rollback — is the change reversible? What happens on partial failure?

List issues as a numbered markdown list with severity (critical/high/medium/low). Be specific — cite sections of the plan. Do not soften findings. You may read the repository at /home/felipe/Projects/cluihud (read-only) to check the plan's code claims. The Codex source the plan cites is saved at /tmp/claude-1000/-home-felipe-Projects-cluihud/5d9d0692-4fa6-43e0-a7cd-fce25251a9ad/scratchpad/mcp_tool_call_0171.rs (openai/codex tag rust-v0.171.0, codex-rs/core/src/mcp_tool_call.rs).

Settled user decisions (do not re-litigate): annotate the tool registry instead of writing default_tools_approval_mode into the user Codex config; Codex is unfrozen; no MCP protocol version bump in this change (FRI-622 owns protocol updates).

End your review with exactly one of these two lines (no quotes, no trailing content):
VERDICT: APPROVED
VERDICT: REVISE

PLAN:
---
=== proposal.md ===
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

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nergal-mcp-server`: the tool registry gains a requirement that every tool declares MCP annotations, with the classification above.

## Impact

- Code: `src-tauri/src/mcp/mod.rs` (`tool_definitions`). The shim (`src-tauri/src/mcp/shim.rs`) reuses that list and needs no change.
- Agents: Codex runs Nergal tools without approval in its default `auto` tool-approval mode. Claude Code and other MCP clients receive the same hints.
- No config migration, no schema change, no new dependency.
- FRI-622 (parked, unmerged) also edits `tool_definitions`; its branch must rebase over this change.

=== design.md ===
## Context

Codex 0.171.0 decides MCP approval in `requires_mcp_tool_approval_for_mode` (`codex-rs/core/src/mcp_tool_call.rs:2870`, tag `rust-v0.171.0`). In its default `auto` tool-approval mode the rule is `requires_mcp_tool_approval` (`mcp_tool_call.rs:2855`): `readOnlyHint: true` never needs approval; otherwise approval is needed when `destructiveHint` or `openWorldHint` is absent or `true`. Codex reads `annotations` from the server's `tools/list` entry (`mcp_tool_call.rs:2238`, `tool_info.tool.annotations`). Nergal's tools carry no annotations, so every call needs approval, and the "Accept edits" preset (`--ask-for-approval never`, `src-tauri/src/agents/codex/adapter.rs:183`) turns that into a rejection.

Nergal advertises MCP protocol `2024-11-05` (`src-tauri/src/mcp/mod.rs:36`). Tool annotations entered the MCP spec in `2025-03-26`. Codex deserializes the `Tool` struct with optional `annotations` regardless of the negotiated version, so the hints work without a protocol bump.

## Goals / Non-Goals

**Goals:** Codex runs every Nergal tool without approval in its default mode, under every Nergal preset. Every MCP client gets truthful hints.

**Non-Goals:** No protocol version bump (FRI-622 owns MCP protocol updates). No change to the user's `~/.codex/config.toml`. No change to tool behavior.

## Decisions

### D1. Declare annotations in the registry, not an approval override in the Codex config

Each entry of `tool_definitions()` gets an `annotations` object. The registry is the single source for both the daemon and the degraded shim (`src-tauri/src/mcp/shim.rs:161`), so one edit covers both paths.

- Alternative: register `default_tools_approval_mode = "approve"` under `[mcp_servers.nergal]` in the Codex config, as Codex does for its own message-board MCP. Rejected: it imposes a policy on the user's file, it silences approval even for a future destructive tool, and it fixes only Codex.
- Alternative: launch the "Accept edits" preset with `--ask-for-approval on-request`. Rejected: it changes what the preset means for shell commands, and the default preset would still prompt on every Nergal call.

### D2. Classification by real effect

- Read tools: `readOnlyHint: true`. `destructiveHint` is omitted, because the MCP spec defines it only for non-read-only tools.
- `read_messages` is take-on-read: it marks the returned messages as delivered (`src-tauri/src/mcp/messaging.rs:339`). It changes state, so it declares `readOnlyHint: false`, `destructiveHint: false`, `openWorldHint: false`. Codex still runs it without approval.
- `send_to_session`, `create_worktree_session`, `request_session_resume`, `cancel_worktree_request` change local Nergal state and never delete user data: `readOnlyHint: false`, `destructiveHint: false`, `openWorldHint: false`. The worktree and resume tools only queue a request behind the human gate.
- `openWorldHint: true` on `get_pr_status` (reads GitHub through `gh`) and `get_session` (can spawn a headless agent call to regenerate a stale summary, `src-tauri/src/mcp/directory.rs:173` and `src-tauri/src/mcp/summary/runner.rs:130`). Both stay `readOnlyHint: true`: the summary is a cache of data Nergal already holds, and the PR read changes nothing. `list_tracker_tasks` and `get_tracker_task` are mirror-only, so `openWorldHint: false`.
- Alternative for `get_session`: `readOnlyHint: false` with `openWorldHint: true`. Rejected: Codex would require approval and the Accept-edits preset would reject the main drill-in tool again.

### D3. A test pins the full table

A unit test asserts the exact annotations of all 15 tools and fails when a tool has none. A new tool cannot ship unclassified.

## Risks / Trade-offs

- [Hints are advisory; a client may ignore them] → Codex and Claude Code read them; other clients lose nothing.
- [`get_session` declared read-only although it can start a model call] → `openWorldHint: true` states the outside call; the call is bounded by the existing generation semaphore and debounce.
- [FRI-622 edits the same function] → its branch rebases over this change; the annotation test will flag any tool it adds without annotations.

=== implementation.md ===
# Implementation Plan: mcp-tool-annotations

> Grounded in current codebase, symbols verified 2026-11-30 on main `b3a6f3f`. Codex behavior verified against `openai/codex` tag `rust-v0.171.0`.

## Verified codebase facts (do not re-assume)

- `tool_definitions()` at `src-tauri/src/mcp/mod.rs:236` returns the 15 tool entries as `serde_json::Value` built with `json!` (entries span `mod.rs:238-397`). Each entry has `name`, `description`, `inputSchema`; none has `annotations`.
- The daemon answers `tools/list` with exactly that list: `mod.rs:414`.
- The degraded shim answers `tools/list` with the same function: `src-tauri/src/mcp/shim.rs:161`. `degraded_response` (`shim.rs:155`) and `Origin` (`shim.rs:134`) are private to `shim`, so a shim test must live in a child module of `shim`.
- Existing name-order test: `tools_list_returns_directory_and_messaging_tools` at `mod.rs:863`. Existing shim parity test compares names only: `degraded_tools_list_matches_registry` at `shim.rs:225`.
- `src-tauri/src/mcp/worktree_sessions.rs:1120` also enumerates `tool_definitions()` names; unaffected by an added field.
- Test files attach with `#[cfg(test)] #[path = "<file>.rs"] mod <name>;` (`mod.rs:820-826`).
- `read_messages` marks returned messages delivered: `src-tauri/src/mcp/messaging.rs:339` (doc comment "take-on-read" in the tool description, `mod.rs:278`).
- `get_session` may call `crate::mcp::summary::runner::maybe_spawn` (`src-tauri/src/mcp/directory.rs:206`), which runs the default agent's headless print command (`src-tauri/src/mcp/summary/runner.rs:130-131`).
- Codex: `requires_mcp_tool_approval` (`codex-rs/core/src/mcp_tool_call.rs:2855-2868`) and `requires_mcp_tool_approval_for_mode` (`:2870-2882`). Annotations come from `tool_info.tool.annotations` (`:2238`).
- "Accept edits" maps to `--ask-for-approval never --sandbox workspace-write`: `src-tauri/src/agents/codex/adapter.rs:182-188`.

## Execution order

1. Red (test-writer): `src-tauri/src/mcp/annotations_tests.rs` attached from `mod.rs`, and `src-tauri/src/mcp/shim_annotations_tests.rs` attached from `shim.rs` as a child of `shim`.
2. Green (Builder): add an `"annotations"` object to each of the 15 entries in `tool_definitions()`, per the spec table.
3. Gates: clippy, tests, rustfmt on touched files, tsc unaffected.

## Plan

- `src-tauri/src/mcp/mod.rs`, `tool_definitions()`: add `"annotations": { ... }` after `inputSchema` in each entry. Read tools: `{"readOnlyHint": true, "openWorldHint": <bool>}`. State-changing tools: `{"readOnlyHint": false, "destructiveHint": false, "openWorldHint": false}`.
- No other production file changes.

## Per-phase risk

- [A typo in a hint key (`readonlyHint`) silently does nothing in Codex] → the Red test asserts exact camelCase keys and values per tool.
- [The shim drifts from the daemon] → the shim test compares whole entries, not only names.
- [Description text drift] → descriptions stay untouched; the diff adds only `annotations`.

## Verification

- `cd src-tauri && cargo clippy -- -D warnings && cargo test && cd .. && npx tsc --noEmit`
- `rustfmt --edition 2024 --config skip_children=true <touched files>` (never bare `cargo fmt`).
- Manual walk: a Codex session launched by Nergal with "Accept edits" calls `whoami`, `send_to_session` and `read_messages` without an approval error.

=== tasks.md ===
## 1. Tool annotations

- [ ] 1.1 Test (Red): in a new `src-tauri/src/mcp/annotations_tests.rs` (attached from `mod.rs` with `#[cfg(test)] #[path]`), assert that every entry of `tool_definitions()` has an `annotations` object whose `readOnlyHint`, `destructiveHint` and `openWorldHint` match the spec table for all 15 tools, that `destructiveHint` is absent on read-only tools, and that every registry name appears in exactly one row (spec scenarios "tools/list carries the annotations" and "no tool is left unclassified").
- [ ] 1.2 Test (Red): in a new `src-tauri/src/mcp/shim_annotations_tests.rs` (attached from `shim.rs` as a child module of `shim`), assert that the degraded `tools/list` returns entries equal to `tool_definitions()` as whole JSON values, `annotations` included (spec scenario "the degraded shim returns the same annotations").
- [ ] 1.3 Add the `annotations` object to each of the 15 entries of `tool_definitions()` in `src-tauri/src/mcp/mod.rs`, per the spec table. Change nothing else in the entries.

## 2. Verification

- [ ] 2.1 `cd src-tauri && cargo clippy -- -D warnings && cargo test`, then `npx tsc --noEmit`, all green.
- [ ] 2.2 `rustfmt --edition 2024 --config skip_children=true --check` on every touched `.rs` file passes.
- [ ] 2.3 Manual walk: a Codex session launched by Nergal with the "Accept edits" preset calls `whoami`, then answers a message from another session with `send_to_session` and reads with `read_messages`, with no `MCP tool call requires approval` error (spec scenario "Codex runs a state-changing tool without an approval prompt").
- [ ] 2.4 Manual walk: a Codex session with the default preset calls `list_sessions` and `get_session` without an approval prompt.

=== specs/nergal-mcp-server/spec.md ===
## ADDED Requirements

### Requirement: Every MCP tool declares its annotations

Every tool in the Nergal MCP registry SHALL carry an MCP `annotations` object in its `tools/list` entry. The object SHALL state `readOnlyHint` and `openWorldHint` as booleans. A tool with `readOnlyHint: false` SHALL also state `destructiveHint: false`, because no Nergal tool deletes or overwrites user data. The classification SHALL be:

| Tool | readOnlyHint | destructiveHint | openWorldHint |
|---|---|---|---|
| `whoami`, `list_sessions`, `search_sessions`, `list_threads`, `get_worktree_request_status`, `list_tracker_tasks`, `get_tracker_task`, `get_git_status` | true | absent | false |
| `get_session`, `get_pr_status` | true | absent | true |
| `send_to_session`, `read_messages`, `create_worktree_session`, `request_session_resume`, `cancel_worktree_request` | false | false | false |

A new tool added to the registry SHALL declare its annotations in the same change that adds it.

#### Scenario: tools/list carries the annotations

- **WHEN** a client sends `tools/list` to the daemon
- **THEN** each of the 15 tools in the response has an `annotations` object whose `readOnlyHint`, `destructiveHint` and `openWorldHint` values match the table above, and `destructiveHint` is absent on every tool with `readOnlyHint: true`

#### Scenario: the degraded shim returns the same annotations

- **WHEN** the stdio shim answers `tools/list` while the daemon is unreachable
- **THEN** every tool entry, `annotations` included, equals the daemon's `tools/list` entry for the same tool

#### Scenario: no tool is left unclassified

- **WHEN** the registry is enumerated
- **THEN** every tool name appears in exactly one row of the table above, and no tool entry lacks `annotations`

#### Scenario: Codex runs a state-changing tool without an approval prompt

- **WHEN** a Codex 0.171 session launched with the "Accept edits" preset (`--ask-for-approval never`) and the default tool-approval mode calls `send_to_session` and then `read_messages`
- **THEN** both calls run and return their normal result, and Codex reports no `MCP tool call requires approval` error

---
