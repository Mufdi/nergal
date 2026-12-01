## ADDED Requirements

### Requirement: Codex context usage comes from the last token report

The Codex rollout tail SHALL set `context_window_size` to `info.model_context_window`. It SHALL compute `context_used_pct` from `info.last_token_usage.total_tokens` with the Codex baseline of 12 000 tokens: `clamp(max(last − 12000, 0) / (window − 12000) × 100, 0, 100)`. It SHALL NOT use `info.total_token_usage`. When the window is 12 000 tokens or less, `context_used_pct` SHALL be absent.

#### Scenario: Context usage ignores the cumulative session total

- **GIVEN** a `token_count` record with `info.last_token_usage.total_tokens = 37000`, `info.total_token_usage.total_tokens = 500000` and `info.model_context_window = 112000`
- **WHEN** the tail ingests the record
- **THEN** the emitted `AgentStatus` has `context_used_pct = 25.0` and `context_window_size = 112000`

#### Scenario: Context below the baseline reads as zero

- **GIVEN** a `token_count` record with `info.last_token_usage.total_tokens = 8000` and `info.model_context_window = 112000`
- **WHEN** the tail ingests the record
- **THEN** the emitted `AgentStatus` has `context_used_pct = 0.0`

#### Scenario: A window at or below the baseline gives no percentage

- **GIVEN** a `token_count` record with `info.last_token_usage.total_tokens = 5000` and `info.model_context_window = 12000`
- **WHEN** the tail ingests the record
- **THEN** the emitted `AgentStatus` has `context_used_pct` absent and `context_window_size = 12000`

### Requirement: Codex rate limits fill the 5h and weekly cells by window length

The tail SHALL assign each `rate_limits.primary` and `rate_limits.secondary` window by its `window_minutes`, never by its position. A window within 5% of 300 minutes SHALL set `rate_5h_pct` and `rate_5h_resets_at` from its `used_percent` and `resets_at`. A window within 5% of 10080 minutes SHALL set `rate_7d_pct` and `rate_7d_resets_at`. Other windows SHALL be ignored. For an applied snapshot, a cell with no matching window SHALL be absent.

#### Scenario: Windows are matched by length, not by position

- **GIVEN** the current time is `1764000000`
- **AND** a `token_count` record whose `rate_limits` has `limit_id = "codex"`, `primary = {used_percent: 42.0, window_minutes: 10080, resets_at: 1764900000}` and `secondary = {used_percent: 7.5, window_minutes: 300, resets_at: 1764500000}`
- **WHEN** the tail ingests the record
- **THEN** the emitted `AgentStatus` has `rate_5h_pct = 7.5`, `rate_5h_resets_at = 1764500000`, `rate_7d_pct = 42.0` and `rate_7d_resets_at = 1764900000`

#### Scenario: A window of another length is ignored

- **GIVEN** the current time is `1764000000`
- **AND** the tail already ingested a `codex` snapshot that set `rate_5h_pct = 7.5`
- **AND** a new `token_count` record whose `rate_limits` has `limit_id = "codex"`, `primary = {used_percent: 30.0, window_minutes: 43200, resets_at: 1766000000}` and `secondary = null`
- **WHEN** the tail ingests the new record
- **THEN** the emitted `AgentStatus` has `rate_5h_pct`, `rate_5h_resets_at`, `rate_7d_pct` and `rate_7d_resets_at` absent

### Requirement: Only current codex rate-limit data feeds the cells

The tail SHALL apply a `rate_limits` snapshot only when its `limit_id` is absent or equals `codex`, case-insensitive. Any other snapshot SHALL leave the four rate fields unchanged. When `rate_limits` is null or missing, the four rate fields SHALL be absent. A window whose `resets_at` is at or before the current time SHALL be treated as absent, because its reset already happened.

#### Scenario: Null rate_limits leaves the rate cells empty

- **GIVEN** the current time is `1764000000`
- **AND** the tail already ingested a record that set `rate_5h_pct = 7.5` and `rate_7d_pct = 42.0`
- **AND** a new `token_count` record has `info.last_token_usage.total_tokens = 37000`, `info.model_context_window = 112000` and `rate_limits = null`
- **WHEN** the tail ingests the new record
- **THEN** the emitted `AgentStatus` has `rate_5h_pct`, `rate_5h_resets_at`, `rate_7d_pct` and `rate_7d_resets_at` absent
- **AND** `context_used_pct = 25.0`

#### Scenario: A non-codex limit snapshot keeps the codex values

- **GIVEN** the current time is `1764000000`
- **AND** the tail already ingested a record that set `rate_5h_pct = 7.5` from a snapshot with `limit_id = "codex"`
- **AND** a new `token_count` record has `rate_limits.limit_id = "codex_other"` and `rate_limits.primary = {used_percent: 90.0, window_minutes: 300, resets_at: 1764600000}`
- **WHEN** the tail ingests the new record
- **THEN** the emitted `AgentStatus` keeps `rate_5h_pct = 7.5`

#### Scenario: A window whose reset already passed is absent

- **GIVEN** the current time is `1764000000`
- **AND** a `token_count` record whose `rate_limits` has `limit_id = "codex"`, `primary = {used_percent: 80.0, window_minutes: 300, resets_at: 1763990000}` and `secondary = {used_percent: 42.0, window_minutes: 10080, resets_at: 1764900000}`
- **WHEN** the tail ingests the record, as happens when a resumed session replays an old rollout
- **THEN** the emitted `AgentStatus` has `rate_5h_pct` and `rate_5h_resets_at` absent
- **AND** `rate_7d_pct = 42.0` and `rate_7d_resets_at = 1764900000`

### Requirement: Token report parts are read independently

For each rollout `event_msg` record whose `payload.type` is `token_count`, the tail SHALL emit one `HookEvent::AgentStatus` with `agent_id = "codex"`. It SHALL read `payload.info` and `payload.rate_limits` independently. A null or missing `info` SHALL NOT discard `rate_limits`, and the reverse. When `info` is null or missing, `context_used_pct` and `context_window_size` SHALL keep their values from earlier records of the same rollout.

#### Scenario: A rate-limit-only record updates the rate cells and keeps the context

- **GIVEN** the current time is `1764000000`
- **AND** the tail already ingested a record that set `context_used_pct = 25.0` and `context_window_size = 112000`
- **AND** a new `token_count` record has `info = null` and `rate_limits.primary = {used_percent: 12.0, window_minutes: 300, resets_at: 1764500000}`
- **WHEN** the tail ingests the new record
- **THEN** it emits an `AgentStatus` with `rate_5h_pct = 12.0`, `rate_5h_resets_at = 1764500000`, `context_used_pct = 25.0` and `context_window_size = 112000`

#### Scenario: A record without an info key still emits the rate cells

- **GIVEN** the current time is `1764000000`
- **AND** a `token_count` record whose payload has no `info` key and has `rate_limits.secondary = {used_percent: 42.0, window_minutes: 10080, resets_at: 1764900000}`
- **WHEN** the tail ingests the record
- **THEN** it emits an `AgentStatus` with `rate_7d_pct = 42.0` and `rate_7d_resets_at = 1764900000`
