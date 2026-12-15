## MODIFIED Requirements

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
