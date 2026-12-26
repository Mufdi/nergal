## MODIFIED Requirements

### Requirement: Events of another agent are dropped before processing

In `handle_hook_line`, before `process_event`, the server SHALL drop an event whose `nergal_agent` tag differs from the `agent_id` of the session row. The pure helper `is_foreign_agent_event(tag: Option<&str>, session_agent: Option<&str>) -> bool` SHALL return `true` only when both values exist and differ. A dropped event SHALL NOT emit `hook:event`, record a conversation id, update turn state, run the session-end cleanup, disarm the session, or trigger a cross-session drain. A Codex run nested inside a Codex session cannot be told apart and is an accepted limit.

#### Scenario: Helper truth table

- **WHEN** `is_foreign_agent_event` runs with `(Some("codex"), Some("claude-code"))`, `(Some("codex"), Some("codex"))`, `(None, Some("claude-code"))` and `(Some("codex"), None)`
- **THEN** it SHALL return `true`, `false`, `false` and `false`

#### Scenario: A foreign-agent event emits no hook:event

- **GIVEN** a session row with `agent_id` `claude-code` and a `stop` event tagged `nergal_agent: codex`
- **WHEN** the server handles the line
- **THEN** no `hook:event` SHALL be emitted and the session's idle state SHALL be unchanged

#### Scenario: A nested SessionEnd does not finalize or disarm the session

- **GIVEN** a session row with `agent_id` `claude-code` and a `session_end` event tagged `nergal_agent: codex`
- **WHEN** the server handles the line
- **THEN** the session-end cleanup SHALL NOT run and its turn-end owner SHALL NOT be disarmed

#### Scenario: A nested SessionStart opens no log entry

- **GIVEN** a session row with `agent_id` `claude-code` and a `session_start` event tagged `nergal_agent: codex`
- **WHEN** the server handles the line
- **THEN** no conversation id SHALL be recorded
