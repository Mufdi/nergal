Linear: FRI-632

## Why

Cross-session messaging does not work with Codex sessions. Since 0.17x, every Codex TUI attaches to one shared `codex app-server` daemon. That daemon spawns Nergal's MCP server and runs Nergal's hooks with the environment of the session that started it. So every Codex session identifies to Nergal as that first session. Messages go to the wrong queue, replies carry the wrong sender, and the `Stop` hook never marks a Codex session idle, so queued messages never wake it. Nergal accepts the wrong identity silently, because identity is a cooperative environment hint.

## What Changes

- Nergal launches Codex with `--no-daemon`, on a fresh launch and on every resume form. Each Codex session gets its own process tree, so its MCP server and hooks inherit its own `NERGAL_SESSION_ID`.
- Identity becomes fail-closed on Linux. The MCP daemon derives the caller's session from its real process: it walks the connecting peer's ancestors up to the PTY shell of a live Nergal session. The env hint stops deciding identity there; when present it must agree. A caller outside every Nergal PTY is unidentified, with a hint to relaunch, instead of bound to another session.
- The hook server binds each event to the sending process's session, as the MCP daemon does, and rejects a mismatch for a live session before processing. The hook CLI waits for a short ack so its process is alive during the check.
- Nergal reads whether Codex trusts and enables Nergal's hooks and shows a notice when they need attention. Codex 0.17x drops untrusted hooks silently, which also silences `Stop`.
- A wake is never pasted into a session that has not completed a turn (user invariant), nor into a shell or a terminal not in raw mode. A fresh session's messages wait and are delivered when its first turn ends; a readiness poll keeps checking so a delivered message is not stranded.
- The relayed-message wording says plainly that the agent may answer with `send_to_session`, while it still marks the content as not an instruction from the user.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `codex-adapter`: launch flags add `--no-daemon`; detection and setup report the trust status of Nergal's hooks, and the session UI shows it.
- `nergal-mcp-server`: "Cooperative identity from the env hint" becomes identity checked against the peer's process tree, failing closed.
- `session-continuity`: on Linux, a hook event is bound to the sending process's session; a mismatch for a live session is rejected before processing.
- `cross-session-messaging`: no wake before a session's first completed turn; a wake pastes only into a ready agent; the relayed-context label states that a reply is allowed.

## Impact

- Code: `src-tauri/src/agents/codex/adapter.rs`, `src-tauri/src/agents/codex/setup.rs`, `src-tauri/src/mcp/mod.rs`, `src-tauri/src/platform/mod.rs` (peer pid), `src-tauri/src/agents/state.rs`, `src-tauri/src/platform_proc.rs`, `src-tauri/src/hooks/server.rs`, `src-tauri/src/pty.rs`, `src-tauri/src/hooks/events.rs`, `src-tauri/src/mcp/messaging.rs`, `src-tauri/src/mcp/delivery.rs`, and the Codex session UI for the hook-trust notice.
- Agents: each Codex session runs its own core instead of sharing the daemon, with some extra memory per session. Claude Code sessions are unaffected, because they already run one process per PTY.
- Cross-platform: process-tree checks are Linux-only (`/proc`), behind `cfg(target_os = "linux")`. macOS and Windows are frozen; they keep today's cooperative env-hint identity through a gated stub, so nothing regresses there.
- Rollout: the app must restart, and running Codex sessions must restart to drop the daemon. No schema change, no config migration.
