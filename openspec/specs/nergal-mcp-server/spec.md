# nergal-mcp-server Specification

## Purpose
TBD - created by archiving change nergal-mcp-server. Update Purpose after archive.

## Requirements

### Requirement: MCP daemon owned by the nergal process

The system SHALL run a single MCP server as part of the nergal application process, holding the global view of all live sessions across every open workspace. The daemon SHALL be the sole authority for the session directory. A "live session" SHALL be defined as a session with an active PTY child tracked by the daemon.

#### Scenario: Daemon answers from global state

- **WHEN** an MCP shim forwards a tool call to the daemon
- **THEN** the daemon SHALL answer using its in-process global session state, including sessions in workspaces other than the caller's

#### Scenario: Daemon disabled by setting

- **WHEN** the MCP server is disabled in settings
- **THEN** the daemon SHALL not accept MCP connections, and a shim that starts SHALL return a structured "MCP disabled" error on tool calls without crashing

### Requirement: Dedicated bidirectional MCP transport

The system SHALL expose a dedicated Unix socket for MCP, separate from the fire-and-forget hook socket, speaking length-framed JSON-RPC with per-request response correlation. The socket SHALL be created with mode `0600` in a per-user directory. The existing hook socket SHALL NOT be modified to carry MCP traffic.

#### Scenario: Request/response correlation

- **WHEN** the shim sends an MCP request over the dedicated socket
- **THEN** the daemon SHALL return a framed response correlated to that request id

#### Scenario: Socket is access-restricted

- **WHEN** the MCP socket is created
- **THEN** it SHALL have mode `0600` so only the owning uid can connect

### Requirement: stdio MCP shim

The system SHALL provide a `nergal mcp` CLI subcommand that acts as a stdio MCP server: it speaks MCP JSON-RPC on its stdin/stdout to the spawning agent and relays requests to the daemon over the dedicated socket. The shim SHALL be agent-agnostic.

#### Scenario: Shim relays a tool call

- **WHEN** an agent invokes a nergal MCP tool
- **THEN** the shim SHALL relay the request to the daemon, await the framed response, and return it over stdio

#### Scenario: Daemon unreachable — degraded mode

- **WHEN** the shim cannot reach the daemon
- **THEN** the shim SHALL complete `initialize` locally, answer `tools/list` from a vendored static tool list (generated from the daemon registry at build time), and return a structured error for `tools/call`

### Requirement: uid-restricted socket is the enforced boundary

The MCP socket SHALL be the only access boundary, enforced by uid: mode `0600` in a per-user directory, plus a `peer_cred().uid()` check rejecting any connection whose uid differs from the app's. The system SHALL NOT rely on a `/proc` pid-walk for a security boundary (it is TOCTOU-unsound and provides no confidentiality against a same-uid process, which can read the agent's environment directly).

#### Scenario: Other uid rejected

- **WHEN** a process owned by a different uid attempts to connect
- **THEN** the daemon SHALL reject the connection (socket perms and/or the uid check)

### Requirement: Cooperative identity from the env hint

On Linux, the system SHALL derive a caller's session from the connecting peer's process, not from the hint alone. At accept it SHALL read the peer pid from the socket credentials and record the peer's start time; on every frame it SHALL walk up to 16 of the peer's ancestors again and check that the start time is unchanged; the caller's session is the live session (the live set of `session-directory`, not the adapter cache) whose PTY shell pid is the nearest ancestor. A reported hint (`NERGAL_SESSION_ID`, or a `CLAUDE_CODE_SESSION_ID` that maps to a session) SHALL resolve to that same session, or the caller is unidentified. A peer with no live session shell among its ancestors SHALL be unidentified, and the error SHALL say that the agent does not run inside a Nergal session terminal. A failed walk leaves the caller unidentified for that frame; a peer whose start time changed SHALL stay unidentified on that connection. On other targets, the system SHALL keep identifying a caller by the hint it reports, validated against the live registry; there identity stays cooperative. Identity SHALL be re-validated on each tool call, and the binding SHALL be torn down on disconnect.

#### Scenario: Valid env id resolves

- **WHEN** a shim whose nearest live-session ancestor is the PTY shell of S reports `NERGAL_SESSION_ID=S`
- **THEN** the daemon SHALL bind the connection to S

#### Scenario: Unknown id is unidentified

