# codex-adapter Specification

## Purpose
TBD - created by archiving change codex-adapter. Update Purpose after archive.

## Requirements

### Requirement: Codex adapter implements AgentAdapter via FileHooks transport

The system SHALL ship a `CodexAdapter` in `src-tauri/src/agents/codex/mod.rs` that implements `AgentAdapter` and declares `Transport::FileHooks { settings_path: <resolved hooks path>, hook_event_names: [...] }`. The resolved hooks path SHALL come from `resolve_codex_hooks_path` (`$CODEX_HOME/hooks.json` when `CODEX_HOME` is set and non-empty, otherwise `~/.codex/hooks.json`). The declared event names SHALL be the events the install registers. `PermissionRequest` is not among them: Codex supports it, but Nergal installs no blocking `ask-user` hook for Codex, and a non-blocking `send` hook could not satisfy the ask:user flow. The adapter SHALL reuse the foundation's Unix socket and dispatch infrastructure — no new transport machinery.

#### Scenario: Adapter declares FileHooks transport with Codex paths

- **WHEN** `CodexAdapter::transport()` is called
- **THEN** it SHALL return `Transport::FileHooks { settings_path: resolve_codex_hooks_path(...), hook_event_names: ["SessionStart", "SessionEnd", "PreToolUse", "PostToolUse", "UserPromptSubmit", "Stop"] }`

#### Scenario: Hook event arrives via shared Unix socket

- **WHEN** Codex fires a hook (e.g., `PreToolUse`) configured by the Codex hooks install
- **AND** the hook command is `nergal hook send pre-tool --agent codex`
- **THEN** the existing `/tmp/nergal.sock` server SHALL receive the JSON payload
- **AND** the foundation's dispatcher SHALL resolve `agent_id == 'codex'` from the `nergal_session_id` and route the parse step to `CodexAdapter`

### Requirement: setup_agent('codex') writes hooks.json with nergal entries

The system SHALL provide a Codex hooks install that merges Nergal's hook entries into `~/.codex/hooks.json`. The install SHALL run only when the user activates "Configure" in the hooks dialog. Nergal's entries SHALL be `SessionStart`, `SessionEnd`, `PreToolUse`, `PostToolUse`, `Stop` and `UserPromptSubmit`, each with matcher `"*"` and a `nergal hook send <label> --agent codex` command. `UserPromptSubmit` SHALL NOT use `inject-edits`, because that command consumes pending Claude Code plan edits. The install SHALL NOT reorder or remove existing entries other than obsolete Nergal ones. The hooks file SHALL come from the pure resolver `resolve_codex_hooks_path(codex_home: Option<OsString>, home: Option<PathBuf>)`: `$CODEX_HOME/hooks.json` when `CODEX_HOME` is set and non-empty, otherwise `~/.codex/hooks.json`. Existing non-nergal hook entries SHALL be preserved. The install SHALL NOT panic on a malformed file. The install SHALL fail with an error, leaving the file bytes unchanged, when the file is not valid JSON, its root is not an object, `hooks` is present but not an object, or a Nergal event value is not an array. When an install changes the file, the system SHALL first copy the old file to `hooks.json.bak` and then write atomically. When the merge changes nothing, the system SHALL NOT write the file or the backup. The system SHALL NOT edit Codex's `config.toml`.

#### Scenario: Setup on fresh Codex install

- **WHEN** the install runs and `hooks.json` does not exist
- **THEN** the file SHALL be created with the six Nergal events, each holding one entry with matcher `"*"`
- **AND** no `.bak` file SHALL be created

#### Scenario: Each event runs its pinned command

- **WHEN** the install writes the file
- **THEN** `SessionStart` SHALL run `nergal hook send session-start --agent codex`, `SessionEnd` `nergal hook send session-end --agent codex`, `PreToolUse` `nergal hook send pre-tool --agent codex`, `PostToolUse` `nergal hook send post-tool --agent codex`, `Stop` `nergal hook send stop --agent codex` and `UserPromptSubmit` `nergal hook send user-prompt --agent codex`
- **AND** no entry SHALL contain `inject-edits`

#### Scenario: Existing Nergal entries keep their position

- **GIVEN** `hooks.json` holds a user `Stop` entry, then the canonical Nergal `Stop` entry, then another user `Stop` entry
- **WHEN** the install runs
- **THEN** the three entries SHALL keep that order

#### Scenario: The path resolver picks CODEX_HOME

- **WHEN** `resolve_codex_hooks_path(Some("<dir>"), Some("<home>"))` runs
- **THEN** it SHALL return `<dir>/hooks.json`
- **AND** `Some("")` or `None` for `codex_home` with `Some("<home>")` SHALL return `<home>/.codex/hooks.json`
- **AND** `None` for both SHALL return no path
- **AND** transport and install SHALL both call this pure function, so no test mutates the environment

#### Scenario: Setup with existing user hooks

