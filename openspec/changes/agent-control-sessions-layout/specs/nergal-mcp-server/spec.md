## MODIFIED Requirements

### Requirement: Every MCP tool declares its annotations

Every tool in the Nergal MCP registry SHALL carry an MCP `annotations` object in its `tools/list` entry. The object SHALL state `readOnlyHint` and `openWorldHint` as booleans. A tool with `readOnlyHint: false` SHALL also state `destructiveHint` explicitly. A tool with `readOnlyHint: true` SHALL omit `destructiveHint`. The values SHALL follow this table:

| Tool | readOnlyHint | destructiveHint | openWorldHint |
|---|---|---|---|
| `whoami`, `list_sessions`, `search_sessions`, `list_threads`, `get_worktree_request_status`, `list_tracker_tasks`, `get_tracker_task`, `get_git_status`, `ctl_help` | true | absent | false |
| `get_session`, `get_pr_status` | true | absent | true |
| `send_to_session`, `read_messages`, `create_worktree_session`, `request_session_resume`, `cancel_worktree_request`, `ctl` | false | false | false |

`ctl` declares `destructiveHint: false` and `openWorldHint: false` although one generic tool can delete sessions and change settings that run code. The reason is Codex: under `--ask-for-approval never` it refuses every MCP tool that is not read-only and not annotated `destructiveHint: false` with `openWorldHint: false`, and Codex cannot answer an approval inside Nergal. The control is Nergal's own confirmation layer: with agent control off the call is refused, and with free mode off every destructive command asks the user in a dialog before it runs.

A new tool added to the registry SHALL declare its annotations in the same change that adds it.

#### Scenario: tools/list carries the annotations

- **WHEN** a client sends `tools/list` to the daemon
- **THEN** each of the 17 tools in the response has an `annotations` object equal to its row in the table above, with no other keys

#### Scenario: the degraded shim returns the same annotations

- **WHEN** the stdio shim answers `tools/list` while the daemon is unreachable
- **THEN** every tool entry, `annotations` included, equals the daemon's `tools/list` entry for the same tool

#### Scenario: no tool is left unclassified

- **WHEN** the registry is enumerated
- **THEN** every tool name appears in exactly one row of the table above, and no tool entry lacks `annotations`

#### Scenario: no tool needs Codex approval in auto mode

- **WHEN** Codex's `auto` tool-approval rule is applied to each tool's annotations (approval needed unless `readOnlyHint` is true, or both `destructiveHint` and `openWorldHint` are present and false)
- **THEN** no Nergal tool needs approval, `ctl` and `ctl_help` included

#### Scenario: Codex in the auto preset calls ctl

- **GIVEN** a Codex session launched by Nergal with `--ask-for-approval never --sandbox workspace-write` and agent control on
- **WHEN** the agent calls the `ctl` tool with `theme.set`
- **THEN** the call returns its result and Codex reports no `MCP tool call requires approval` error

#### Scenario: Codex runs state-changing tools without an approval prompt

- **WHEN** a new Codex 0.171 session launched by Nergal with the "Accept edits" preset (`--ask-for-approval never`), with the MCP server and cross-session messaging enabled, calls `send_to_session`, `read_messages`, `create_worktree_session`, `cancel_worktree_request` and `request_session_resume`
- **THEN** every call returns its normal result, and Codex reports no `MCP tool call requires approval` error

## ADDED Requirements

### Requirement: ctl and ctl_help expose the command registry

The MCP server SHALL list two tools that expose the whole `nergal ctl` registry. `ctl` SHALL take `{"command": string, "args"?: object}` and `ctl_help` SHALL take `{"command"?: string}`. Both SHALL be refused with the existing `mcp_disabled` error while `mcp_server_enabled` is `false`, like every other tool. They SHALL go through the same `execute` pipeline as the CLI: the same registry, argument validation, agent control switch, destructive rule, confirmation dialog, bridge and activity log. The activity entry SHALL carry `transport: "mcp"`, and the caller SHALL be the session the daemon resolves for the connection (an unidentified caller is labeled as an external caller). `ctl_help` SHALL run the `help` command, SHALL work while agent control is off and SHALL NOT raise a dialog.

The `tools/call` result of `ctl` SHALL hold one `text` content item with the JSON envelope of the CLI (`{ok, command, result}` or `{ok: false, command, error: {reason, message, hint}}`), and `isError` SHALL be `true` exactly when `ok` is `false`. While a `ctl` call waits for a confirmation, the daemon SHALL watch the connection like it does for `nergal/ctl` and SHALL cancel the wait when the client closes it. The tool description SHALL tell the agent to call `ctl_help` first, SHALL name the common refusal reasons (`agent_control_disabled`, `confirmation_denied`, `confirmation_timeout`, `not_ready`), and SHALL warn that a destructive command waits for the user's click.

