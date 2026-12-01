## MODIFIED Requirements

### Requirement: SpawnSpec injects NERGAL_SESSION_ID via the adapter, not the PTY layer

The `pty.rs` module SHALL NOT hardcode any agent-specific env vars, except Nergal's own `NERGAL_SESSION_ID` and the terminal image switch `CLAUDE_CODE_FORCE_TERMINAL_IMAGES`, which describe the terminal rather than the agent. The `SpawnSpec.env` returned by the adapter SHALL include `NERGAL_SESSION_ID` and any other adapter-specific env (e.g., a config path override). Each adapter SHALL expose its launch env through a side-effect-free `launch_env(session_id)` method, and its `spawn()` SHALL build `SpawnSpec.env` from that same method. The PTY layer SHALL apply `launch_env` to the agent session's shell when it creates the shell, so the agent process inherits it. Auxiliary shells (quake) SHALL NOT receive any adapter launch env.

#### Scenario: PTY spawn uses adapter env

- **WHEN** `pty.rs::start_claude_session` launches agent session `session_id`
- **THEN** the resulting child process env SHALL include all entries in `SpawnSpec.env`
- **AND** SHALL NOT add any `claude`-specific or `~/.claude/`-specific values from outside the adapter, other than the two exceptions above

#### Scenario: The agent shell receives the launch env

- **GIVEN** an adapter whose `launch_env("s1")` contains `CLAUDE_CODE_DISABLE_AGENT_VIEW = "1"`
- **WHEN** Nergal creates the PTY shell of agent session `s1`
- **THEN** the shell's environment SHALL contain `CLAUDE_CODE_DISABLE_AGENT_VIEW = "1"`

#### Scenario: spawn and launch_env agree

- **GIVEN** the Codex, OpenCode or Pi adapter and session `s1`
- **WHEN** `spawn(ctx)` is called for `s1`
- **THEN** `SpawnSpec.env` SHALL equal `launch_env("s1")`

#### Scenario: Auxiliary shells get no agent env

- **GIVEN** a quake shell of a Claude Code session
- **WHEN** Nergal creates the quake shell
- **THEN** its environment SHALL NOT receive any adapter launch env
