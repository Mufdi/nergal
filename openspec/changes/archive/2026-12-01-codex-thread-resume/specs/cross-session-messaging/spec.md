## ADDED Requirements

### Requirement: send_to_session says whether an inactive target can be revived

When `send_to_session` refuses an inactive target with `inactive_target`, the result SHALL carry `revivable`. `revivable` SHALL be `false` only for a Codex session without a stored thread id; then the hint SHALL say that the session has no recorded Codex thread and can only be replaced with `create_worktree_session`. Otherwise `revivable` SHALL be `true` and the hint SHALL keep pointing to `request_session_resume`. No message SHALL be stored for an inactive target.

#### Scenario: Codex target without a thread id

- **GIVEN** inactive Codex session S whose `agent_internal_session_id` is empty
- **WHEN** an agent calls `send_to_session` to S
- **THEN** the result SHALL have status `inactive_target`, `revivable` `false`, and a hint that contains `no recorded Codex thread` and `create_worktree_session`
- **AND** no cross-session message SHALL be stored for S

#### Scenario: Codex target with a thread id

- **GIVEN** inactive Codex session S that stores thread id `0199a1b2-0000-7000-8000-000000000001`
- **WHEN** an agent calls `send_to_session` to S
- **THEN** the result SHALL have status `inactive_target`, `revivable` `true`, and a hint that contains `request_session_resume`

#### Scenario: Claude Code target

- **GIVEN** inactive Claude Code session S without a stored conversation id
- **WHEN** an agent calls `send_to_session` to S
- **THEN** the result SHALL have status `inactive_target` and `revivable` `true`
