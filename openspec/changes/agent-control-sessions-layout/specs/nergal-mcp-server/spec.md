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

### Requirement: MCP calls finish inside the client's timeout

The stdio shim SHALL be concurrent: it reads requests continuously, opens one daemon connection per request, relays that request on it, and writes each response to stdout when it arrives, matched by JSON-RPC id. A pending `ctl` call SHALL NOT delay any other tool of the same agent. The shim SHALL put the session hint into every request, because a new connection has no `initialize`, and the daemon SHALL latch the hint from any request of a connection. A `notifications/cancelled` for a pending request SHALL abort its task and drop its connection, so the daemon cancels the dialog. The shim SHALL have at most 4 requests in flight; a fifth SHALL wait for a free slot and SHALL NOT be dropped; the milliseconds a request waited SHALL be added to it as `_nergal_queued_ms` and the daemon SHALL subtract them from the call budget. Each connection carries exactly one request, so the one-byte close watch of the daemon never consumes a following frame. When the daemon cannot be reached, the shim SHALL answer that request in degraded mode and SHALL try again for the next one.

Nergal SHALL register itself with Codex with `tool_timeout_sec` of at least 120 (the 90 second dialog plus a 30 second margin), at a new registration and at every startup reconcile of an existing entry: a missing or lower value SHALL be raised, a higher user value SHALL be kept, other keys the user put in the entry SHALL be kept, and a changed `command` or `args` SHALL be updated in place without rebuilding the table. Nergal SHALL NOT set `MCP_TOOL_TIMEOUT` in the Claude Code environment unless it raises the effective timeout, and SHALL never lower a value the user set or a default, because that variable applies to every MCP server of the session. Claude Code's per-server timeout is documented only for the server configuration of the Agent SDK and is read when the server is first registered, so Nergal does not write it into the `.claude.json` entry.

A `ctl` call over MCP SHALL carry a call budget of 120 seconds, counted from the moment the shim receives the request (a request that waited for a shim slot arrives with `_nergal_queued_ms`, and the daemon starts its budget that many milliseconds in). Each command SHALL have an execution allowance: 60 seconds for `session.create`, `session.create-worktree`, `session.resume` and `worktree.approve`, and its own timeout for the others. The confirmation wait of a call over MCP SHALL be the smaller of the 90 second dialog timeout and the budget minus that allowance minus a 5 second margin. After an Allow, the backend executor SHALL run in a task that is not cancelled; when the remaining budget ends first, the call SHALL return `still_running` (with the hint to check `session.list` before it retries for a command that creates something, and `activity.list` for the others) and the task SHALL finish and write its outcome to the activity log. A command that cannot run before the budget ends SHALL return `confirmation_expired` before it starts.

#### Scenario: Codex registration carries the timeout

- **WHEN** Nergal registers its MCP server with Codex
- **THEN** the `nergal` entry SHALL hold `tool_timeout_sec` of at least 120

#### Scenario: Existing Codex entry is reconciled

- **GIVEN** an existing `nergal` entry with the right command and no `tool_timeout_sec`, and a user key `startup_timeout_sec` in it
- **WHEN** the app starts
- **THEN** the entry SHALL hold `tool_timeout_sec` of 120 and keep `startup_timeout_sec`

#### Scenario: A higher user value is kept

- **GIVEN** the entry holds `tool_timeout_sec = 600`
- **WHEN** the app starts
- **THEN** the value SHALL stay 600

#### Scenario: Claude launch never lowers a timeout

- **GIVEN** the user's environment sets `MCP_TOOL_TIMEOUT` above the budget, or sets none
- **WHEN** Nergal starts a Claude Code session
- **THEN** the session SHALL NOT receive a lower `MCP_TOOL_TIMEOUT` than before

#### Scenario: A dialog does not block other tools

- **GIVEN** a `ctl` call waits on its dialog
- **WHEN** the same agent calls `whoami` and `read_messages`
- **THEN** both SHALL answer at once, before the dialog is answered

#### Scenario: Cancel closes the dialog

- **GIVEN** a `ctl` call waits on its dialog
- **WHEN** the client sends `notifications/cancelled` for it
- **THEN** the dialog SHALL close and the command SHALL NOT run

#### Scenario: The dialog closes before the client gives up

- **GIVEN** a call budget of 120 seconds and a creating command with an allowance of 60 seconds
- **WHEN** a destructive `ctl` call over MCP waits on its dialog
- **THEN** the dialog SHALL time out after 55 seconds at the latest, and the command SHALL NOT run after that

#### Scenario: A slow command returns still_running

- **GIVEN** a call budget of 70 seconds in a test and a creating command that takes 80 seconds after Allow
- **WHEN** the call runs over MCP
- **THEN** it SHALL return `still_running` when the budget ends, and the activity log SHALL record the outcome when the command ends

#### Scenario: A closed connection cancels the dialog

- **GIVEN** a destructive `ctl` call waits on its dialog
- **WHEN** the client closes the connection
- **THEN** the dialog SHALL close and the call SHALL be cancelled

#### Scenario: Requests do not queue

- **WHEN** two requests reach the shim back to back
- **THEN** the shim SHALL relay both at once on separate connections and write each response when it arrives

#### Scenario: the instructions say agent control is off by default

- **WHEN** a client sends `initialize` to the daemon
- **THEN** the `instructions` SHALL state that agent control is off by default and that `ctl` is refused with `agent_control_disabled` until the user turns it on