- **WHEN** a shim reports an id that matches no live session, even if its ancestors include a live session's shell
- **THEN** the caller SHALL be unidentified (null `whoami`)

#### Scenario: Connect-before-register resolves lazily

- **WHEN** a shim connects before its session is registered or before its shell pid is known, and is initially unidentified
- **THEN** a later tool call SHALL walk again and bind the session once the registry knows the id and its shell pid

#### Scenario: Teardown on disconnect

- **WHEN** a shim disconnects (peer close)
- **THEN** the daemon SHALL drop the connection→session binding and any associated side-map entries

#### Scenario: A killed session's id is unidentified

- **GIVEN** session S had its agent PTY killed, but S is still in the adapter cache
- **WHEN** a shim reports `NERGAL_SESSION_ID=S`, or a `CLAUDE_CODE_SESSION_ID` that maps to S
- **THEN** the caller SHALL be unidentified (null `whoami`)

#### Scenario: A peer outside every Nergal PTY is unidentified

- **GIVEN** live session S with PTY shell pid 500
- **WHEN** a shim whose ancestors are `[app-server 121068, systemd --user 3108, init 1]` reports `NERGAL_SESSION_ID=S`
- **THEN** the caller SHALL be unidentified, and the error SHALL say it does not run inside a Nergal session terminal

#### Scenario: A hint that names another session is unidentified

- **GIVEN** live sessions S (shell 500) and T (shell 600)
- **WHEN** a shim whose ancestors include shell 600 reports `NERGAL_SESSION_ID=S`
- **THEN** the caller SHALL be unidentified

#### Scenario: A peer without a hint resolves by its process

- **GIVEN** live session T with PTY shell pid 600
- **WHEN** a shim whose ancestors include shell 600 reports no hint
- **THEN** the daemon SHALL bind the connection to T

#### Scenario: The nearest session shell wins

- **GIVEN** live session S (shell 500) and live session T (shell 600), where T's shell runs inside S's terminal
- **WHEN** a shim whose ancestors are `[codex 700, shell 600, nergal-dev 650, shell 500]` reports `NERGAL_SESSION_ID=T`
- **THEN** the daemon SHALL bind the connection to T

#### Scenario: A reused peer pid is unidentified

- **GIVEN** a connection bound to S whose peer pid 900 had start time 1000
- **WHEN** a later frame finds pid 900 with start time 2000
- **THEN** the caller SHALL be unidentified for the rest of that connection

### Requirement: Directory is global-read within the uid

`list_sessions` and `get_session` SHALL NOT gate on caller identity: any same-uid caller that reaches the socket SHALL be able to read every live session's descriptor. This global-read posture SHALL be stated explicitly (not implied as a security boundary), consistent with the single-user threat model.

#### Scenario: Any same-uid caller reads the directory

- **WHEN** an identified or unidentified same-uid caller invokes `list_sessions`
- **THEN** the daemon SHALL return all live session descriptors (identity is not an access gate here)

### Requirement: whoami self-identification tool

The system SHALL expose a `whoami` MCP tool that returns the caller's own resolved session descriptor, or null when unidentified.

#### Scenario: Identified agent identifies itself

- **WHEN** an identified agent calls `whoami`
- **THEN** the tool SHALL return that session's id, name, workspace, and agent type

#### Scenario: Unidentified agent calls whoami

- **WHEN** an unidentified caller calls `whoami`
- **THEN** the tool SHALL return null (not a guessed identity)

### Requirement: Idempotent, reversible agent registration

The system SHALL register the `nergal mcp` shim in spawned agents' MCP configuration idempotently (no duplicate entries on re-run), pinning the installed absolute path `/usr/bin/nergal` (NOT a `$PATH` resolution, which would bake in the `~/.cargo/bin` shadow per CLAUDE.md). It SHALL register into every agent whose MCP-server config schema is supported — Claude Code (`~/.claude.json` `mcpServers`, JSON), Codex (`~/.codex/config.toml` `[mcp_servers.nergal]`, TOML edited format-preservingly), and OpenCode (`~/.config/opencode/opencode.json` `mcp.nergal` `{type:"local",command,enabled}`, JSON) — and SHALL skip an agent with no MCP-server mechanism (Pi: no `mcp` CLI/config surface). Per-agent registration SHALL be best-effort: a failure for one agent (or a missing/corrupt config) SHALL be logged and SHALL NOT block the others or the enable/disable toggle. It SHALL deregister at disable time on a best-effort basis (the app is running); it SHALL NOT attempt uninstall-time deregistration from maintainer scripts (multi-user `$HOME` is unreliable). An orphaned entry after uninstall SHALL degrade to a structured error at agent startup, not a hard agent failure.

