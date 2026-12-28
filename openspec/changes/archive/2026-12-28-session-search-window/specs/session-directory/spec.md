## ADDED Requirements

### Requirement: get_session looks further back on request

`get_session` SHALL accept an optional `days_back` argument with the values, the refusal and the window of `search_sessions`. An ended session inside that window SHALL be returned, and a dirty one SHALL start summary generation as for a recent session. When its transcript file is gone, the call SHALL still succeed with the stored summary, or null, and no new summary SHALL be stored. The tool text SHALL tell the agent to pass the `days_back` that found the session.

#### Scenario: get_session reads an older session on request

- **GIVEN** a history window of 7 days and a session `s1`, ended 30 days ago, without a summary, whose transcript file is gone
- **WHEN** an agent calls `get_session` for `s1` without `days_back`, and then with `days_back` 60
- **THEN** the first call fails as it does today
- **AND** the second returns `s1` with `is_live` false and a null `summary`, and requests its summary
- **AND** with a history window of 0, the call with `days_back` 60 fails too

#### Scenario: get_session refuses a bad days_back

- **WHEN** an agent calls the `get_session` tool with `days_back` 0, -1, 366, 1.5 or `"30"`
- **THEN** each call fails with `` `days_back` must be an integer from 1 to 365 ``
