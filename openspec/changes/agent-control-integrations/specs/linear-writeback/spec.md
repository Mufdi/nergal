## ADDED Requirements

### Requirement: Agent control replaces the closure token with one confirmation

When an agent posts a comment or closes out an issue through `nergal ctl` (`linear.comment`, `linear.close-out`), the human closure token step SHALL be replaced by the destructive-command confirmation of agent control. With free mode off, the one-click dialog SHALL be the only human step, and the write SHALL NOT run before the user clicks "Allow". With free mode on, the write SHALL run with no dialog. The backend SHALL request and spend the token inside the one call, with the same validation, comment sanitizing, write order and result as the human flow, and SHALL NOT return the token to the caller. The Tauri commands `linear_request_comment_token`, `linear_request_closure_token` and `linear_execute_gated_write` and the Linear MCP read tools SHALL keep their behavior: the structural token boundary still applies to every path that is not `nergal ctl` with agent control on.

#### Scenario: One dialog replaces the token

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl linear.comment issue=FRI-1 text="ok"` and the user clicks "Allow"
- **THEN** one comment SHALL be posted, the user SHALL have seen exactly one dialog, and the result SHALL hold no token

#### Scenario: Agent control off blocks the write

- **GIVEN** agent control is off
- **WHEN** an agent runs `nergal ctl linear.comment issue=FRI-1 text="ok"`
- **THEN** the error reason SHALL be `agent_control_disabled` and nothing SHALL be posted

#### Scenario: A token is still needed outside ctl

- **WHEN** code calls `linear_execute_gated_write` with a token that was never issued
- **THEN** the system SHALL refuse the write
