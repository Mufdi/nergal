# codex-adapter Specification

## Purpose
TBD - created by archiving change codex-adapter. Update Purpose after archive.

## Requirements

### Requirement: Codex adapter implements AgentAdapter via FileHooks transport

The system SHALL ship a `CodexAdapter` in `src-tauri/src/agents/codex/mod.rs` that implements `AgentAdapter` and declares `Transport::FileHooks { settings_path: ~/.codex/hooks.json, hook_event_names: [...] }`. The adapter SHALL reuse the foundation's Unix socket and dispatch infrastructure — no new transport machinery.

#### Scenario: Adapter declares FileHooks transport with Codex paths

- **WHEN** `CodexAdapter::transport()` is called
- **THEN** it SHALL return `Transport::FileHooks { settings_path: PathBuf::from("~/.codex/hooks.json"), hook_event_names: ["SessionStart", "SessionEnd", "PreToolUse", "PostToolUse", "PermissionRequest", "UserPromptSubmit", "Stop"] }`

#### Scenario: Hook event arrives via shared Unix socket

- **WHEN** Codex fires a hook (e.g., `PreToolUse`) configured by `setup_agent('codex')`
- **AND** the hook command is `nergal hook send pre-tool --agent codex`
- **THEN** the existing `/tmp/nergal.sock` server SHALL receive the JSON payload
- **AND** the foundation's dispatcher SHALL resolve `agent_id == 'codex'` from the `nergal_session_id` and route the parse step to `CodexAdapter`

### Requirement: setup_agent('codex') writes hooks.json with nergal entries

The system SHALL provide `setup_agent('codex')` that writes `~/.codex/hooks.json` with the nergal hook entries listed in design.md. Existing non-nergal hook entries SHALL be preserved (conservative merge). The merge SHALL NOT panic on a malformed existing file: when the top-level `"hooks"` key is present but holds a non-object value (e.g. an array, string, or number), the runner SHALL overwrite it with a fresh empty object and continue, rather than unwrapping a `None`.

#### Scenario: Setup on fresh Codex install

- **WHEN** `setup_agent('codex')` runs and `~/.codex/hooks.json` does not exist
- **THEN** the file SHALL be created with the full set of nergal hook entries

#### Scenario: Setup with existing user hooks

- **WHEN** `setup_agent('codex')` runs and `~/.codex/hooks.json` contains user-defined hooks under `PostToolUse` that are not nergal's
- **THEN** the nergal entries SHALL be added alongside without removing the user's
- **AND** any obsolete nergal entries from older versions SHALL be cleaned

#### Scenario: Malformed top-level hooks value is normalized

- **GIVEN** `~/.codex/hooks.json` parses to an object whose `"hooks"` key holds a non-object value (e.g. `{"hooks": []}`)
- **WHEN** `merge_nergal_entries` runs
- **THEN** it SHALL NOT panic
- **AND** the non-object `"hooks"` value SHALL be replaced with a fresh empty object
- **AND** the resulting document SHALL contain the canonical nergal entries under `hooks.<event>` for every supported event

### Requirement: Codex adapter capabilities exclude plan review

`CodexAdapter::capabilities()` SHALL declare at minimum: `ASK_USER_BLOCKING`, `TOOL_CALL_EVENTS`, `STRUCTURED_TRANSCRIPT`, `SESSION_RESUME`. The flags `RAW_COST_PER_MESSAGE`, `TASK_LIST`, and `ANNOTATIONS_INJECT` SHALL be set based on empirical schema mapping during the spike. The flag `PLAN_REVIEW` SHALL NOT be declared.

#### Scenario: Plan panel hidden for Codex

- **WHEN** the active session's `agent_id == 'codex'`
- **THEN** `<PlanPanel>` SHALL return null (per foundation capability gating)
- **AND** `submit_plan_decision` on this adapter SHALL return `Err(NotSupported(PLAN_REVIEW))`

### Requirement: PermissionRequest mapped to ask:user backend event

When Codex's `PermissionRequest` hook fires and `nergal hook ask-user --agent codex` is invoked, the adapter SHALL translate the payload into a backend `ask:user` event consumed by the existing AskUserModal frontend.

#### Scenario: PermissionRequest becomes ask:user

