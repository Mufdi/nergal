## MODIFIED Requirements

### Requirement: CC adapter spawns claude binary with current behavior

`ClaudeCodeAdapter::spawn(ctx)` SHALL return a `SpawnSpec` whose `binary` is `claude` (or the configured override from `config.claude_binary`), whose `args` resume a conversation only by explicit id (`--resume <conversation id>` when `ctx.resume_from` is a conversation id; `--resume` alone when `ctx.resume_from == "resume_pick"`; no flag for a fresh start), and whose `env` is the Claude Code launch env (`NERGAL_SESSION_ID = ctx.session_id`, `CLAUDE_CODE_ENABLE_TODO_TOOLS = "1"` and, when `claude_keep_sessions_in_terminal` is on, `CLAUDE_CODE_DISABLE_AGENT_VIEW = "1"`). The adapter SHALL NOT emit `--continue`: it picks the newest conversation of the cwd, which belongs to another session when two sessions share a cwd.

On every launch, fresh and resume, `args` SHALL also carry one element `--name=<session name>`, placed after the resume args and before the `--` prompt separator. The name is `ctx.session_name` with control characters removed and surrounding whitespace trimmed. The PTY layer reads `ctx.session_name` from the session row at spawn time. When the cleaned name is empty or `ctx.session_name` is `None`, `args` SHALL NOT carry `--name`. The PTY layer SHALL set `ctx.session_name` to `None` when `resume_from == "resume_pick"` (the picked conversation may belong to another session) and when the name is Nergal's generic default `New session`. The adapter SHALL pass `--name` only when a once-per-run probe of `claude --help` found the flag; while the probe has no result, or when it lacks the flag, `args` SHALL NOT carry `--name`. The launch command SHALL quote the argument so the shell passes the name as one literal word. The POSIX quoter SHALL leave an argument unquoted only when every character is in `[A-Za-z0-9_./:@%+,=-]` and the first is not `=` or `~`.

#### Scenario: Fresh session spawn

- **WHEN** `spawn(ctx)` is called with `ctx.resume_from == None` and `ctx.session_name == None`
- **THEN** `SpawnSpec { binary: "claude", args: [], env: <the Claude Code launch env: NERGAL_SESSION_ID, CLAUDE_CODE_ENABLE_TODO_TOOLS and, when the setting is on, CLAUDE_CODE_DISABLE_AGENT_VIEW> }` SHALL be returned

#### Scenario: Fresh session spawn carries the session name

- **WHEN** `spawn(ctx)` is called with `ctx.resume_from == None` and `ctx.session_name == Some("fix login")`
- **THEN** `SpawnSpec.args` SHALL equal `["--name=fix login"]`

#### Scenario: Continue an existing session

- **WHEN** `spawn(ctx)` is called with `ctx.resume_from == Some("aaaa-1111")`
- **THEN** `SpawnSpec.args` SHALL start with `["--resume", "aaaa-1111"]`

#### Scenario: Resume carries the current session name

- **GIVEN** the user renamed the session to `renamed` while it was stopped
- **WHEN** the PTY layer spawns with `ctx.resume_from == Some("aaaa-1111")` and reads the name from the session row
- **THEN** `SpawnSpec.args` SHALL equal `["--resume", "aaaa-1111", "--name=renamed"]`

#### Scenario: Let Claude Code prompt for the conversation

- **WHEN** `spawn(ctx)` is called with `ctx.resume_from == Some("resume_pick")`
- **THEN** `SpawnSpec.args` SHALL start with `["--resume"]` followed by no id

#### Scenario: The continue sentinel never reaches the CLI

- **WHEN** `spawn(ctx)` is called with `ctx.resume_from == Some("continue")`
- **THEN** `SpawnSpec.args` SHALL NOT contain `--continue`
- **AND** `SpawnSpec.args` SHALL NOT contain `--resume`

#### Scenario: The resume picker gets no name

- **WHEN** the PTY layer spawns with `resume_from == Some("resume_pick")` and the session is named `x`
- **THEN** `ctx.session_name` SHALL be `None` and `SpawnSpec.args` SHALL equal `["--resume"]`

#### Scenario: The generic default name is not passed

- **WHEN** the PTY layer spawns a session named `New session`
- **THEN** `ctx.session_name` SHALL be `None`

#### Scenario: An old Claude Code gets no flag

- **GIVEN** the `claude --help` probe did not list `--name`, or has not finished
- **WHEN** `spawn(ctx)` is called with `ctx.session_name == Some("fix login")`
- **THEN** `SpawnSpec.args` SHALL NOT contain `--name`

#### Scenario: Control characters leave the name

- **WHEN** `spawn(ctx)` is called with `ctx.session_name == Some("  a\r\nb\tc  ")`
- **THEN** `SpawnSpec.args` SHALL equal `["--name=abc"]`

#### Scenario: An empty name adds no flag

- **WHEN** `spawn(ctx)` is called with `ctx.session_name == Some("")`, and again with `Some("  \r\n ")`
- **THEN** `SpawnSpec.args` SHALL NOT contain `--name`

#### Scenario: A hostile name stays one literal argument

- **WHEN** the POSIX launch command is built with args `["--name=fix*bug #1 ~x {a,b} !! $(id) 'q'"]`
- **THEN** the rendered argument SHALL be wrapped in single quotes with each embedded `'` escaped as `'\''`
- **AND** a bare `=foo`, `~x`, `--name=fix^bug` and `--name=fix*bug` SHALL each render single-quoted
- **AND** `--resume`, `aaaa-1111`, `--permission-mode` and `workspace-write` SHALL render unquoted
