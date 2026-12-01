## 1. Claude Code launch env

- [x] 1.1 Test (Red): cc-adapter scenarios "Default config keeps the session in its tab" and "Turning the setting off restores Claude Code's behavior" against `cc_launch_env`, plus a config test that a JSON without `claude_keep_sessions_in_terminal` deserializes it as true
- [x] 1.2 Add `claude_keep_sessions_in_terminal` to `Config` (`src-tauri/src/config.rs`), default true
- [x] 1.3 Add `cc_launch_env` in `src-tauri/src/agents/claude_code/adapter.rs`; the Claude Code `launch_env` override calls it, and `spawn()` takes its env from `self.launch_env()`

## 2. Adapter env reaches the agent shell

- [x] 2.1 Test (Red): agent-adapter scenarios "The agent shell receives the launch env" and "Auxiliary shells get no agent env" against the env-application helper in `src-tauri/src/pty.rs` (a `CommandBuilder` built for an agent session carries every adapter env entry; one built for an auxiliary shell carries none), and "spawn and launch_env agree" for the Codex, OpenCode and Pi adapters (the Claude Code contract is covered by the `cc_launch_env` tests of 1.1)
- [x] 2.2 Add `AgentAdapter::launch_env` (default `NERGAL_SESSION_ID`) and make every adapter's `spawn()` build its env from it
- [x] 2.3 Give `spawn_pty` a required adapter env argument, apply it to agent shells only, and pass `adapter.launch_env(session_id)` from `start_claude_session` after moving only the agent id resolution above `spawn_pty`

## 3. Settings switch

- [x] 3.1 Add the field to `src/lib/types.ts` and `src/stores/config.ts`, and the switch with its hint in the Agents section of `src/components/settings/SettingsPanel.tsx`

## 4. Verification

- [x] 4.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test`; `npx tsc --noEmit`; `pnpm test`; rustfmt with `--edition 2024 --config skip_children=true` on the touched files
- [ ] 4.2 Walk: with the switch on (default), the left arrow on an empty prompt of a new Claude Code session does not open the agents view, and the Tasks panel fills when the agent uses its todo tools
- [ ] 4.3 Walk: with the switch off, a new Claude Code session opens the agents view with the left arrow again
