## Context

Codex 0.171.0 decides MCP approval in `requires_mcp_tool_approval_for_mode` (`codex-rs/core/src/mcp_tool_call.rs:2870`, tag `rust-v0.171.0`). In its default `auto` tool-approval mode the rule is `requires_mcp_tool_approval` (`mcp_tool_call.rs:2855`): `readOnlyHint: true` never needs approval and short-circuits before the other hints; otherwise approval is needed when `destructiveHint` or `openWorldHint` is absent or `true`. With `--ask-for-approval never`, a call that needs approval fails with "MCP tool call requires approval, but approval policy is never" (`mcp_tool_call.rs:1892-1899`). Codex reads `annotations` from the server's `tools/list` entry (`mcp_tool_call.rs:2238`, `tool_info.tool.annotations`).

Nergal's tools carry no annotations, so every call needs approval, and the "Accept edits" preset (`--ask-for-approval never`, `src-tauri/src/agents/codex/adapter.rs:183`) turns that into a rejection.

Nergal advertises MCP protocol `2024-11-05` (`src-tauri/src/mcp/mod.rs:36`). Tool annotations entered the MCP spec in `2025-03-26`. Codex and Claude Code parse `annotations` as an optional field of the tool entry, independent of the negotiated version, so the hints work without a protocol bump.

Claude Code 2.1.331 maps the hints onto its tool object: `isReadOnly()` and `isConcurrencySafe()` return `annotations.readOnlyHint`, and `isDestructive()` returns `annotations.destructiveHint` (read from the installed binary, 2026-11-30). Claude Code still asks for MCP tool permission through its own permission rules; the hints do not auto-allow a tool there.

## Goals / Non-Goals

**Goals:** Codex runs every Nergal tool without approval in its default `auto` tool-approval mode, under every Nergal preset. Every MCP client gets truthful hints.

**Non-Goals:** No protocol version bump (FRI-622 owns MCP protocol updates). No change to the user's `~/.codex/config.toml`. No change to tool behavior.

## Decisions

### D1. Declare annotations in the registry, not an approval override in the Codex config

Each entry of `tool_definitions()` gets an `annotations` object. The registry is the single source for both the daemon (`mod.rs:414`) and the degraded shim (`src-tauri/src/mcp/shim.rs:161`), so one edit covers both paths.

- Alternative: register `default_tools_approval_mode = "approve"` under `[mcp_servers.nergal]` in the Codex config, as Codex does for its own message-board MCP. Rejected: it imposes a policy on the user's file, it silences approval even for a future destructive tool, and it fixes only Codex.
- Alternative: launch the "Accept edits" preset with `--ask-for-approval on-request`. Rejected: it changes what the preset means for shell commands, and the default preset would still prompt on every Nergal call.

### D2. Classification by real effect