- **WHEN** Codex fires PermissionRequest with payload `{ session_id, tool_name, tool_input: {...}, ... }`
- **THEN** the adapter SHALL emit `ask:user` with `{ session_id, decision_path: <fifo>, prompt: <derived from tool_name + tool_input>, options: ["allow", "deny"] }`
- **AND** the AskUserModal SHALL render with the prompt and the two-option choice

#### Scenario: User submits decision; FIFO unblocks Codex hook

- **WHEN** the user submits "allow" via AskUserModal for a Codex session
- **THEN** the frontend SHALL invoke `submit_ask_answer(session_id, { permissionDecision: "allow" })`
- **AND** the adapter SHALL write the response JSON to `/tmp/nergal-ask-<pid>.fifo`
- **AND** the blocked `nergal hook ask-user` subprocess SHALL output the response JSON to stdout, which Codex consumes as the hook return value

### Requirement: Auto-detection scans Codex filesystem markers

`CodexAdapter::detect()` SHALL return `installed: true` if `~/.codex/` directory exists OR `codex` is on PATH. Detection result SHALL include a `trusted_for_project: Option<bool>` field reflecting whether Codex trusts the active project (best-effort heuristic).

#### Scenario: Codex installed but not trusted for current project

- **WHEN** `codex` is on PATH and `~/.codex/` exists
- **AND** the active project does not have a Codex trust marker
- **THEN** `detect()` returns `installed: true` with `trusted_for_project: Some(false)`
- **AND** the frontend SHALL render a banner in the Codex session row indicating trust is required

### Requirement: Cost capture follows foundation Decision 6

If the rollout schema includes per-message token usage fields (confirmed in spike), `CodexAdapter::parse_transcript_line()` SHALL emit `Cost(RawCost { ... })` events. USD calculation SHALL NOT happen in this adapter. If cache token fields are absent (OpenAI APIs may not report them in the same shape as Anthropic), they SHALL default to 0 in `RawCost`.

#### Scenario: Rollout entry with usage fields

- **WHEN** a rollout line contains `{"type": "message", "role": "assistant", "content": "...", "usage": {"prompt_tokens": 1234, "completion_tokens": 567, "total_tokens": 1801}}`
- **AND** the spike confirmed this shape exists
- **THEN** the parser SHALL emit `TranscriptEvent::Cost(RawCost { input_tokens: 1234, output_tokens: 567, cache_read_tokens: 0, cache_write_tokens: 0, model_id: <from elsewhere or None> })`

### Requirement: Trust-gate banner surfaces in Codex session UI

For Codex sessions in projects where the trust-gate has not been satisfied, the nergal UI SHALL display a banner (e.g., in the SessionRow or top of the workspace) instructing the user to run `codex trust` from a terminal in the project.

#### Scenario: Banner visible until trust granted

- **WHEN** a Codex session is created in a project where `detect()` reported `trusted_for_project: Some(false)`
- **THEN** a banner SHALL render in the session view: "Codex requires trust for this project. Run `codex trust` from a terminal in this project, then rescan agents."
- **AND** the banner SHALL include a "Rescan" button that re-runs detection

#### Scenario: Trust auto-detected after user grants it externally

- **WHEN** the user has run `codex trust` externally
- **AND** invokes "Rescan" or `nergal rescan-agents`
- **THEN** detection SHALL update `trusted_for_project: Some(true)`
- **AND** the banner SHALL disappear

### Requirement: No plan-mode synthesis attempted

The Codex adapter SHALL NOT attempt to synthesize a plan-review flow from `PreToolUse` patterns or any other workaround. The PlanPanel is hidden via capability gating, period.

#### Scenario: Codex executes a tool that would require plan review on CC

- **WHEN** Codex executes `Edit` on a file in a session
- **THEN** the nergal UI SHALL NOT show any plan-review modal or panel
- **AND** the action SHALL flow through normal hook events (PreToolUse, PostToolUse) like any other tool call

### Requirement: codex adapter advertises and implements THEME_SYNC (limited)

The codex adapter SHALL declare `AgentCapability::THEME_SYNC` in its capabilities bitset and SHALL implement `apply_theme(palette)` such that:

