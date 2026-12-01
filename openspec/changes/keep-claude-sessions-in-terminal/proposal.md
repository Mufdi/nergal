Linear: FRI-625

## Why

Claude Code can move a session out of its terminal: the left arrow on an empty prompt, `/background` and `--bg` hand the session to Claude Code's own background service. The Nergal tab then keeps only the agents view or the shell, while the session runs in a process Nergal does not own. Its hooks are rejected (they no longer descend from the tab's shell), so the tab loses its state, cost and plan review. Claude Code 2.1.333 has a documented off switch: `CLAUDE_CODE_DISABLE_AGENT_VIEW=1` disables `claude agents`, `--bg`, `/background` and the on-demand daemon.

While planning this we found that the environment an adapter declares for its agent (`SpawnSpec.env`) never reaches the agent. The PTY shell is created before the adapter builds its launch, and the launch line only types `cd` and the binary with its arguments. So `CLAUDE_CODE_ENABLE_TODO_TOOLS=1` (added on 2026-10-04 so the Tasks panel works on newer models) has had no effect. The `agent-adapter` spec already requires the agent to receive every `SpawnSpec.env` entry.

## What Changes

- New setting "Keep Claude Code sessions in their tab", on by default. When on, the Claude Code adapter adds `CLAUDE_CODE_DISABLE_AGENT_VIEW=1` to its launch environment. When off, it adds nothing and Claude Code keeps its normal behavior.
- Each adapter exposes its launch environment through a side-effect-free `launch_env(session_id)`, and `spawn()` builds `SpawnSpec.env` from it. The PTY layer applies it to the session shell when it creates the shell, so the agent inherits it. This fixes the todo-tools variable too. The launch order and every side effect of `spawn()` stay where they are.
- The setting appears in Settings › Agents and applies to sessions Nergal starts or resumes after the change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `cc-adapter`: adds the agent-view switch to the Claude Code launch environment, driven by the new setting.
- `agent-adapter`: the requirement "SpawnSpec injects NERGAL_SESSION_ID via the adapter, not the PTY layer" gains the `launch_env` method and scenarios for the agent shell and auxiliary shells. The code is fixed to meet its existing scenario "PTY spawn uses adapter env".

## Impact

- `src-tauri/src/agents/mod.rs`: `AgentAdapter::launch_env(session_id)`, default `{NERGAL_SESSION_ID}`; every adapter's `spawn()` builds its env from it.
- `src-tauri/src/pty.rs`: `start_claude_session` resolves the agent id before `spawn_pty` and passes `adapter.launch_env(session_id)`; `spawn_pty` takes the env as a required argument and applies it to agent shells only.
- `src-tauri/src/agents/claude_code/adapter.rs`: launch environment built by a pure helper that reads the setting.
- `src-tauri/src/config.rs`: new boolean field, default on, missing key reads as on.
- Frontend: `src/lib/types.ts`, `src/stores/config.ts`, `src/components/settings/SettingsPanel.tsx` (one switch in the Agents section).
- Codex, OpenCode and Pi get their declared environment for the first time; today it only holds `NERGAL_SESSION_ID`, which the shell already has.