- **WHEN** the install runs and `hooks.json` holds a user `PostToolUse` entry with command `echo bash`
- **THEN** the user entry SHALL stay first and unchanged
- **AND** the Nergal entry SHALL be appended after it
- **AND** any obsolete Nergal entry from older versions SHALL be removed
- **AND** `hooks.json.bak` SHALL hold the previous bytes

#### Scenario: Re-running the install changes nothing

- **GIVEN** `hooks.json` is the output of a completed install
- **WHEN** the install runs again
- **THEN** the file bytes SHALL be identical
- **AND** the modification time of `hooks.json` and the absence of a new `.bak` SHALL show no write

#### Scenario: Invalid JSON is never replaced

- **GIVEN** `hooks.json` contains `{ not json`
- **WHEN** the install runs
- **THEN** the install SHALL return an error that names `hooks.json`
- **AND** the file bytes SHALL be unchanged

#### Scenario: Malformed top-level hooks value is normalized

- **GIVEN** `hooks.json` is `{"hooks": []}`
- **WHEN** the install runs
- **THEN** the old replace-with-empty-object normalization is rejected: the install SHALL NOT panic, SHALL NOT replace the value, and SHALL return an error naming `hooks`
- **AND** the file bytes SHALL be unchanged

#### Scenario: Malformed Nergal event value fails the install

- **GIVEN** `hooks.json` is `{"hooks": {"Stop": {}}}`
- **WHEN** the install runs
- **THEN** the install SHALL return an error naming `Stop`
- **AND** the file bytes SHALL be unchanged

#### Scenario: Unrelated malformed event does not block the install

- **GIVEN** `hooks.json` is `{"hooks": {"MyEvent": null}}`
- **WHEN** the install runs
- **THEN** it SHALL succeed, add the six Nergal events and keep `hooks.MyEvent` as `null`

### Requirement: Codex adapter capabilities exclude plan review

`CodexAdapter::capabilities()` SHALL declare at minimum: `ASK_USER_BLOCKING`, `TOOL_CALL_EVENTS`, `STRUCTURED_TRANSCRIPT`, `SESSION_RESUME`, `TASK_LIST`. The flags `RAW_COST_PER_MESSAGE` and `ANNOTATIONS_INJECT` SHALL be set based on empirical schema mapping during the spike. The flag `PLAN_REVIEW` SHALL NOT be declared.

#### Scenario: Plan panel hidden for Codex

- **WHEN** the active session's `agent_id == 'codex'`
- **THEN** `<PlanPanel>` SHALL return null (per foundation capability gating)
- **AND** `submit_plan_decision` on this adapter SHALL return `Err(NotSupported(PLAN_REVIEW))`

#### Scenario: Codex declares the task list capability

- **WHEN** `CodexAdapter::capabilities()` is read
- **THEN** the flags SHALL contain `TASK_LIST`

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

When the detected Codex version supports `--no-daemon` (or the version is unknown), `CodexAdapter::spawn` SHALL pass `--no-daemon` on every launch, after the `-c` config pairs and before every other argument: a fresh launch and every resume form, with or without a permission preset. Each Codex session then hosts its own app-server, so its hooks inherit the session's PTY environment and its MCP servers are children of its own Codex process.

#### Scenario: Fresh launch carries --no-daemon

- **WHEN** `spawn` builds a fresh launch with no permission preset
- **THEN** the arguments after the `-c` pairs SHALL equal `["--no-daemon"]` and the launch prompt SHALL stay out of `args`

#### Scenario: Resume forms carry --no-daemon

- **WHEN** `spawn` builds `resume_from` = `continue`, `resume_pick` and `abc-uuid`
- **THEN** the arguments after the `-c` pairs SHALL equal `["--no-daemon", "resume", "--last"]`, `["--no-daemon", "resume"]` and `["--no-daemon", "resume", "abc-uuid"]`

#### Scenario: Permission presets keep their flags

- **WHEN** `spawn` builds a fresh launch with the Accept edits preset, and one with the Bypass preset
- **THEN** the arguments after the `-c` pairs SHALL equal `["--no-daemon", "--ask-for-approval", "never", "--sandbox", "workspace-write"]` and `["--no-daemon", "--dangerously-bypass-approvals-and-sandbox"]`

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

A Codex session view SHALL show a notice while the cached hook status is `needs_attention`, telling the user to approve and enable Nergal's hooks with `/hooks` in Codex, with a Rescan action that refreshes the status. The notice copy SHALL live in one constant in `src/lib/` that tests read. The notice SHALL also tell the user that Nergal's hooks do not run when the hooks feature is off, and that `hooks = true` under `[features]` in Codex's `config.toml` turns it on. That sentence can show only when the status read reports `needs_attention`. The notice SHALL NOT render for `ok` or `unknown`.

#### Scenario: Notice for hooks that need attention