1. `~/.codex/config.toml` SHALL be edited atomically to upsert `tui.theme = "<derived>"`, where `<derived>` is mapped from `palette.is_dark`. Today both branches collapse to `"monochrome"` pending a future codex CLI light-theme name.
2. Other TOML keys (`mcp_servers`, etc.) SHALL be preserved with their formatting + comments via `toml_edit`.
3. The file SHALL be created if missing, with `[tui] theme = "<derived>"` as its sole content.

The spec acknowledges a **known limitation**: codex's `tui.theme` only affects syntax-highlighting colors and requires a codex restart to take effect. The TUI canvas background does NOT change. This requirement ships to keep parity in the capability surface and to be ready when codex CLI widens its theme keys.

#### Scenario: Apply theme writes tui.theme into config.toml

- **WHEN** `apply_theme(palette)` is called
- **THEN** `~/.codex/config.toml` SHALL contain `theme = "<derived>"` under the `[tui]` table
- **AND** if `[tui]` did not exist, it SHALL be created
- **AND** the write SHALL be atomic

#### Scenario: Other config keys preserved

- **WHEN** `~/.codex/config.toml` contains an `[mcp_servers.foo]` table before `apply_theme` is called
- **THEN** the `[mcp_servers.foo]` table SHALL remain intact after the write
- **AND** comments and whitespace in unrelated lines SHALL be preserved

#### Scenario: Missing config.toml is created

- **WHEN** `~/.codex/config.toml` does not exist
- **THEN** `apply_theme` SHALL create it with the minimal `[tui]` table containing `theme = "<derived>"`

#### Scenario: Live update is NOT attempted

- **WHEN** `apply_theme` runs against active codex sessions
- **THEN** no IPC SHALL be performed to running codex processes
- **AND** the theme change applies only to subsequently spawned codex sessions
- **AND** even for those, only syntax highlighting reflects the change — the TUI background remains controlled by codex's internal defaults

### Requirement: Rollout tail holds the offset at the last terminated line

The Codex rollout tail SHALL advance its read offset only past fully newline-terminated lines. When a read ends mid-line, the partial tail SHALL remain un-consumed and be re-read complete on the next modify event; a read ending mid-UTF-8-sequence SHALL NOT discard the preceding complete lines.

#### Scenario: envelope split across two reads

- **GIVEN** a modify event fires while Codex has written only part of a rollout envelope line
- **WHEN** the tail reads, then Codex completes the line and a second read runs
- **THEN** the envelope is ingested exactly once and no status update is lost

### Requirement: Codex runs without the shared app-server daemon

When the detected Codex version supports `--no-daemon` (or the version is unknown), `CodexAdapter::spawn` SHALL pass `--no-daemon` as the first argument on every launch: a fresh launch and every resume form, with or without a permission preset. Each Codex session then hosts its own app-server, so its hooks inherit the session's PTY environment and its MCP servers are children of its own Codex process.

#### Scenario: Fresh launch carries --no-daemon

- **WHEN** `spawn` builds a fresh launch with no permission preset
- **THEN** `spec.args` SHALL equal `["--no-daemon"]` and the launch prompt SHALL stay out of `args`

#### Scenario: Resume forms carry --no-daemon

- **WHEN** `spawn` builds `resume_from` = `continue`, `resume_pick` and `abc-uuid`
- **THEN** `spec.args` SHALL equal `["--no-daemon", "resume", "--last"]`, `["--no-daemon", "resume"]` and `["--no-daemon", "resume", "abc-uuid"]`

#### Scenario: Permission presets keep their flags

- **WHEN** `spawn` builds a fresh launch with the Accept edits preset, and one with the Bypass preset
- **THEN** `spec.args` SHALL equal `["--no-daemon", "--ask-for-approval", "never", "--sandbox", "workspace-write"]` and `["--no-daemon", "--dangerously-bypass-approvals-and-sandbox"]`

#### Scenario: An older Codex gets no --no-daemon

- **WHEN** the detected Codex version is older than the first release that ships `--no-daemon`
- **THEN** `spec.args` SHALL NOT contain `--no-daemon`

### Requirement: Nergal reads whether Codex trusts its hooks

Nergal SHALL read the trust status of its own Codex hooks from `codex app-server`. The read SHALL run in the background after the agent scan, never inside `detect()`, and SHALL be killed after a timeout. Only one read SHALL run at a time; requests that arrive meanwhile SHALL fold into one rerun. The result SHALL be cached and sent to the frontend. Nergal SHALL NOT write Codex's configuration to grant trust.

