## MODIFIED Requirements

### Requirement: A Codex session is revived only by its stored thread id

`request_session_resume` for a Codex session SHALL require a stored thread id (`agent_internal_session_id`). Without one it SHALL return status `not_revivable` with a hint that the session has no recorded Codex thread, and SHALL enqueue nothing. At approval, a Codex target without a stored thread id SHALL resolve as `failed` and SHALL NOT launch. Nergal SHALL NOT revive a Codex session for an agent request with `codex resume --last`.

#### Scenario: No stored thread id

- **GIVEN** inactive Codex session S whose `agent_internal_session_id` is empty
- **WHEN** an agent calls `request_session_resume` for S with message `hola`
- **THEN** the tool SHALL return status `not_revivable`, the gate SHALL hold no request for S, and no PTY SHALL be spawned

#### Scenario: Stored thread id resumes that thread

- **GIVEN** inactive Codex session S that stores thread id `0199a1b2-0000-7000-8000-000000000001`
- **WHEN** the user approves a `request_session_resume` request for S
- **THEN** S SHALL launch, after the `-c` config pairs, with args `["--no-daemon", "resume", "0199a1b2-0000-7000-8000-000000000001"]`

#### Scenario: Manual reopen without a thread id is unchanged

- **GIVEN** Codex session S without a stored thread id
- **WHEN** the user reopens S from the sidebar
- **THEN** S SHALL launch, after the `-c` config pairs, with args `["--no-daemon", "resume", "--last"]`