- **WHEN** a Codex session view renders and the cached hook status is `needs_attention`
- **THEN** the notice SHALL render with a Rescan action
- **AND** the notice text SHALL contain `/hooks` and `[features]`, and SHALL NOT contain `relaunch Nergal`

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
- **THEN** `spawn(ctx)` SHALL return, after the `-c` config pairs, the args `["--no-daemon", "resume", "0199a1b2-0000-7000-8000-000000000001"]`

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

### Requirement: Codex hooks status probe

The system SHALL expose a read-only command that reports the Codex hooks install state. The response SHALL contain `registered` (true when the install would change nothing), `hooks_path`, `binary_on_path`, `codex_installed` and `error` (message or null). A malformed file SHALL yield `registered: false` and a non-null `error`. The probe SHALL NOT create, modify or delete any file or directory.

#### Scenario: File absent

- **GIVEN** neither `~/.codex/` nor `hooks.json` exists
- **WHEN** the probe runs
- **THEN** `registered` SHALL be `false`
- **AND** neither the directory nor the file SHALL exist afterward

#### Scenario: Completed install

- **GIVEN** `hooks.json` is the output of a completed install
- **WHEN** the probe runs
- **THEN** `registered` SHALL be `true`

#### Scenario: One event missing

- **GIVEN** `hooks.json` is the output of a completed install without the `Stop` entry
- **WHEN** the probe runs
- **THEN** `registered` SHALL be `false`

#### Scenario: Unreadable file

- **GIVEN** `hooks.json` contains invalid JSON
- **WHEN** the probe runs
- **THEN** the response SHALL have `registered: false` and an `error` that names `hooks.json`
- **AND** the file bytes SHALL be unchanged

### Requirement: A successful Codex install refreshes the hook-trust status

After a Codex install writes or confirms the file, the system SHALL request one hook-trust refresh through the existing background read. The install SHALL be one function `install_then(path, on_success)` so tests can count `on_success` calls without a Tauri handle. The system SHALL NOT grant trust itself. The user SHALL approve the new hooks with `/hooks` in Codex.

#### Scenario: Install triggers a refresh

- **WHEN** the Codex install command returns success
- **THEN** exactly one hook-trust refresh SHALL be requested

#### Scenario: Failed install requests no refresh

- **WHEN** the Codex install command returns an error
- **THEN** no hook-trust refresh SHALL be requested

### Requirement: nergal hook send is quiet outside a Nergal session

`nergal hook send` SHALL exit with code 0 and print nothing when the hook socket does not exist, refuses the connection, or no session id is found. Invalid stdin JSON SHALL still exit non-zero. The logic SHALL live in `send_hook_event_with(socket_path, input, env_sid, ancestor_lookup) -> Result<Outcome>`; `main` SHALL only map the outcome to an exit code.

#### Scenario: No socket

- **GIVEN** `socket_path` points to a temporary path that does not exist
- **WHEN** `send_hook_event_with` receives valid JSON
- **THEN** it SHALL return the `Quiet` outcome, which `main` maps to exit code 0, and the ancestor lookup SHALL NOT be called

#### Scenario: No session id anywhere

- **GIVEN** the socket exists, `env_sid` is `None` and the ancestor lookup returns `None`
- **WHEN** `send_hook_event_with` runs
- **THEN** it SHALL return the `Quiet` outcome and send nothing

### Requirement: nergal hook send resolves the session id and the agent tag

When `NERGAL_SESSION_ID` is missing, the socket exists and the call carries an `--agent` tag (Codex), `send` SHALL read `NERGAL_SESSION_ID` (only that key) from an ancestor process. `send` SHALL copy a trailing `--agent <id>` argument into the payload as `nergal_agent`.

#### Scenario: Session id recovered from an ancestor

- **GIVEN** the socket exists, the agent tag is `codex`, `env_sid` is `None` and `ancestor_lookup("NERGAL_SESSION_ID")` returns `s1`
- **WHEN** the payload is built
- **THEN** it SHALL contain `nergal_session_id` equal to `s1`

#### Scenario: Untagged calls never walk the ancestors

- **GIVEN** the socket exists, the agent tag is `None` and `env_sid` is `None`
- **WHEN** `send_hook_event_with` runs
- **THEN** it SHALL return the `Quiet` outcome without calling the ancestor lookup

#### Scenario: Session id from the environment wins

- **GIVEN** `env_sid` is `s2`
- **WHEN** the payload is built
- **THEN** `nergal_session_id` SHALL be `s2` and the ancestor lookup SHALL NOT be called

#### Scenario: Agent tag

- **WHEN** `nergal hook send stop --agent codex` receives valid JSON
- **THEN** the payload SHALL contain `nergal_agent` equal to `codex`

### Requirement: Events of another agent are dropped before processing