#### Scenario: Registration is idempotent

- **WHEN** nergal registers the MCP server and the entry already exists
- **THEN** it SHALL NOT create a duplicate entry

#### Scenario: Per-agent registration preserves other config

- **WHEN** nergal registers into an agent config that already holds other MCP servers (and, for TOML, comments/formatting)
- **THEN** only the `nergal` entry SHALL be added/updated, leaving every other server, key, comment and whitespace intact

#### Scenario: An unsupported agent is skipped, a failing one does not block others

- **WHEN** an agent has no MCP-server config mechanism (Pi), OR one agent's config write fails
- **THEN** that agent SHALL be skipped/logged and the remaining agents SHALL still be registered, and the enable/disable toggle SHALL still succeed

#### Scenario: Deregistration on disable

- **WHEN** the MCP server is disabled
- **THEN** the `nergal mcp` entry SHALL be removed from agent configs so sessions do not try to spawn it

### Requirement: MCP server off by default

The setting `mcp_server_enabled` SHALL default to off for the initial release. The directory and tools SHALL be unavailable until the user opts in.

#### Scenario: Default off

- **WHEN** nergal runs with no prior MCP setting
- **THEN** the MCP server SHALL be disabled and not registered into agent configs

### Requirement: Read-only tracker and repo state tools

The MCP server SHALL expose read-only tools over state nergal already maintains: `list_tracker_tasks` and `get_tracker_task` (unified over the ClickUp/Linear mirrors, mirror-only reads with staleness metadata, never live tracker API calls) and `get_pr_status` / `get_git_status` (ship-flow and status-bar state). These tools SHALL NOT write to any tracker and SHALL be scoped to the calling session's workspace.

#### Scenario: agent lists its tasks

- **WHEN** an agent calls `list_tracker_tasks` with an assignee filter
- **THEN** it receives summary rows from the local mirrors (both trackers, source-tagged) with `mirror_updated_at` freshness metadata, and no tracker API call is made

#### Scenario: agent checks its PR

- **WHEN** an agent calls `get_pr_status` for its own session
- **THEN** it receives the PR + checks rollup the ship-flow backend already tracks

#### Scenario: scoping is per workspace

- **WHEN** a session calls the tools
- **THEN** results cover only its own workspace's tracker bindings and repo state

#### Scenario: no write surface

- **WHEN** the v1 tools are enumerated
- **THEN** none accepts a mutation; tracker writes remain behind the human-gated UI flows

### Requirement: Read-only tracker/PR/git MCP tools

The MCP server SHALL expose read-only tools for tracker tasks, PR status, and git
status. Tracker-task reads (`list_tracker_tasks`/`get_tracker_task`) read only the local
ClickUp/Linear SQLite mirrors — the same single per-app tracker account the panels
already display — never issuing a live tracker API call and never mutating state.
PR/git reads (`get_pr_status`/`get_git_status`) are gated to the caller's own session
identity: a request naming a different session SHALL be rejected.

The schema has no per-workspace tracker binding (the mirrors are one global account, not
partitioned per workspace/session), so tracker-task tools are NOT per-session filtered;
their scope is exactly the global mirror the user already sees in every session's panel.
Per-session scoping applies only where per-session state exists — the caller's own git/PR
state.

#### Scenario: unified tracker task listing

- **WHEN** an MCP client calls `list_tracker_tasks`
- **THEN** it receives capped summary rows (default 50, hard-clamped max) unified over
  ClickUp + Linear (each tagged `source`), ordered `date_updated DESC`, with a per-tracker
  `mirror_updated_at`, read from the global local mirror (no live tracker call)

#### Scenario: no write, no live tracker call

- **WHEN** any of the tracker/PR/git tools runs
- **THEN** tracker-task tools read only the local mirror and PR/git tools read only local
  `git`/`gh` state — no ClickUp/Linear API call is issued and no state is mutated

#### Scenario: PR + git status gated to the caller's session

