## ADDED Requirements

### Requirement: Daemon socket serves agent-control requests

The MCP daemon SHALL accept the JSON-RPC method `nergal/ctl` on the same socket, with params `{"command": string, "args": object}`. The uid wall and the per-connection caller identity of this spec SHALL apply unchanged. `nergal/ctl` SHALL NOT be gated by `mcp_server_enabled`; it SHALL be gated by `agent_control.enabled` as the `agent-control` spec defines. A success SHALL return `result: {"ok": true, "result": <value>}`. A failure SHALL return `result: {"ok": false, "error": {"reason", "message", "hint"}}`, so the reason codes reach the CLI unchanged. `tools/list` SHALL NOT list `nergal/ctl`; this change adds no MCP tool.

#### Scenario: ctl works with the MCP server off

- **GIVEN** `mcp_server_enabled` is `false` and `agent_control.enabled` is `true`
- **WHEN** a same-uid client sends `nergal/ctl` with `{"command":"session.list","args":{}}`
- **THEN** the daemon SHALL return `{"ok": true, "result": [...]}`

#### Scenario: Tool list is unchanged

- **WHEN** a client sends `tools/list`
- **THEN** the response SHALL hold the same 15 tools as before this change

#### Scenario: Reason codes pass through

- **GIVEN** `agent_control.enabled` is `false`
- **WHEN** a client sends `nergal/ctl` with `{"command":"settings.get","args":{}}`
- **THEN** the response SHALL be `{"ok": false, "error": {"reason": "agent_control_disabled", ...}}` with no JSON-RPC `error` member