In `handle_hook_line`, before `process_event`, the server SHALL drop an event whose `nergal_agent` tag differs from the `agent_id` of the session row. The pure helper `is_foreign_agent_event(tag: Option<&str>, session_agent: Option<&str>) -> bool` SHALL return `true` only when both values exist and differ. A dropped event SHALL NOT emit `hook:event`, write the session log, record a conversation id, update turn state, finalize or disarm the session, or trigger a cross-session drain. A Codex run nested inside a Codex session cannot be told apart and is an accepted limit.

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
- **THEN** the session SHALL NOT be finalized and its turn-end owner SHALL NOT be disarmed

#### Scenario: A nested SessionStart opens no log entry

- **GIVEN** a session row with `agent_id` `claude-code` and a `session_start` event tagged `nergal_agent: codex`
- **WHEN** the server handles the line
- **THEN** no session log entry SHALL be opened and no conversation id SHALL be recorded

### Requirement: The Stop notification names the agent

The frontend SHALL title the stop notification from the session's agent through a pure helper `stopNotificationTitle(agentId)`.

#### Scenario: Title per agent

- **WHEN** `stopNotificationTitle` runs with `codex`, `claude-code` and `undefined`
- **THEN** it SHALL return `Codex stopped`, `Claude stopped` and `Claude stopped`

### Requirement: A fresh Codex session is renamed after its first completed turn

Codex has no launch flag for the session name. After a FRESH Codex launch, Nergal SHALL send `/rename <session name>` into the session's PTY through the same idle-delivery path that wakes an idle session for cross-session messages: a bracketed paste, then a submit after a settle, guarded by the per-session in-flight marker so at most one paste happens per idle transition. The rename SHALL be eligible only after the session completes its first turn (the Codex `Stop` hook of that launch). Nergal SHALL read the name from the session row when it sends, and SHALL strip control characters and surrounding whitespace first. An empty name sends nothing.

Nergal SHALL send only when the user's input box is empty, approximated as: the last input Nergal forwarded to that PTY ended with Enter (`\r`), or nothing was forwarded since launch. A keystroke other than a bare Enter counts as an edit, a lone modifier key changes nothing, a paste counts as an edit, and a raw write counts as Enter only when its last byte is `\r`. Alt-screen scroll counts as an edit only when the terminal has mouse reporting off, because only then does a wheel tick reach the agent as Up or Down keys, which can recall history into the input box; with mouse reporting on the wheel reaches the agent as a mouse report and changes nothing. A mouse button press never counts as an edit: it writes a mouse report or nothing, never text. A click that makes the agent insert text by itself (picking a suggestion) is not seen; this is an accepted limit. Enter that accepts a completion popup counts as Enter; this is an accepted limit.

When the rename is not eligible at a `Stop` (draft not empty, session not ready, another paste in flight), it stays pending and the next `Stop` retries. A failed submit also stays pending. The rename is complete only on a confirmed submit. Closing the PTY removes the pending rename, and a relaunch arms a new one that needs its own first `Stop`. A manual rename through `rename_session` removes the pending rename. For a live Codex session the backend `rename_session` also delivers `/rename <name>` through the same path (paste, then a separate settled submit, same readiness, draft and in-flight guards); when a guard fails, the manual rename becomes the pending rename, replaces any pending launch rename, and the next eligible `Stop` delivers it. A resume arms the rename only when `codex_rename_pending` is set; the flag is stored in the database, set by a manual rename of a Codex session that is not live or whose live delivery is blocked, cleared by a confirmed submit, and kept by a failed submit, a blocked drain and a teardown. When Codex does not trust Nergal's hooks, no `Stop` arrives and no rename happens; this is accepted.

#### Scenario: Rename after the first Stop with an empty draft

- **GIVEN** a fresh Codex launch of a session named `fix login`, and the last forwarded input was Enter
- **WHEN** the first `Stop` arrives
- **THEN** Nergal SHALL paste `/rename fix login` into the PTY and submit it after the settle through the idle-delivery path
- **AND** after the submit is confirmed the rename SHALL no longer be pending

#### Scenario: Deferred while the draft is dirty

- **GIVEN** a fresh Codex launch, and the user typed `abc` after their last Enter
- **WHEN** the first `Stop` arrives
- **THEN** Nergal SHALL NOT write anything to the PTY
- **AND** the rename SHALL stay pending

#### Scenario: Retried at the next Stop

- **GIVEN** the rename is pending because the draft was dirty
- **WHEN** the user presses Enter, and a second `Stop` arrives
- **THEN** Nergal SHALL send the rename at that second `Stop`

#### Scenario: Not sent before the first Stop

- **GIVEN** a fresh Codex launch with an empty draft
- **WHEN** the rename drain runs from a source other than a `Stop` of this launch, such as a readiness poll
- **THEN** Nergal SHALL NOT write a rename to the PTY

#### Scenario: Not sent on resume unless a rename is pending

- **GIVEN** a Codex session whose `codex_rename_pending` flag is not set
- **WHEN** it launches with `resume_from` set, and a `Stop` arrives
- **THEN** Nergal SHALL NOT write a rename to the PTY

#### Scenario: A resume with a pending rename arms it

