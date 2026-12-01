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