- **WHEN** `get_pr_status` or `get_git_status` is called
- **THEN** it returns the PR rollup / branch-dirty-ahead state for the caller's own
  session by default, and rejects a request naming a session other than the caller's own
  (no cross-session read)

### Requirement: Subprocess-backed tracker tools are bounded

The subprocess-backed MCP tools (`get_pr_status`/`get_git_status`, which shell out to `gh`/`git`) SHALL execute off the async accept loop and SHALL be bounded by a timeout, so a hung subprocess (e.g. a network-stalled `gh`) never blocks the daemon's request-handling worker indefinitely. On timeout the tool SHALL return a JSON-RPC error to the caller rather than hang.

#### Scenario: hung gh does not block the daemon

- **GIVEN** `get_pr_status` invokes a `gh` call that stalls on the network
- **WHEN** the tool's timeout elapses
- **THEN** the caller receives a tool error and the daemon's worker is free to serve other connections

#### Scenario: fast path is unaffected

- **GIVEN** a `gh`/`git` call that completes normally within the timeout
- **WHEN** the tool runs
- **THEN** it returns the same rollup it does today, with no observable change

### Requirement: Every MCP tool declares its annotations

Every tool in the Nergal MCP registry SHALL carry an MCP `annotations` object in its `tools/list` entry. The object SHALL state `readOnlyHint` and `openWorldHint` as booleans. A tool with `readOnlyHint: false` SHALL also state `destructiveHint` explicitly. A tool with `readOnlyHint: true` SHALL omit `destructiveHint`. The values SHALL follow this table:

| Tool | readOnlyHint | destructiveHint | openWorldHint |
|---|---|---|---|
| `whoami`, `list_sessions`, `search_sessions`, `list_threads`, `get_worktree_request_status`, `list_tracker_tasks`, `get_tracker_task`, `get_git_status`, `ctl_help`, `browser_snapshot`, `browser_screenshot`, `browser_console` | true | absent | false |
| `get_session`, `get_pr_status` | true | absent | true |
| `send_to_session`, `read_messages`, `create_worktree_session`, `request_session_resume`, `cancel_worktree_request`, `ctl`, `browser_navigate`, `browser_history`, `browser_click`, `browser_hover`, `browser_type`, `browser_fill`, `browser_select`, `browser_press_key`, `browser_scroll`, `browser_wait`, `browser_tabs`, `browser_upload`, `browser_dialog`, `browser_drag`, `browser_evaluate` | false | false | false |

`ctl` declares `destructiveHint: false` and `openWorldHint: false` although one generic tool can delete sessions and change settings that run code. The reason is Codex: under `--ask-for-approval never` it refuses every MCP tool that is not read-only and not annotated `destructiveHint: false` with `openWorldHint: false`, and Codex cannot answer an approval inside Nergal. The control is Nergal's own confirmation layer: with agent control off the call is refused, and with free mode off every destructive command asks the user in a dialog before it runs.

The browser tools declare `openWorldHint: false` and, for the state-changing ones, `destructiveHint: false`, although they act on web pages and `browser_evaluate` and `browser_upload` can send data out. They do so for the same Codex reason. The per-session browser permission of `browser-agent-access` is the user's authorization, the indicator, the Stop control and the activity log are the controls, and the permission replaces the agent's own approval prompt for these tools.

A new tool added to the registry SHALL declare its annotations in the same change that adds it.

#### Scenario: tools/list carries the annotations

- **WHEN** a client sends `tools/list` to the daemon
- **THEN** each of the 35 tools in the response has an `annotations` object equal to its row in the table above, with no other keys

#### Scenario: the degraded shim returns the same annotations

- **WHEN** the stdio shim answers `tools/list` while the daemon is unreachable
- **THEN** every tool entry, `annotations` included, equals the daemon's `tools/list` entry for the same tool

#### Scenario: no tool is left unclassified

- **WHEN** the registry is enumerated
- **THEN** every tool name appears in exactly one row of the table above, and no tool entry lacks `annotations`

#### Scenario: no tool needs Codex approval in auto mode

- **WHEN** Codex's `auto` tool-approval rule is applied to each tool's annotations (approval needed unless `readOnlyHint` is true, or both `destructiveHint` and `openWorldHint` are present and false)
- **THEN** no Nergal tool needs approval, `ctl`, `ctl_help` and the eighteen browser tools included