- **GIVEN** a Codex session whose `codex_rename_pending` flag is set and whose stored name is `later`
- **WHEN** it launches with a resume of its own thread, and the first `Stop` arrives with an empty draft
- **THEN** Nergal SHALL paste `/rename later` and submit it through the idle-delivery path, with the same guards as a fresh launch

#### Scenario: Renaming a Codex session that is not live marks the rename pending

- **GIVEN** a Codex session with no live PTY
- **WHEN** the user renames it to `new name`
- **THEN** the stored name SHALL change and `codex_rename_pending` SHALL be set
- **AND** Nergal SHALL NOT paste anything

#### Scenario: A blocked rename of a live Codex session is also pending in the database

- **GIVEN** a live Codex session whose draft is not empty
- **WHEN** the user renames it to `later`
- **THEN** the in-memory pending rename SHALL exist and `codex_rename_pending` SHALL be set, so a Nergal restart keeps it

#### Scenario: A confirmed delivery clears the pending flag

- **GIVEN** `codex_rename_pending` is set and the rename was pasted
- **WHEN** the submit is confirmed and no newer rename was armed during the settle
- **THEN** `codex_rename_pending` SHALL be cleared

#### Scenario: A failed submit, a blocked drain or a teardown keeps the pending flag

- **GIVEN** `codex_rename_pending` is set
- **WHEN** the submit fails, or the drain is blocked by a dirty draft, or the session's PTY is closed
- **THEN** `codex_rename_pending` SHALL stay set

#### Scenario: A later manual rename while pending keeps it pending with the latest name

- **GIVEN** a Codex session that is not live and was renamed to `first`
- **WHEN** the user renames it to `second`, then resumes it and the first `Stop` arrives
- **THEN** `codex_rename_pending` SHALL be set after the second rename
- **AND** Nergal SHALL paste `/rename second`

#### Scenario: A resume that fell back to a fresh launch with a pending rename

- **GIVEN** `codex_rename_pending` is set and a resume request resolved to no thread id
- **WHEN** the launch is decided
- **THEN** the arm decision for a resume SHALL be false

#### Scenario: Claude Code sessions never set the flag

- **GIVEN** a Claude Code session that is not live
- **WHEN** the user renames it
- **THEN** `codex_rename_pending` SHALL stay unset

#### Scenario: Sent at most once

- **GIVEN** the rename was sent at the first `Stop`
- **WHEN** a second and a third `Stop` arrive with an empty draft
- **THEN** Nergal SHALL NOT send another rename

#### Scenario: A relaunch of the same session re-arms

- **GIVEN** a Codex session whose rename was sent, and whose PTY then closed
- **WHEN** the user starts it fresh again
- **THEN** the rename SHALL be armed again and wait for the first `Stop` of the new launch

#### Scenario: Draft state follows the last input

- **WHEN** the forwarded inputs are, in order, `a`, `b`, a bare Enter, then Shift+Enter
- **THEN** after the bare Enter the draft SHALL be empty
- **AND** after Shift+Enter the draft SHALL be dirty

#### Scenario: Lone modifier keys do not dirty the draft

- **GIVEN** the draft is empty
- **WHEN** a lone Shift keydown is forwarded
- **THEN** the draft SHALL stay empty

#### Scenario: Nergal's own pastes follow the same rule

- **WHEN** Nergal pastes text without submit, then writes a lone `\r`
- **THEN** the draft SHALL be dirty after the paste and empty after the `\r`

#### Scenario: Scroll and mouse writes dirty the draft

- **GIVEN** the draft is empty, the terminal is on the alt screen, mouse reporting is off and application cursor keys are off
- **WHEN** a wheel tick up is forwarded
- **THEN** every byte the PTY receives SHALL be part of an Up key `ESC [ A`, and the draft SHALL be dirty

#### Scenario: Wheel and click with mouse reporting on keep the draft empty

- **GIVEN** the draft is empty, the terminal is on the alt screen and mouse reporting is on with SGR encoding
- **WHEN** a wheel tick up at column 10, row 5 is forwarded, then a left button press at the same cell
- **THEN** the PTY SHALL receive `ESC [ < 64 ; 11 ; 6 M` for the wheel and `ESC [ < 0 ; 11 ; 6 M` for the click, and the draft SHALL stay empty after each

#### Scenario: A dirty draft stays dirty after a click

- **GIVEN** the user typed `abc` after their last Enter and mouse reporting is on
- **WHEN** a left button press is forwarded
- **THEN** the draft SHALL still be dirty

#### Scenario: Mouse without reporting does not dirty the draft

- **GIVEN** the draft is empty and mouse reporting is off
- **WHEN** a mouse button press and a mouse move are forwarded
- **THEN** the draft SHALL stay empty

#### Scenario: Deferred when another paste is in flight