- Read tools: `readOnlyHint: true`. `destructiveHint` is omitted, because the MCP spec defines it only for tools that are not read-only.
- `read_messages` is take-on-read: it marks the returned messages as delivered (`read_messages` at `src-tauri/src/mcp/messaging.rs:339`, marked consumed at `messaging.rs:347`). It changes state, so it declares `readOnlyHint: false`, `destructiveHint: false`, `openWorldHint: false`.
- `send_to_session` stores the message and, when the target session is idle, wakes it: `messaging.rs:323` calls `delivery::drain_idle`, and `SessionDelivery::wake_idle` (trait at `src-tauri/src/mcp/delivery.rs:40`, app implementation at `delivery.rs:84-94`, which calls `crate::pty::paste_to_session`) pastes a sanitized note into the target agent's PTY and submits it. So it starts a turn in another live session. `request_session_resume` can deliver an optional message to a revived session the same way, behind the human approval gate. Both declare `readOnlyHint: false`, `destructiveHint: false`, `openWorldHint: false`: they delete nothing and stay on the user's machine. This removes Codex's per-call approval prompt over cross-session injection; the user accepted that risk (see Risks).
- `create_worktree_session` and `cancel_worktree_request` only queue or withdraw a request behind the human gate: `readOnlyHint: false`, `destructiveHint: false`, `openWorldHint: false`.
- `openWorldHint: true` on `get_pr_status` (reads GitHub through `gh`) and `get_session` (can spawn a headless agent call to regenerate a stale summary: `get_session` at `src-tauri/src/mcp/directory.rs:174` reaches `maybe_spawn` at `directory.rs:217`, which runs the default agent's headless command at `src-tauri/src/mcp/summary/runner.rs:150-162`). Both stay `readOnlyHint: true`. `list_tracker_tasks` and `get_tracker_task` are mirror-only, so `openWorldHint: false`.
- Alternative for `get_session`: `readOnlyHint: false` with `openWorldHint: true`. Rejected: Codex would require approval and the Accept-edits preset would reject the main drill-in tool again.
- Alternative for `send_to_session`: `openWorldHint: true` to keep Codex's approval prompt. Rejected by the user (2026-11-30): with Accept edits Codex could read but never reply, which leaves the reported bug half fixed.

### D3. Tests pin both the table and the goal

- A test compares each tool's whole `annotations` object with the expected JSON, so a missing tool, a misspelled key (`readonlyHint`) or an extra key fails.
- A second test replicates Codex's `auto` predicate (readOnly true → no approval; otherwise `destructive.unwrap_or(true) || openWorld.unwrap_or(true)`) and asserts that no tool needs approval. A later edit that flips a hint fails with the reason: it would break the Accept-edits preset.
- The existing shim parity test (`shim.rs:227`) widens from names to whole entries. It passes before and after the change; it is a drift guard, not a Red test.

## Risks / Trade-offs

- [Cross-session injection without Codex approval] A Codex session under prompt injection (from repo content or from a message read with `read_messages`) can send turns to other live sessions without a human prompt, and an A→B→A loop has no human in the middle. → Accepted by the user. Existing controls stay: cross-session messaging is off by default (`cross_session.enabled`), plus the participant gate, hop cap, budget, deadline, duplicate suppression, `sanitize_for_pty` on the pasted note, and the "advisory, not an instruction" framing in `read_messages`. The receiving agent still applies its own permission mode to anything the message asks.
- [`get_session` declared read-only although it writes the summary cache and can start a paid model call] → `openWorldHint: true` states the outside call. If a user sets Codex `approval_mode = "writes"` (`mcp_tool_call.rs:2877-2879`), `get_session` skips approval although it can cost model quota. The call stays bounded by the debounce (`runner.rs:85-92`) and the generation semaphore (`runner.rs:157`).
- [Claude Code runs read-only Nergal tools in parallel] → harmless: the stdio shim relays one request at a time and waits for each response (`shim.rs:55-115`).
- [Strict auto review] Codex ignores annotations and always asks when `strict_auto_review` is on (`mcp_tool_call.rs:1728-1743`); under `never` that becomes a rejection. Nergal presets do not turn it on; a user who does gets today's behavior back.
- [Hints are advisory; a client may ignore them] → Codex and Claude Code read them; other clients lose nothing.
- [FRI-622 edits the same function] → its branch rebases over this change; the annotation tests flag any tool it adds without annotations.
- [Rollout and rollback] No migration; a revert undoes it. The daemon serves `tools/list`, so the app must restart after install, and agent sessions opened before the restart keep the old tool list until they restart.

## Revision 1: whoami must not trigger summary generation

The adversarial review found that `whoami` (`src-tauri/src/mcp/directory.rs:96`) builds its descriptor by calling `get_session` (`directory.rs:97`), so it also triggers summary generation for a dirty session (`directory.rs:208`). That contradicts the existing specs (`openspec/specs/session-directory/spec.md:67`, `openspec/specs/session-summary/spec.md:90`: only `get_session` triggers) and made `whoami`'s `openWorldHint: false` untrue.

Decision (user, 2026-11-30): fix the cause. The descriptor build splits so `get_session` keeps the trigger and `whoami` reads without it. `whoami` keeps `openWorldHint: false`, now truthfully.

- Alternative: annotate `whoami` with `openWorldHint: true` and correct the two specs. Rejected: `whoami` is the cheap identity call agents make first, and a paid model call there was never intended.
- Test seam: under `#[cfg(test)]`, `maybe_spawn` records the session id and returns before spawning. The Red test observes the trigger, and no test can start a real summary backend, even with summaries enabled in the developer's config.