The `instructions` of the MCP `initialize` result SHALL gain a paragraph that says agent control is off by default, that `ctl_help` lists the commands, that `nergal ctl` does the same from a shell, and that a destructive command waits for the user.

#### Scenario: Tool list holds the two tools

- **WHEN** a client sends `tools/list`
- **THEN** the response SHALL hold `ctl` and `ctl_help` besides the 15 existing tools

#### Scenario: ctl runs theme.set like the CLI

- **GIVEN** `mcp_server_enabled` and agent control are on
- **WHEN** an agent calls the `ctl` tool with `{"command": "theme.set", "args": {"id": "v1-light"}}`
- **THEN** the theme SHALL change, the result `content[0].text` SHALL parse as `{"ok": true, ...}` with `isError: false`, and the activity entry SHALL have `transport: "mcp"` and the calling session as caller

#### Scenario: Refusal is an error result

- **GIVEN** agent control is off
- **WHEN** an agent calls `ctl` with `{"command": "settings.get"}`
- **THEN** `isError` SHALL be `true` and the envelope SHALL hold `reason: "agent_control_disabled"`

#### Scenario: Help works while off

- **GIVEN** agent control is off
- **WHEN** an agent calls `ctl_help` with `{}`
- **THEN** the result SHALL list the public commands, no dialog SHALL appear, and `isError` SHALL be `false`

#### Scenario: Destructive call over MCP asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent calls `ctl` with `{"command": "session.delete", "args": {"session_id": "S2"}}`
- **THEN** the confirmation dialog SHALL show the caller session, and the call SHALL return `confirmation_denied` when the user clicks "Deny"

#### Scenario: MCP server off blocks the tool but not the CLI

- **GIVEN** `mcp_server_enabled` is `false` and agent control is on
- **WHEN** an agent calls the `ctl` tool, and then runs `nergal ctl session.list`
- **THEN** the tool call SHALL return the `mcp_disabled` error and the CLI call SHALL succeed

#### Scenario: Closed connection cancels a waiting ctl tool call

- **GIVEN** a `ctl` tool call waits on a confirmation dialog
- **WHEN** the client closes its connection
- **THEN** the dialog SHALL close, the command SHALL NOT run, and the activity entry SHALL have outcome `cancelled`

#### Scenario: Unknown command

- **WHEN** an agent calls `ctl` with `{"command": "nope"}`
- **THEN** the envelope SHALL hold `reason: "unknown_command"` and `isError` SHALL be `true`

#### Scenario: Initialize instructions mention ctl_help

- **WHEN** a client sends `initialize`
- **THEN** the `instructions` text SHALL contain `ctl_help` and `agent control`

### Requirement: MCP clients wait long enough for a confirmation

Nergal SHALL register itself with Codex with `tool_timeout_sec` set above the confirmation timeout plus a margin (the default Codex tool timeout of 60 seconds is shorter than the 90 second dialog), and SHALL start Claude Code sessions with `MCP_TOOL_TIMEOUT` set to the same budget unless the variable is already set. A `ctl` call over MCP SHALL carry a call budget; when the budget has passed by the time the user clicks Allow, the call SHALL return `call_expired` and run nothing. The stdio shim SHALL stay strictly serial (it reads one request, relays it and waits for the answer before it reads the next), and the close watch of the daemon SHALL rely on that: a test SHALL fail when the shim writes a second frame before the first answer arrives.

#### Scenario: Codex registration carries the timeout

- **WHEN** Nergal registers its MCP server with Codex
- **THEN** the `nergal` server entry SHALL hold `tool_timeout_sec` greater than 90 plus the margin, and a user-set larger value SHALL be kept

#### Scenario: Claude Code launch carries the timeout

- **WHEN** Nergal starts a Claude Code session
- **THEN** its environment SHALL hold `MCP_TOOL_TIMEOUT` set to the budget, unless the user already set it

#### Scenario: A destructive call outlives a client that gave up

- **GIVEN** a client that stops waiting after the call budget but keeps the connection open
- **WHEN** the user clicks Allow after the budget has passed
- **THEN** the call SHALL return `call_expired` and the command SHALL NOT run

#### Scenario: A closed connection cancels the dialog

- **GIVEN** a destructive `ctl` call waits on its dialog
- **WHEN** the client closes the connection
- **THEN** the dialog SHALL close and the call SHALL be cancelled

#### Scenario: The shim stays serial

- **WHEN** two requests reach the shim back to back
- **THEN** it SHALL relay the second only after the answer to the first was written