- **GIVEN** the rename is eligible, and a cross-session or worktree-outcome wake holds the in-flight marker for the session
- **WHEN** the `Stop` handler runs the rename drain
- **THEN** Nergal SHALL NOT paste the rename
- **AND** the rename SHALL stay pending

#### Scenario: Deferred when the session is not ready for a wake

- **GIVEN** the rename is eligible and `ready_for_wake` is false
- **WHEN** the `Stop` handler runs the rename drain
- **THEN** Nergal SHALL NOT paste the rename and it SHALL stay pending

#### Scenario: A failed submit stays pending

- **GIVEN** the rename was pasted
- **WHEN** the deferred submit fails
- **THEN** the in-flight marker SHALL be cleared and the rename SHALL stay pending for the next `Stop`

#### Scenario: A teardown removes the pending rename

- **GIVEN** the rename is pending for PTY `p1`
- **WHEN** the session's PTY is closed and the session is started fresh again as PTY `p2`
- **THEN** only the new arm for `p2` SHALL exist, and it SHALL need its own first `Stop`

#### Scenario: A manual rename removes the pending rename

- **GIVEN** the rename is pending
- **WHEN** the backend `rename_session` command runs for that session
- **THEN** the rename SHALL no longer be pending

#### Scenario: Untrusted hooks give no rename (walk only)

- **GIVEN** Codex does not trust Nergal's hooks
- **WHEN** the session completes turns
- **THEN** no `Stop` arrives and Nergal SHALL NOT paste a rename

#### Scenario: Manual rename of a live Codex session uses paste plus a separate submit

- **GIVEN** a live, idle Codex session with an empty draft and no paste in flight
- **WHEN** the user renames it to `new name` in the sidebar
- **THEN** the stored name SHALL change to `new name`
- **AND** Nergal SHALL paste `/rename new name` and submit it after the settle through the idle-delivery path
- **AND** the frontend SHALL NOT write `/rename new name\r` as one raw write

#### Scenario: A manual Codex rename that cannot be delivered becomes pending

- **GIVEN** a live Codex session whose draft is not empty, or whose paste marker is held, with a launch rename still pending
- **WHEN** the user renames it to `later` in the sidebar
- **THEN** the stored name SHALL change and Nergal SHALL NOT paste anything now
- **AND** a single pending rename SHALL exist, replacing the launch rename
- **AND** at the next `Stop` with an empty draft, no paste in flight and a ready session, Nergal SHALL paste `/rename later` and submit it

#### Scenario: Claude Code manual rename is unchanged

- **WHEN** the user renames a live Claude Code session in the sidebar
- **THEN** the frontend SHALL write `/rename <name>\r` as it does today

### Requirement: Codex update_plan fills the session task list

The system SHALL treat each PostToolUse hook event with `tool_name` `update_plan` from a Codex session as a full replacement of that session's task list. Each plan step SHALL become one task, in plan order. The step text SHALL be the task subject. The step status SHALL map `pending`, `in_progress` and `completed` to the task statuses of the same name. The `explanation` field SHALL be ignored. A step that no longer appears in the new plan SHALL be removed from the list. A step the user deleted SHALL stay hidden while the plan still contains it. A user-deleted step that the plan drops SHALL be forgotten, so it can return in a later plan. The system SHALL NOT apply this behavior to sessions whose agent is not Codex, nor to events whose payload carries an `agent_id` (sub-agent events). A `plan` array that is non-empty but has no valid step SHALL change nothing. Only an empty `plan` array SHALL clear the list. Identical step text SHALL be compared after trimming.

Task ids SHALL be derived from the session id, the step text and the occurrence count of identical text in the same plan. A status change SHALL keep the id of the step. A change of step text SHALL produce a new id.

#### Scenario: Plan replaces the task list

- **GIVEN** Codex session S with no tasks
- **WHEN** PostToolUse arrives with `tool_name` `update_plan` and `plan` `[{"step":"Read code","status":"completed"},{"step":"Write test","status":"in_progress"},{"step":"Fix bug","status":"pending"}]`
- **THEN** S SHALL have three tasks with subjects "Read code", "Write test", "Fix bug" in that order
- **AND** their statuses SHALL be completed, in_progress and pending
- **AND** (walk only) `tasks:update` SHALL be emitted for S with those three tasks

#### Scenario: A status change keeps the task identity

- **GIVEN** S has the three tasks above
- **WHEN** a second `update_plan` arrives with "Write test" `completed` and "Fix bug" `in_progress`
- **THEN** the task ids of the three steps SHALL equal their ids from the first call
- **AND** the statuses SHALL be completed, completed and in_progress

#### Scenario: A dropped step is removed

- **GIVEN** S has tasks "Read code", "Write test", "Fix bug"
- **WHEN** `update_plan` arrives with only "Read code" and "Write test"
- **THEN** S SHALL show two tasks
- **AND** "Fix bug" SHALL NOT appear in `get_visible_tasks` for S

#### Scenario: A reworded step becomes a new task

