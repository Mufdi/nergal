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

The system SHALL identify a caller by the `NERGAL_SESSION_ID` (and `CLAUDE_CODE_SESSION_ID`) it reports, validated against the daemon's live session registry (the live set of `session-directory`, not the adapter cache). Identity is cooperative (the env value is trusted within the uid boundary, not adversarially authenticated). An id that does not match a live session SHALL leave the caller unidentified. Identity SHALL be re-validated lazily on each tool call to survive a connect-before-register race, and the binding SHALL be torn down on disconnect.

#### Scenario: Valid env id resolves

- **WHEN** a shim reports a `NERGAL_SESSION_ID` that matches a live session in the registry
- **THEN** the daemon SHALL bind the connection to that session

#### Scenario: Unknown id is unidentified

- **WHEN** a shim reports an id that matches no live session
- **THEN** the caller SHALL be unidentified (null `whoami`)

#### Scenario: Connect-before-register resolves lazily

- **WHEN** a shim connects before its session is registered and is initially unidentified
- **THEN** a later tool call SHALL re-validate and bind the session once the registry knows the id

#### Scenario: Teardown on disconnect

- **WHEN** a shim disconnects (peer close)
- **THEN** the daemon SHALL drop the connection→session binding and any associated side-map entries

#### Scenario: A killed session's id is unidentified

- **GIVEN** session S had its agent PTY killed, but S is still in the adapter cache
- **WHEN** a shim reports `NERGAL_SESSION_ID=S`, or a `CLAUDE_CODE_SESSION_ID` that maps to S
- **THEN** the caller SHALL be unidentified (null `whoami`)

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
| `whoami`, `list_sessions`, `search_sessions`, `list_threads`, `get_worktree_request_status`, `list_tracker_tasks`, `get_tracker_task`, `get_git_status` | true | absent | false |
| `get_session`, `get_pr_status` | true | absent | true |
| `send_to_session`, `read_messages`, `create_worktree_session`, `request_session_resume`, `cancel_worktree_request` | false | false | false |

A new tool added to the registry SHALL declare its annotations in the same change that adds it.

#### Scenario: tools/list carries the annotations

- **WHEN** a client sends `tools/list` to the daemon
- **THEN** each of the 15 tools in the response has an `annotations` object equal to its row in the table above, with no other keys

#### Scenario: the degraded shim returns the same annotations

- **WHEN** the stdio shim answers `tools/list` while the daemon is unreachable
- **THEN** every tool entry, `annotations` included, equals the daemon's `tools/list` entry for the same tool

#### Scenario: no tool is left unclassified

- **WHEN** the registry is enumerated
- **THEN** every tool name appears in exactly one row of the table above, and no tool entry lacks `annotations`

#### Scenario: no tool needs Codex approval in auto mode

- **WHEN** Codex's `auto` tool-approval rule is applied to each tool's annotations (approval needed unless `readOnlyHint` is true, or both `destructiveHint` and `openWorldHint` are present and false)
- **THEN** no Nergal tool needs approval

#### Scenario: Codex runs state-changing tools without an approval prompt

- **WHEN** a new Codex 0.171 session launched by Nergal with the "Accept edits" preset (`--ask-for-approval never`), with the MCP server and cross-session messaging enabled, calls `send_to_session`, `read_messages`, `create_worktree_session`, `cancel_worktree_request` and `request_session_resume`
- **THEN** every call returns its normal result, and Codex reports no `MCP tool call requires approval` error
