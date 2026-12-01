## ADDED Requirements

### Requirement: Claude Code sessions stay in their tab by default

The config SHALL hold a boolean `claude_keep_sessions_in_terminal`, default true; a config file without the key SHALL read it as true. When it is true, the Claude Code `SpawnSpec.env` SHALL include `CLAUDE_CODE_DISABLE_AGENT_VIEW = "1"`. When it is false, the env SHALL NOT contain that key. The setting SHALL NOT change any other env entry. Settings › Agents SHALL show it as a switch labelled "Keep Claude Code sessions in their tab". A change SHALL apply to sessions Nergal starts or resumes afterwards; a `claude` typed by hand in an existing tab keeps the value the tab's shell got when Nergal created it.

#### Scenario: Default config keeps the session in its tab

- **GIVEN** a config file without `claude_keep_sessions_in_terminal`
- **WHEN** the Claude Code launch env is built for session `s1`
- **THEN** it SHALL contain `CLAUDE_CODE_DISABLE_AGENT_VIEW = "1"`, `CLAUDE_CODE_ENABLE_TODO_TOOLS = "1"` and `NERGAL_SESSION_ID = "s1"`

#### Scenario: Turning the setting off restores Claude Code's behavior

- **GIVEN** `claude_keep_sessions_in_terminal` is false
- **WHEN** the Claude Code launch env is built for session `s1`
- **THEN** it SHALL NOT contain `CLAUDE_CODE_DISABLE_AGENT_VIEW`
- **AND** it SHALL contain `CLAUDE_CODE_ENABLE_TODO_TOOLS = "1"` and `NERGAL_SESSION_ID = "s1"`

## MODIFIED Requirements

### Requirement: CC adapter spawns claude binary with current behavior

`ClaudeCodeAdapter::spawn(ctx)` SHALL return a `SpawnSpec` whose `binary` is `claude` (or the configured override from `config.claude_binary`), whose `args` resume a conversation only by explicit id (`--resume <conversation id>` when `ctx.resume_from` is a conversation id; `--resume` alone when `ctx.resume_from == "resume_pick"`; no flag for a fresh start), and whose `env` is the Claude Code launch env (`NERGAL_SESSION_ID = ctx.session_id`, `CLAUDE_CODE_ENABLE_TODO_TOOLS = "1"` and, when `claude_keep_sessions_in_terminal` is on, `CLAUDE_CODE_DISABLE_AGENT_VIEW = "1"`). The adapter SHALL NOT emit `--continue`: it picks the newest conversation of the cwd, which belongs to another session when two sessions share a cwd.

#### Scenario: Fresh session spawn

- **WHEN** `spawn(ctx)` is called with `ctx.resume_from == None`
- **THEN** `SpawnSpec { binary: "claude", args: [], env: <the Claude Code launch env: NERGAL_SESSION_ID, CLAUDE_CODE_ENABLE_TODO_TOOLS and, when the setting is on, CLAUDE_CODE_DISABLE_AGENT_VIEW> }` SHALL be returned

#### Scenario: Continue an existing session

- **WHEN** `spawn(ctx)` is called with `ctx.resume_from == Some("aaaa-1111")`
- **THEN** `SpawnSpec.args` SHALL start with `["--resume", "aaaa-1111"]`

#### Scenario: Let Claude Code prompt for the conversation

- **WHEN** `spawn(ctx)` is called with `ctx.resume_from == Some("resume_pick")`
- **THEN** `SpawnSpec.args` SHALL start with `["--resume"]` followed by no id

#### Scenario: The continue sentinel never reaches the CLI

- **WHEN** `spawn(ctx)` is called with `ctx.resume_from == Some("continue")`
- **THEN** `SpawnSpec.args` SHALL NOT contain `--continue`
- **AND** `SpawnSpec.args` SHALL NOT contain `--resume`