#### Scenario: Codex in the auto preset calls ctl

- **GIVEN** a Codex session launched by Nergal with `--ask-for-approval never --sandbox workspace-write` and agent control on
- **WHEN** the agent calls the `ctl` tool with `theme.set`
- **THEN** the call returns its result and Codex reports no `MCP tool call requires approval` error

#### Scenario: Codex runs state-changing tools without an approval prompt

- **WHEN** a new Codex 0.171 session launched by Nergal with the "Accept edits" preset (`--ask-for-approval never`), with the MCP server and cross-session messaging enabled, calls `send_to_session`, `read_messages`, `create_worktree_session`, `cancel_worktree_request` and `request_session_resume`
- **THEN** every call returns its normal result, and Codex reports no `MCP tool call requires approval` error

#### Scenario: Codex runs browser tools without an approval prompt

- **WHEN** the same Codex session calls `browser_navigate`, `browser_click`, `browser_type`, `browser_evaluate` and `browser_upload` while the per-session browser permission is on
- **THEN** Codex reports no `MCP tool call requires approval` error, and Nergal raises no dialog of its own

#### Scenario: an image result is carried as an MCP image item

- **WHEN** `browser_screenshot` succeeds
- **THEN** the `tools/call` result `content` holds one `text` item with the JSON result followed by one `image` item with `data` (base64) and `mimeType`, and `isError` is false

### Requirement: Daemon socket serves agent-control requests

The MCP daemon SHALL accept the JSON-RPC method `nergal/ctl` on the same socket, with params `{"command": string, "args": object}`. The uid wall and the per-connection caller identity of this spec SHALL apply unchanged. `nergal/ctl` SHALL NOT be gated by `mcp_server_enabled`; it SHALL be gated by `agent_control.enabled` as the `agent-control` spec defines. A success SHALL return `result: {"ok": true, "result": <value>}`. A failure SHALL return `result: {"ok": false, "error": {"reason", "message", "hint"}}`, so the reason codes reach the CLI unchanged. While a `nergal/ctl` call waits (for a confirmation or the webview), the daemon SHALL watch the connection and SHALL cancel the wait when the client closes it. At most 4 confirmations SHALL hold a connection permit at once, so waiting dialogs cannot exhaust the connection cap. `tools/list` SHALL NOT list `nergal/ctl`; this change adds no MCP tool.

#### Scenario: ctl works with the MCP server off

- **GIVEN** `mcp_server_enabled` is `false` and `agent_control.enabled` is `true`
- **WHEN** a same-uid client sends `nergal/ctl` with `{"command":"session.list","args":{}}`
- **THEN** the daemon SHALL return `{"ok": true, "result": [...]}`

#### Scenario: Tool list is unchanged

- **WHEN** a client sends `tools/list`
- **THEN** the response SHALL hold the same 15 tools as before this change

#### Scenario: Closed connection cancels a waiting ctl call

- **GIVEN** a `nergal/ctl` call waits on a confirmation dialog
- **WHEN** the client closes its connection
- **THEN** the daemon SHALL cancel the wait, SHALL NOT run the command, and SHALL release the connection permit

#### Scenario: Reason codes pass through

- **GIVEN** `agent_control.enabled` is `false`
- **WHEN** a client sends `nergal/ctl` with `{"command":"settings.get","args":{}}`
- **THEN** the response SHALL be `{"ok": false, "error": {"reason": "agent_control_disabled", ...}}` with no JSON-RPC `error` member

### Requirement: ctl and ctl_help expose the command registry

The MCP server SHALL list two tools that expose the whole `nergal ctl` registry. `ctl` SHALL take `{"command": string, "args"?: object}` and `ctl_help` SHALL take `{"command"?: string}`. Both SHALL be refused with the existing `mcp_disabled` error while `mcp_server_enabled` is `false`, like every other tool. They SHALL go through the same `execute` pipeline as the CLI: the same registry, argument validation, agent control switch, destructive rule, confirmation dialog, bridge and activity log. The activity entry SHALL carry `transport: "mcp"`, and the caller SHALL be the session the daemon resolves for the connection (an unidentified caller is labeled as an external caller). `ctl_help` SHALL run the `help` command, SHALL work while agent control is off and SHALL NOT raise a dialog.