#### Scenario: Codex unavailable or slow

- **WHEN** `codex app-server` is missing, exits with an error, returns no Nergal hook, or does not answer within the timeout
- **THEN** the cached status SHALL be `unknown`, the child SHALL be killed, and the agent scan SHALL complete without waiting for it

#### Scenario: Nergal never grants trust itself

- **WHEN** the read finds a Nergal hook that needs attention
- **THEN** Nergal SHALL NOT call `config/batchWrite` or edit any Codex configuration file

### Requirement: The hook-trust result reflects the state of Nergal's hooks

The result SHALL be `ok` when the busy-signal hooks (`UserPromptSubmit`, `PreToolUse`, `Stop`) are present, trusted and enabled; `needs_attention` when a Nergal hook is untrusted or modified, or a busy-signal hook is missing or disabled; `unknown` when the read fails or lists no Nergal hook. When an app-server call reports the hooks feature as off, the result SHALL be `needs_attention`; when no call reports it, `ok` SHALL mean trusted and enabled hooks with the feature state not verified.

#### Scenario: Trusted and enabled hooks

- **WHEN** `hooks/list` returns the Nergal `user_prompt_submit`, `pre_tool_use` and `stop` hooks with `trustStatus` `trusted` and `enabled` true
- **THEN** the cached status SHALL be `ok`

#### Scenario: An untrusted, modified, disabled or missing hook

- **WHEN** `hooks/list` returns a Nergal `stop` hook with `trustStatus` `untrusted` or `modified`, or with `enabled` false, or lists no Nergal `stop` hook while listing other Nergal hooks
- **THEN** the cached status SHALL be `needs_attention`

### Requirement: Codex session shows a hook-trust notice

A Codex session view SHALL show a notice while the cached hook status is `needs_attention`, telling the user to approve and enable Nergal's hooks with `/hooks` in Codex (and to rerun Nergal's Codex setup if one is missing), with a Rescan action that refreshes the status. The notice SHALL NOT render for `ok` or `unknown`.

#### Scenario: Notice for hooks that need attention

- **WHEN** a Codex session view renders and the cached hook status is `needs_attention`
- **THEN** the notice SHALL render with a Rescan action

#### Scenario: No notice otherwise

- **WHEN** the cached hook status is `ok` or `unknown`, or the session is not a Codex session
- **THEN** the notice SHALL NOT render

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

### Requirement: Nergal stores the Codex thread id from the rollout session_meta

Nergal SHALL persist each Codex session's thread id in the session row's `agent_internal_session_id` column. The thread id SHALL be `payload.id` of the `session_meta` record (the first line) of the session's rollout, and SHALL be a valid UUID. Codex writes the rollout when the first turn starts, so the rollout tail SHALL keep looking for it while the session's event pump runs, with no fixed time limit. A thread id SHALL belong to at most one Nergal session: Nergal SHALL NOT persist a thread id that another session row already stores.

#### Scenario: A rollout created after the first turn is bound

- **GIVEN** a fresh Codex session S spawned at time T with cwd `/w`, and no rollout for it yet
- **WHEN** at T+90 s a rollout appears whose `session_meta` has `id` `0199a1b2-0000-7000-8000-000000000001`, `cwd` `/w`, timestamp T+1 s and no `parent_thread_id`
- **THEN** S's `agent_internal_session_id` SHALL be `0199a1b2-0000-7000-8000-000000000001`

#### Scenario: A thread id stored on another session is not taken

- **GIVEN** session row R stores thread id `U`, and S's tail selects the rollout whose `payload.id` is `U`
- **WHEN** the tail reports `U` for S
- **THEN** S's `agent_internal_session_id` SHALL stay unchanged and R SHALL still store `U`

#### Scenario: A malformed thread id is not stored

- **WHEN** the selected rollout's `session_meta` `payload.id` is `../x`
- **THEN** nothing SHALL be written to `agent_internal_session_id`

### Requirement: The rollout of a session is selected by launch kind

