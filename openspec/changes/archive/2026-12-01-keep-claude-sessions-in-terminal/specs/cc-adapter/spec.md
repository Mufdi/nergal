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

### Requirement: Resuming a session that Claude Code holds in the background

Before Nergal resumes a Claude Code conversation by its id, it SHALL read `claude agents --json` and look for an entry whose `sessionId` equals that id and whose `kind` is `background`. When the entry's `status` is not `busy`, Nergal SHALL run `claude stop <id>`, wait until the entry is gone or 5 seconds pass, and then resume the conversation in the session's tab. When the entry's `status` is `busy`, Nergal SHALL NOT stop it, SHALL NOT launch the agent, and SHALL show the error "This session is running a turn in Claude Code's background. Wait for it to finish, or run `claude stop <id>` and open it again." When `claude agents --json` fails, times out after 3 seconds, or prints output that is not a JSON array, Nergal SHALL resume as before. Fresh sessions, the `resume_pick` mode and agents other than Claude Code SHALL NOT run these commands.

#### Scenario: An idle background session is stopped and resumed

- **GIVEN** `claude agents --json` lists `{"sessionId": "6cce26b9-2106-4a01-a845-3799313c3675", "kind": "background", "status": "idle"}`
- **WHEN** Nergal resumes that conversation
- **THEN** Nergal SHALL run `claude stop 6cce26b9-2106-4a01-a845-3799313c3675` before it launches `claude --resume 6cce26b9-2106-4a01-a845-3799313c3675`

#### Scenario: A busy background session is not interrupted

- **GIVEN** `claude agents --json` lists the same session with `"status": "busy"`
- **WHEN** Nergal resumes that conversation
- **THEN** Nergal SHALL NOT run `claude stop` and SHALL NOT launch the agent
- **AND** the user SHALL see the error naming `claude stop <id>`

#### Scenario: An interactive session with the same id is left alone

- **GIVEN** `claude agents --json` lists the conversation only with `"kind": "interactive"`
- **WHEN** Nergal resumes it
- **THEN** Nergal SHALL NOT run `claude stop`

#### Scenario: A failed listing does not block the resume

- **GIVEN** `claude agents --json` prints `'claude agents --json' is disabled by CLAUDE_CODE_DISABLE_AGENT_VIEW.`
- **WHEN** Nergal resumes a conversation
- **THEN** Nergal SHALL launch `claude --resume <id>` as before

#### Scenario: A background copy that never ran a turn is stopped and the original is resumed

- **GIVEN** conversation `A` whose transcript ends with `continued-in` → `B`, and `B` has a transcript holding only `ai-title` and `agent-name` rows
- **AND** `claude agents --json` lists `B` with `"kind": "background"` and `"status": "idle"`
- **WHEN** Nergal resumes the session whose stored conversation is `A`
- **THEN** Nergal SHALL run `claude stop B` and wait until `B` is gone
- **AND** it SHALL launch `claude --resume A`

#### Scenario: A stored id that is a stub continuation resumes its predecessor

- **GIVEN** conversation `A` with user and assistant rows ending with `continued-in` → `B`, and `B` holding only metadata rows
- **WHEN** Nergal resumes the session whose stored conversation is `B`
- **THEN** it SHALL launch `claude --resume A`, after the background check ran for `A` and `B`

#### Scenario: A continuation with its own turns is resumed

- **GIVEN** conversation `A` ending with `continued-in` → `B`, and `B` holding a user row
- **WHEN** Nergal resumes the session whose stored conversation is `A`
- **THEN** it SHALL launch `claude --resume B`, after the background check ran for `A` and `B`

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
