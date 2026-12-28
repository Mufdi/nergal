## ADDED Requirements

### Requirement: search_sessions looks further back on request

`search_sessions` SHALL accept an optional `days_back` argument, an integer from 1 to 365. Any other value SHALL fail as invalid parameters with the message `` `days_back` must be an integer from 1 to 365 ``. With `days_back`, the history window of the call SHALL be the larger of `days_back` and the history window setting. A setting of 0 SHALL stay 0. Without `days_back`, the call SHALL find and order the same sessions as before. The tool SHALL declare `days_back`, and its text SHALL tell the agent to search without it first.

A result of a call with `days_back` SHALL hold at most 20 sessions, `total` (the number of matches), `window_days` (the window used) and `skipped_without_summary` (visible sessions without a summary that the query did not match). The cap SHALL apply after the order. Its `note` SHALL be the note of a call without `days_back`. With a setting of 0, the note SHALL also hold `The history window is 0 (live sessions only), so days_back was ignored.`

For a call with `days_back` and an empty query, this order and this cap replace the rule that an empty query returns every visible session in directory order: the most recent activity SHALL come first. The activity time of an ended session is the end of its last turn. A running session uses the later of that time and its current activity time.

#### Scenario: A wider window finds an older session

- **GIVEN** a history window of 7 days and a session `s1`, ended 30 days ago, with the summary `Built the quake terminal`
- **WHEN** an agent calls `search_sessions` with `quake`, and then with `quake` and `days_back` 60
- **THEN** the first result list is empty, and that result has no `total` and no `window_days`
- **AND** the second result holds exactly `s1`, `total` 1, `window_days` 60 and `skipped_without_summary` 0

#### Scenario: days_back never narrows the window

- **GIVEN** a history window of 7 days and a session `s1`, ended 5 days ago, with the summary `Fixed the toast`
- **WHEN** an agent calls `search_sessions` with `toast` and `days_back` 1
- **THEN** the result holds exactly `s1` and `window_days` 7

#### Scenario: A window of 0 stays live only

- **GIVEN** a history window of 0, a live session `s1` and a session `s2` ended one hour ago, both with the summary `Fixed the toast`
- **WHEN** an agent calls `search_sessions` with `toast` and `days_back` 30
- **THEN** the result holds exactly `s1` and `window_days` 0
- **AND** its `note` holds `The history window is 0 (live sessions only), so days_back was ignored.`

#### Scenario: An out of range days_back is refused

- **WHEN** an agent calls the `search_sessions` tool with `days_back` 0, -1, 366, 1.5 or `"30"`
- **THEN** each call fails with `` `days_back` must be an integer from 1 to 365 ``

#### Scenario: A widened answer is capped and counts sessions without a summary

- **GIVEN** 25 ended sessions named `toast-01` to `toast-25` with summaries, and 3 ended sessions named `other-1` to `other-3` without a summary
- **WHEN** an agent calls `search_sessions` with `toast` and `days_back` 30
- **THEN** the result holds 20 sessions, `total` 25 and `skipped_without_summary` 3

#### Scenario: A widened empty query keeps the most recent sessions

- **GIVEN** 25 ended sessions `s01` to `s25`, created in that order, where `sN` ended its last turn (26 minus N) hours ago and its record changed N minutes ago
- **WHEN** an agent calls `search_sessions` with an empty query and `days_back` 30
- **THEN** the results are `s25`, `s24` and so on down to `s06`, and `total` is 25

#### Scenario: The tools take days_back through a call

- **GIVEN** a history window of 7 days and a session `s1`, ended 30 days ago, with the summary `Fixed the toast`
- **WHEN** an agent calls the tool `search_sessions` with `toast` and `days_back` 60, and then the tool `get_session` for `s1` with `days_back` 60
- **THEN** both return `s1`
- **AND** the tool list declares `days_back` for both tools
- **AND** the text of `search_sessions` says `Search without days_back first` and that of `get_session` says `Pass the same days_back that found the session`

### Requirement: The server instructions name the wider window

The instructions that the directory server gives to agents SHALL say that `search_sessions` and `get_session` reach older sessions with `days_back`.

#### Scenario: The instructions name days_back

- **WHEN** an agent initialises the directory server
- **THEN** one sentence of the instructions holds `days_back`, `search_sessions` and `get_session`