- **GIVEN** S has the task "Fix bug" with id I
- **WHEN** `update_plan` arrives with "Fix the login bug" at the same position
- **THEN** S SHALL show "Fix the login bug" with an id different from I
- **AND** the task with id I SHALL be gone

#### Scenario: Identical step text gets distinct ids

- **WHEN** `update_plan` arrives with two steps both named "Run tests"
- **THEN** S SHALL show two tasks with distinct ids

#### Scenario: A step deleted by the user stays hidden

- **GIVEN** S shows "Fix bug" and the user deletes it from the Tasks panel
- **WHEN** a later `update_plan` still contains "Fix bug"
- **THEN** "Fix bug" SHALL NOT reappear in the Tasks panel

#### Scenario: A deleted step that the plan drops can return

- **GIVEN** the user deleted "Fix bug" and a later `update_plan` dropped it
- **WHEN** a further `update_plan` contains "Fix bug" again
- **THEN** "Fix bug" SHALL appear in the Tasks panel

#### Scenario: Whitespace around step text does not split identity

- **WHEN** `update_plan` arrives with steps "Run tests" and " Run tests " in one plan
- **THEN** the two tasks SHALL get occurrence indexes 0 and 1 of the same trimmed text and distinct ids

#### Scenario: A plan with no valid step changes nothing

- **GIVEN** S has two tasks
- **WHEN** `update_plan` arrives with `plan` `[{"status":"pending"}]`
- **THEN** S SHALL keep its two tasks

#### Scenario: An empty plan clears the list

- **GIVEN** S has two tasks
- **WHEN** `update_plan` arrives with `plan` `[]`
- **THEN** S SHALL show no tasks

#### Scenario: A sub-agent event is ignored

- **GIVEN** Codex session S has two tasks
- **WHEN** `update_plan` arrives with a payload `agent_id` of "worker-1"
- **THEN** S's task list SHALL stay unchanged

#### Scenario: Plan arguments nested in an arguments string

- **WHEN** PostToolUse for `update_plan` carries `tool_input` `{"arguments":"{\"plan\":[{\"step\":\"Read code\",\"status\":\"pending\"}]}"}`
- **THEN** the system SHALL map one task "Read code" with status pending

#### Scenario: Other tasks of the session are untouched

- **GIVEN** S has a task with an id that lacks the `codex-plan:` prefix
- **WHEN** `update_plan` arrives with a plan that does not contain it
- **THEN** that task SHALL remain in S

#### Scenario: Task ids do not collide across sessions

- **GIVEN** Codex sessions S1 and S2
- **WHEN** both receive `update_plan` with the step "Read code"
- **THEN** the two tasks SHALL have different ids

#### Scenario: Plan arguments given as a JSON string

- **WHEN** PostToolUse for `update_plan` carries `tool_input` as a JSON string with a `plan` array
- **THEN** the system SHALL map the steps as if `tool_input` were the object

#### Scenario: Unusable plan input changes nothing

- **GIVEN** S has two tasks
- **WHEN** `update_plan` arrives with no `plan` array
- **THEN** S SHALL keep its two tasks
- **AND** (walk only) no `tasks:update` SHALL be emitted

#### Scenario: Unknown status falls back to pending

- **WHEN** a plan step carries the status "blocked"
- **THEN** its task SHALL have the status pending

#### Scenario: Claude Code sessions are not affected

- **GIVEN** a Claude Code session C
- **WHEN** PostToolUse arrives with `tool_name` `update_plan`
- **THEN** C's task list SHALL stay unchanged
- **AND** TodoWrite, TaskCreate and TaskUpdate for C SHALL behave as before

### Requirement: Codex launches enable the update_plan tool

Codex CLI 0.152 and later ship the `update_plan` tool disabled; the config key `tools.update_plan.enabled` turns it on. Nergal SHALL launch every Codex session (fresh, `resume <id>`, `resume --last` and the `resume` picker) with the argument pair `-c tools.update_plan.enabled=true`, placed before the `resume` subcommand. Nergal SHALL NOT pass the pair when the user's Codex config explicitly sets `tools.update_plan.enabled` to the boolean `false`, whether as a `[tools.update_plan]` table, as dotted keys, or as an inline table. The config file is `$CODEX_HOME/config.toml` when `CODEX_HOME` is set and non-empty, else `~/.codex/config.toml`. A missing, unreadable or malformed file, an absent key, or a non-boolean value SHALL give the pair. For this requirement Nergal SHALL read only that key, SHALL NOT log the file content, and SHALL NOT edit the file.

#### Scenario: A fresh launch enables update_plan

- **GIVEN** no Codex config file
- **WHEN** a fresh Codex session launches
- **THEN** the argv SHALL contain `-c` followed by `tools.update_plan.enabled=true` exactly once

#### Scenario: A resume enables update_plan

- **GIVEN** no Codex config file
- **WHEN** a Codex session launches with `resume <id>`, `resume --last` or the `resume` picker
- **THEN** the argv SHALL contain the pair exactly once, before `resume`

