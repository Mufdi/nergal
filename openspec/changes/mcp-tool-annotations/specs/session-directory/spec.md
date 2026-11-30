## MODIFIED Requirements

### Requirement: get_session tool

The system SHALL expose a `get_session` MCP tool returning the full descriptor for one session by id, including recent activity and (when present) background tasks/crons and the AI summary. `get_session` SHALL resolve both live sessions and recently-dead sessions (within the recency window). As the sole intentional single-session read, `get_session` is the **only** tool that triggers lazy summary generation: when it resolves a dirty session (no summary, or `last_stop_at > summary.updated_at`) and no generation is in flight, it SHALL spawn generation detached and return the current (stale or null) summary without blocking. Other tools that build the same descriptor, such as `whoami`, SHALL read it without triggering generation.

#### Scenario: Inspect a specific session

- **WHEN** an agent calls `get_session` with a known live session id
- **THEN** the tool SHALL return that session's full descriptor

#### Scenario: Inspect a recently-dead session

- **WHEN** an agent calls `get_session` with the id of a session that ended within the recency window
- **THEN** the tool SHALL return its descriptor with `is_live: false`, and if dirty SHALL trigger on-demand generation from the persisted transcript without blocking the read

#### Scenario: Unknown or expired session id

- **WHEN** an agent calls `get_session` with an id that is neither live nor a recently-dead session within the window
- **THEN** the tool SHALL return a structured "session not found" error

#### Scenario: whoami does not trigger summary generation

- **WHEN** an identified agent calls `whoami` and its own session is dirty (it has a transcript marker and no summary row)
- **THEN** `whoami` SHALL return the session descriptor with the stored (null) summary and SHALL NOT trigger summary generation, while a `get_session` call for the same dirty session SHALL trigger it