The `tools/call` result of `ctl` SHALL hold one `text` content item with the JSON envelope of the CLI (`{ok, command, result}` or `{ok: false, command, error: {reason, message, hint}}`), and `isError` SHALL be `true` exactly when `ok` is `false`. While a `ctl` call waits for a confirmation, the daemon SHALL watch the connection like it does for `nergal/ctl` and SHALL cancel the wait when the client closes it. The tool description SHALL tell the agent to call `ctl_help` first, SHALL name the common refusal reasons (`agent_control_disabled`, `confirmation_denied`, `confirmation_timeout`, `not_ready`), and SHALL warn that a destructive command waits for the user's click.

The `instructions` of the MCP `initialize` result SHALL gain a paragraph that says agent control is off by default, that `ctl_help` lists the commands, that `nergal ctl` does the same from a shell, and that a destructive command waits for the user.

#### Scenario: Tool list holds the two tools

- **WHEN** a client sends `tools/list`
- **THEN** the response SHALL hold `ctl` and `ctl_help` besides the other tools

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

### Requirement: get_pr_status separates a missing PR from a gh failure

`get_pr_status` SHALL answer `has_pr: false` only when `gh` reports that the branch has no pull request, or that the repository has no GitHub remote. Any other failure of the PR read (a program that does not start, a non-zero exit with another message, or an answer that is not a pull request) SHALL be a JSON-RPC error whose message holds the text `gh pr view`. A read cut by the tool timeout keeps the timeout error of that limit. A failed read of the CI checks SHALL NOT fail the tool: `checks` SHALL then be `null`. The tool description SHALL state this.

#### Scenario: A branch without a PR answers has_pr false

- **GIVEN** `gh pr view feat-x` exits 1 with stderr `no pull requests found for branch "feat-x"`
- **WHEN** the PR status of branch `feat-x` is read
- **THEN** the answer SHALL be "no PR", not an error

#### Scenario: A repository without a GitHub remote has no PR

- **GIVEN** `gh pr view feat-x` exits 1 with stderr `no git remotes found`, or with stderr that starts with `none of the git remotes configured for this repository point to a known GitHub host`
- **WHEN** the PR status of branch `feat-x` is read
- **THEN** the answer SHALL be "no PR", not an error

#### Scenario: A gh failure is an error

- **GIVEN** `gh pr view feat-x` exits 1 with stderr `HTTP 401: Bad credentials`
- **WHEN** the PR status of branch `feat-x` is read
- **THEN** the answer SHALL be an error that contains `gh pr view` and `HTTP 401: Bad credentials`

#### Scenario: A gh that does not start is an error

- **GIVEN** the `gh` program path does not exist
- **WHEN** the PR status of branch `feat-x` is read
- **THEN** the answer SHALL be an error that contains `gh pr view`

#### Scenario: An unreadable gh answer is an error

- **GIVEN** `gh pr view feat-x` exits 0 and prints `not json`
- **WHEN** the PR status of branch `feat-x` is read
- **THEN** the answer SHALL be an error that contains `gh pr view`

### Requirement: The CI checks summary counts what gh reports

The CI checks summary of a pull request SHALL count each check once: `pass` and `skipping` as passing, `fail` and `cancel` as failing, `pending` as pending. A pull request without checks SHALL give a total of 0. A `gh` failure SHALL be an error, not a summary of zeros. Checks that fail or are pending make `gh` exit non-zero; that SHALL NOT count as a `gh` failure.

#### Scenario: Checks are counted by result

- **GIVEN** `gh` reports six checks with the results `pass`, `pass`, `skipping`, `fail`, `cancel` and `pending`, and exits 1
- **WHEN** the checks of the pull request are read
- **THEN** the summary SHALL be 3 passing, 2 failing, 1 pending, total 6

#### Scenario: A pull request without checks has a total of 0

- **GIVEN** `gh pr checks 12` exits 1 with stderr `no checks reported on the 'feat-x' branch`
- **WHEN** the checks of the pull request are read
- **THEN** the summary SHALL be 0 passing, 0 failing, 0 pending, total 0

#### Scenario: A failed checks read is an error

- **GIVEN** `gh pr checks 12` exits 1 with stderr `HTTP 502: Bad Gateway` and prints nothing
- **WHEN** the checks of the pull request are read
- **THEN** the answer SHALL be an error that contains `gh pr checks` and `HTTP 502: Bad Gateway`