Only a root-thread rollout SHALL count: it is a user thread: its `session_meta` has no `parent_thread_id`, a `source` that is absent or a string, and a `thread_source` that is absent or `user` (subagent, review, compact and guardian threads fail one of these). Fresh launch: a root-thread rollout with the spawn cwd and a `session_meta.timestamp` not earlier than the spawn time minus 5 seconds. Resume by thread id `U`: the rollout whose `payload.id` is `U`, in any date directory. `continue` or `resume_pick`: the most recently modified root-thread rollout with the spawn cwd, modified after the spawn. On Linux, a fresh, `continue` or `resume_pick` candidate SHALL also be open in a process of the session's agent PTY tree; a candidate no such process holds SHALL be skipped, and when the open files cannot be read no fresh, `continue` or `resume_pick` candidate SHALL be selected on that attempt. Off Linux, among several fresh candidates the timestamp closest to the spawn time wins.

#### Scenario: An older conversation in the same cwd is not bound

- **GIVEN** a fresh Codex session S spawned at time T with cwd `/w`
- **WHEN** a rollout with `cwd` `/w` and `session_meta.timestamp` T-3600 s is appended at T+10 s
- **THEN** S's `agent_internal_session_id` SHALL stay empty

#### Scenario: A subagent rollout is not bound

- **GIVEN** a fresh Codex session S spawned at time T with cwd `/w`
- **WHEN** a rollout appears with `cwd` `/w`, timestamp T+20 s and `parent_thread_id` `0199a1b2-0000-7000-8000-000000000001`
- **THEN** S's `agent_internal_session_id` SHALL NOT be set from that rollout

#### Scenario: A Codex started outside the session in the same cwd is not bound

- **GIVEN** a fresh Codex session S spawned at time T with cwd `/w`, on Linux, that has not completed a turn
- **WHEN** at T+600 s a Codex process outside S's PTY tree creates and writes root-thread rollout `V` with `cwd` `/w` and timestamp T+600 s
- **THEN** S's `agent_internal_session_id` SHALL NOT be `V`

#### Scenario: A resumed session tails its own rollout

- **GIVEN** session S stores thread id `U`, and two root-thread rollouts with `cwd` `/w` exist, where `U`'s rollout has the older modification time
- **WHEN** S is resumed
- **THEN** the tail SHALL read the rollout whose `payload.id` is `U`, and S SHALL still store `U`

#### Scenario: A continued session binds the rollout it appends to

- **GIVEN** Codex session S without a stored thread id is reopened with `continue` at time T in cwd `/w`
- **WHEN** root-thread rollout `V` with `cwd` `/w` is modified at T+30 s, and another root-thread rollout with `cwd` `/w` was last modified at T-60 s
- **THEN** S's `agent_internal_session_id` SHALL be `V`

### Requirement: The rollout tail follows the session's agent PTY

Each launch of a Codex session SHALL start a rollout tail for that launch's kind, replacing a tail left by an earlier launch of the same session. A tail that has not found its rollout SHALL stop looking once the session's agent PTY is no longer live.

#### Scenario: A revive replaces the tail of the earlier launch

- **GIVEN** Codex session S was launched fresh, its tail never found a rollout, and S's PTY was closed
- **WHEN** S is launched again with `resume` and thread id `U`
- **THEN** a new tail SHALL select the rollout by thread id `U`, and the earlier tail SHALL be cancelled

#### Scenario: A closed session stops polling

- **GIVEN** a fresh Codex session S whose tail has not found a rollout
- **WHEN** S's agent PTY is closed
- **THEN** the tail SHALL stop within one polling interval and SHALL report no thread id afterwards

### Requirement: Resume invokes codex resume with the stored thread id

When a Codex session stores a thread id, its resume SHALL launch `codex resume <thread id>`.

#### Scenario: Resume invokes codex resume

- **GIVEN** Codex session S whose `agent_internal_session_id` is `0199a1b2-0000-7000-8000-000000000001`
- **WHEN** S is resumed in "continue" mode
- **THEN** `spawn(ctx)` SHALL return args `["--no-daemon", "resume", "0199a1b2-0000-7000-8000-000000000001"]`

### Requirement: Nergal finds the thread a Codex session is working in

On Linux, after each Codex root-status change of a session, Nergal SHALL determine the session's working thread. It SHALL list the rollout files held open by the processes of the session's agent PTY tree and keep root threads (a user thread: no `parent_thread_id`, `source` absent or a string, `thread_source` absent or `user`, in `session_meta`). The working thread SHALL be the one whose file was modified last. The working directory SHALL be the `cwd` of the last `turn_context` record of that file, or its `session_meta.cwd` when it has none. At most one check SHALL run per session at a time; changes that arrive meanwhile SHALL fold into one rerun.

