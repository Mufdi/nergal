Linear: FRI-635

## Why

A message to an inactive Codex session never arrives. Nergal does not store the Codex thread id, so a revive runs `codex resume --last` and can open the wrong conversation. On top of that, `codex resume` takes no launch prompt, so the relayed message is dropped silently. Claude Code sessions do not have either problem.

## What Changes

- Nergal stores the Codex thread id of each session in `agent_internal_session_id`. It reads the id from the `session_meta` record of the session's rollout, which the rollout tail already resolves. The spec already asks for this; only Claude Code writes the column today.
- The rollout tail keeps looking for the rollout while the session lives. Codex creates the rollout file with the first turn, so the current 20 s window misses it.
- A resumed session's tail finds its rollout by the stored thread id, not by the working directory.
- A revive of a Codex session triggered by an agent (`request_session_resume`) runs `codex resume <thread-id>`. Without a stored thread id the revive is refused: Nergal never falls back to `codex resume --last` for it.
- `send_to_session` to an inactive Codex session without a stored thread id says that the session cannot be revived, and why.
- On approval, the relayed message for a Codex session becomes a normal pending cross-session message from the requesting session. The normal wake delivers it after the revived session completes its first turn. Nothing is pasted before that turn, and nothing rides the launch command.
- A manual reopen of a Codex session uses the stored thread id too; without one it keeps today's `codex resume --last`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `codex-adapter`: "Session resume via UUID from rollout filename" is removed. New requirements store the thread id from the rollout `session_meta`, select the rollout by launch kind with no time limit, and resume with the stored id.
- `agent-spawned-worktrees`: "request_session_resume revives an existing inactive session through the same gate" delivers a Codex message as a pending cross-session message; new requirements refuse a Codex revive without a stored thread id, and one with a message while cross-session messaging is off.
- `cross-session-messaging`: a new requirement for `send_to_session` to an inactive Codex session without a stored thread id.
- `session-directory`: a closed Codex session stays listed for the history window; its marker is written from the Codex turn end with the bound rollout, and no summary is generated for it.

## Impact

- Code: `src-tauri/src/platform_proc.rs` (open files of a process, Linux-only with a stub), `src-tauri/src/agents/state.rs`, `src-tauri/src/db/cross_session.rs`, `src-tauri/src/mcp/delivery.rs`, `src-tauri/src/agents/codex/rollout_resolver.rs`, `src-tauri/src/agents/codex/rollout_tail.rs`, `src-tauri/src/agents/codex/adapter.rs`, `src-tauri/src/agents/mod.rs`, `src-tauri/src/hooks/events.rs`, `src-tauri/src/hooks/server.rs`, `src-tauri/src/db/sessions.rs`, `src-tauri/src/mcp/messaging.rs`, `src-tauri/src/mcp/worktree_sessions.rs`, `src-tauri/src/mcp/mod.rs` (tool descriptions), `src/stores/worktreeGate.ts` (approval toast).
- Data: no schema change. The existing `sessions.agent_internal_session_id` column holds the Codex thread id.
- Agents: Claude Code, Pi and OpenCode keep their resume paths. Codex sessions created before this change get a thread id after their next completed turn.
- Cross-platform: the check that a rollout is open in the session's process tree reads `/proc` and is `cfg(target_os = "linux")` with a stub; macOS and Windows keep the timestamp rule.
- Rollback: revert the commits. A stored Codex thread id is harmless to older builds, which already resolve `continue` to the stored id.
