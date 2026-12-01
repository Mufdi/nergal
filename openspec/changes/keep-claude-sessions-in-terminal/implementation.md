# Implementation Plan: keep-claude-sessions-in-terminal

> Grounded in current codebase, symbols verified 2026-12-01 on main 1dcd0a4b.

## Verified codebase facts (do not re-assume)

- `ClaudeCodeAdapter::spawn` builds `env` with `NERGAL_SESSION_ID` and `CLAUDE_CODE_ENABLE_TODO_TOOLS = "1"` (`src-tauri/src/agents/claude_code/adapter.rs:243-247`). Its binary comes from `which::which("claude")` (`adapter.rs:183-185`). A test checks the todo env only when `claude` is on PATH (`adapter.rs:425-441`).
- `SpawnSpec.env` is read nowhere in the PTY layer: a search for `spec.env` finds only adapter tests (`adapter.rs:416,435`).
- `start_claude_session` order: `reserve_session_pty` (`pty.rs:1574`), `LaunchRollback::new` (`pty.rs:1579`), `spawn_pty(..., agent_session = true, ...)` (`pty.rs:1584-1596`), reservation check (`pty.rs:1598-1610`), ready wait + 200 ms (`pty.rs:1613-1616`), agent id resolution (`pty.rs:1626-1650`), resume resolution (`pty.rs:1651-1688`), pending prompt removal + `rollback.set_prompt` (`pty.rs:1692-1697`), injected context (`pty.rs:1702-1705`), launch options (`pty.rs:1708-1712`), `adapter.spawn` (`pty.rs:1713-1721`), `prepare_launch` (`pty.rs:1750-1759`), `send_launch` under the session locks (`pty.rs:1764-1781`).
- `spawn_pty` builds the shell `CommandBuilder` and calls `apply_pty_env(cmd, KittySwitches::from_env(), agent_session.then_some(session_id))` (`pty.rs:1219-1258`). `apply_pty_env` is covered by `src-tauri/src/pty_env_tests.rs`. The quake shell path calls `spawn_pty` with `agent_session = false` (`pty.rs:2021`).
- Config bool pattern: `#[serde(default = "default_true")]` (`src-tauri/src/config.rs:6`, used at `config.rs:239-240`), plus the field in `Default` (`config.rs:429-451`).
- Frontend config: `Config` type (`src/lib/types.ts:51` area), defaults in `src/stores/config.ts:21` area, `BooleanConfigKey` (`src/components/settings/SettingsPanel.tsx:1363`), `handleToggleChange` (`SettingsPanel.tsx:3297`), Agents section (`SettingsPanel.tsx:3500-3518`), toggle row markup (`SettingsPanel.tsx:2079-2091`). Settings search keywords for agents (`SettingsPanel.tsx:2160`).
- `agent-adapter` spec requires the child process env to include all `SpawnSpec.env` entries (`openspec/specs/agent-adapter/spec.md:181-189`).

## Execution order

1. `config.rs`: add `claude_keep_sessions_in_terminal: bool` with `#[serde(default = "default_true")]` and `true` in `Default`.
2. `src-tauri/src/agents/mod.rs`: add `fn launch_env(&self, session_id: &str) -> HashMap<String, String>` to `AgentAdapter` (next to `spawn` at `mod.rs:672`) with a default returning only `NERGAL_SESSION_ID`. Make every adapter's `spawn()` take its env from `self.launch_env(ctx.session_id)` (Claude Code `claude_code/adapter.rs:243-247`, Codex `codex/adapter.rs:~416`, OpenCode `opencode/adapter.rs:~231`, Pi `pi/adapter.rs:~176`). `launch_env` must have no side effects.
3. `claude_code/adapter.rs`: `pub(crate) fn cc_launch_env(session_id: &str, keep_in_terminal: bool) -> HashMap<String, String>` (pure, tested); the Claude Code `launch_env` override calls it with `Config::load().claude_keep_sessions_in_terminal`.
4. `pty.rs`: `spawn_pty` gets a required `agent_env: &HashMap<String, String>` argument (not `Option`), applied after `apply_pty_env` only when `agent_session` is true, through a small pure helper next to `apply_pty_env` (testable on a `CommandBuilder` like `pty_env_tests.rs`). In `start_claude_session`, move only the agent id resolution (`pty.rs:1626-1650`, cache then DB, no side effects) above `spawn_pty`, look up the adapter, and pass `&adapter.launch_env(&session_id)`. Everything else, including `adapter.spawn()`, stays where it is. The quake path (`pty.rs:2021`) passes an empty map.
5. Frontend: add the field to `Config` and defaults, add a `Switch` row in the Agents section under "Default Agent", add `background agents view` terms to the agents search keywords.

## Plan

- Switch copy (English): label "Keep Claude Code sessions in their tab"; hint "Turns off Claude Code's agents view (left arrow on an empty prompt, /background, --bg), which moves a session out of Nergal. Applies to sessions Nergal starts or resumes after the change."
- Keep `NERGAL_SESSION_ID` in both places (shell and adapter env); setting the same value twice is harmless.

## Per-phase risk

- [Agent id resolution moved before the shell] → it reads only the agents cache and the session row; `adapter.spawn()` and its side effects (Codex `record_launch`, context file, OpenCode ports) stay after the shell. Run `pty_launch_prompt_tests.rs`, Codex `adapter_launch_tests.rs` and `rollout_tail_resolve_tests.rs`.
- [Silent missing wire] → required `&HashMap` argument; a test asserts `spawn().env == launch_env()` per adapter. The wiring in `start_claude_session` itself is covered by the walk (4.2).
- [Frontend config stale] → the field is a plain user setting saved through `save_config` like `panel_glow`; no backend-owned key list change.

## Verification

- `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test`; `npx tsc --noEmit`; `pnpm test`.
- Walk: in a new Claude Code session, the left arrow on an empty prompt does not open the agents view; with the switch off and a new session, it does.

## Anchors after implementation

- `AgentAdapter::launch_env` default: `src-tauri/src/agents/mod.rs:674`.
- `cc_launch_env` and the Claude Code `launch_env` override: `src-tauri/src/agents/claude_code/adapter.rs:105,125`; each adapter's `spawn()` takes its env from `self.launch_env(ctx.session_id)` (`claude_code/adapter.rs:265`, `codex/adapter.rs:415`, `opencode/adapter.rs:229`, `pi/adapter.rs:174`).
- Config field: `src-tauri/src/config.rs:253` (default `config.rs:455`).
- `apply_agent_env` and the required `agent_env` argument of `spawn_pty`: `src-tauri/src/pty.rs:1213,1234-1245`, applied at `pty.rs:1275`.