#### Scenario: An explicit opt-out is respected

- **GIVEN** the Codex config contains `[tools.update_plan]` with `enabled = false`, or `tools.update_plan.enabled = false`, or `update_plan = { enabled = false }` under `[tools]`
- **WHEN** a Codex session launches in any mode
- **THEN** the argv SHALL NOT contain `tools.update_plan.enabled=true`

#### Scenario: A missing or malformed config enables update_plan

- **GIVEN** the config file is missing, empty, malformed TOML, lacks the key, or sets it to `"false"` as a string
- **WHEN** a Codex session launches
- **THEN** the argv SHALL contain the pair

#### Scenario: CODEX_HOME decides the config path

- **GIVEN** `CODEX_HOME` is `/cx` and the home directory is `/u`
- **WHEN** the config path is resolved
- **THEN** it SHALL be `/cx/config.toml`; with an empty `CODEX_HOME` it SHALL be `/u/.codex/config.toml`

### Requirement: Codex launches skip the startup update dialog

Nergal SHALL launch every Codex session (fresh, `resume <id>`, `resume --last` and the `resume` picker) with the argument pair `-c check_for_update_on_startup=false`, placed before the `resume` subcommand. Nergal SHALL NOT pass the pair when the user's Codex config sets the top-level key `check_for_update_on_startup` to a boolean, whatever its value. A missing, unreadable or malformed config, an absent key, or a non-boolean value SHALL give the pair. Nergal SHALL NOT edit the file and SHALL NOT log its content.

#### Scenario: A fresh launch skips the update dialog

- **GIVEN** no Codex config file
- **WHEN** a fresh Codex session launches
- **THEN** the argv SHALL contain `-c` followed by `check_for_update_on_startup=false` exactly once

#### Scenario: A resume skips the update dialog

- **GIVEN** no Codex config file
- **WHEN** a Codex session launches with `resume <id>`, `resume --last` or the `resume` picker
- **THEN** the argv SHALL contain the pair exactly once, before `resume`

#### Scenario: An explicit update check choice is left alone

- **GIVEN** the Codex config contains `check_for_update_on_startup = true`, or `check_for_update_on_startup = false`
- **WHEN** a Codex session launches in any mode
- **THEN** the argv SHALL NOT contain any argument that starts with `check_for_update_on_startup`

#### Scenario: A malformed update check choice still skips the dialog

- **GIVEN** the config is malformed TOML, or sets the key to the string `"true"`
- **WHEN** a Codex session launches
- **THEN** the argv SHALL contain the pair

### Requirement: A newer Codex release is announced without blocking

Once per app launch, when Codex is installed, Nergal SHALL compare the installed version with the latest published Codex release. When the latest release is newer, Nergal SHALL show one info toast with the title `Codex update available` and the description `Codex v<latest> is out. Run "codex update" in a terminal.`, both written as given. The toast SHALL NOT replace Nergal's own update toast, and Nergal's toast SHALL NOT replace it, whichever arrives first. Nergal SHALL compare major, minor and patch as numbers. Nergal SHALL make no request and show no toast when Codex is not installed, or when the user's Codex config sets `check_for_update_on_startup` to `false`. A failed request, a tag that is not `rust-v<major>.<minor>.<patch>`, or an installed version that cannot be read SHALL give no toast and no error message to the user. The request SHALL carry no data about the user or the project.

#### Scenario: A newer Codex release shows a toast

- **GIVEN** `codex --version` prints `codex-cli 0.179.0` and the latest release tag is `rust-v0.180.0`
- **WHEN** the app starts
- **THEN** one info toast SHALL read `Codex update available` with `Codex v0.180.0 is out. Run "codex update" in a terminal.`

#### Scenario: Both update toasts stay visible

- **GIVEN** a newer Nergal release and a newer Codex release exist
- **WHEN** the app starts and the two answers arrive in either order
- **THEN** both toasts SHALL be visible at the same time

#### Scenario: Versions compare as numbers

- **GIVEN** the installed version is `0.99.0`
- **WHEN** the latest release tag is `rust-v0.100.0`
- **THEN** the release SHALL count as newer

#### Scenario: An equal or older release stays silent

- **GIVEN** the installed version is `0.179.0`
- **WHEN** the latest release tag is `rust-v0.179.0` or `rust-v0.178.9`
- **THEN** no toast SHALL appear

#### Scenario: An unreadable version stays silent

- **WHEN** the latest release tag is `nightly`, `rust-v0.180.0-alpha.1` or `rust-v1.x.0`, or `codex --version` prints `codex-cli dev`
- **THEN** no toast SHALL appear

#### Scenario: A user who turned the check off gets no request

- **GIVEN** the Codex config contains `check_for_update_on_startup = false`
- **WHEN** the app starts
- **THEN** Nergal SHALL NOT request the latest Codex release and SHALL show no toast