#### Scenario: The most recently written root thread is the working thread

- **GIVEN** session S's Codex process holds rollout `A` (modified at 100) and rollout `B` (modified at 200), both root threads
- **WHEN** the check runs
- **THEN** the working thread SHALL be `B`

#### Scenario: A subagent rollout is not the working thread

- **GIVEN** session S's Codex process holds root rollout `A` (modified at 100) and a rollout with `parent_thread_id` `A` (modified at 200)
- **WHEN** the check runs
- **THEN** the working thread SHALL be `A`

#### Scenario: The working directory is the last turn's cwd

- **GIVEN** the working thread's rollout has `session_meta.cwd` `/repo/.worktrees/nergal/s1` and its last `turn_context` has `cwd` `/data/codex-worktrees/ab12/repo`
- **WHEN** the check runs
- **THEN** the working directory SHALL be `/data/codex-worktrees/ab12/repo`

### Requirement: The session shows a notice while Codex works outside its thread or worktree

The check SHALL classify the session as `other_thread` when the working thread differs from the session's stored thread id, else as `outside_worktree` when the working directory is not the session's directory (its worktree, or the workspace root for a session without one) or below it, else as `ok`. It SHALL classify `ok` when the session has no stored thread id, when no root rollout is held, when Codex's clear report or the PTY end clears the root status, or off Linux. Nergal SHALL emit `session:codex-thread` with the session id, the state and the working directory when the state changes. The Codex session view SHALL show a notice with `role="alert"` and the yellow notice style while the state is `other_thread` or `outside_worktree`, and hide it for `ok`.

#### Scenario: A turn in another thread shows the notice

- **GIVEN** Codex session S stores thread id `T1`, and the user opens thread `T2` in Codex's agents view and runs a turn there
- **WHEN** the check runs after that turn's status change
- **THEN** the state SHALL be `other_thread` and S's view SHALL show the notice for another conversation

#### Scenario: A turn outside the worktree shows the notice

- **GIVEN** Codex session S stores thread id `T1`, S's worktree is `/repo/.worktrees/nergal/s1`, and the last `turn_context.cwd` of `T1` is `/data/codex-worktrees/ab12/repo`
- **WHEN** the check runs
- **THEN** the state SHALL be `outside_worktree` and the notice SHALL name `/data/codex-worktrees/ab12/repo`

#### Scenario: A subdirectory of the worktree is not outside

- **GIVEN** S's worktree is `/repo/.worktrees/nergal/s1` and the last `turn_context.cwd` of its own thread is `/repo/.worktrees/nergal/s1/app`
- **WHEN** the check runs
- **THEN** the state SHALL be `ok`

#### Scenario: A turn back on its own thread clears the notice

- **GIVEN** S shows the `other_thread` notice
- **WHEN** the user returns to thread `T1` in its worktree and runs a turn, and the check after that turn runs
- **THEN** the state SHALL be `ok` and the notice SHALL disappear

#### Scenario: Codex exiting clears the notice

- **GIVEN** S shows a notice
- **WHEN** Codex exits and its clear report is applied, even while its process still holds the rollout
- **THEN** the state SHALL be `ok` and the notice SHALL disappear

#### Scenario: A closed and revived session starts without a notice

- **GIVEN** S showed the `other_thread` notice and its PTY was closed
- **WHEN** S is revived and its first Codex status change is checked
- **THEN** the state SHALL be `ok` and `session:codex-thread` SHALL be emitted with `ok`

#### Scenario: A read-only view of another session's conversation changes nothing

- **GIVEN** S's state is `ok`, and the user opens in Codex a conversation that another Codex process owns (Codex shows it read-only)
- **WHEN** a status change triggers the check without any write by S's Codex process to another rollout
- **THEN** the state SHALL stay `ok`

#### Scenario: No stored thread id

- **GIVEN** Codex session S has no stored thread id yet
- **WHEN** the check runs
- **THEN** the state SHALL be `ok`

#### Scenario: Only Codex sessions show it

- **WHEN** the active session is a Claude Code session, or its state is `ok`
- **THEN** the notice SHALL NOT render
