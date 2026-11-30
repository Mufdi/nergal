## ADDED Requirements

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

Nergal SHALL read the trust status of its own Codex hooks (entries whose command starts with `nergal hook`) by running `codex app-server` over stdio and calling `hooks/list` with an explicit `cwds` of the user's home directory. The read SHALL run in the background after the agent scan, never inside `detect()`, with a timeout after which the child is killed; only one read SHALL run at a time, and requests that arrive meanwhile SHALL fold into one rerun; its result SHALL be cached and sent to the frontend. The result SHALL be `ok` when the busy-signal hooks (`UserPromptSubmit`, `PreToolUse`, `Stop`) are present, trusted and enabled; `needs_attention` when a Nergal hook is untrusted or modified, or a busy-signal hook is missing or disabled; `unknown` when the read fails or lists no Nergal hook. When an app-server call reports the effective hooks feature state and it is off, the result SHALL be `needs_attention`; when no call reports it, `ok` SHALL mean trusted and enabled hooks with the feature state not verified. Nergal SHALL NOT write Codex's configuration to grant trust.

#### Scenario: Trusted and enabled hooks

- **WHEN** `hooks/list` returns the Nergal `user_prompt_submit`, `pre_tool_use` and `stop` hooks with `trustStatus` `trusted` and `enabled` true
- **THEN** the cached status SHALL be `ok`

#### Scenario: An untrusted, modified, disabled or missing hook

- **WHEN** `hooks/list` returns a Nergal `stop` hook with `trustStatus` `untrusted` or `modified`, or with `enabled` false, or lists no Nergal `stop` hook while listing other Nergal hooks
- **THEN** the cached status SHALL be `needs_attention`

#### Scenario: Codex unavailable or slow

- **WHEN** `codex app-server` is missing, exits with an error, returns no Nergal hook, or does not answer within the timeout
- **THEN** the cached status SHALL be `unknown`, the child SHALL be killed, and the agent scan SHALL complete without waiting for it

#### Scenario: Nergal never grants trust itself

- **WHEN** the read finds a Nergal hook that needs attention
- **THEN** Nergal SHALL NOT call `config/batchWrite` or edit any Codex configuration file

### Requirement: Codex session shows a hook-trust notice

A Codex session view SHALL show a notice while the cached hook status is `needs_attention`, telling the user to approve and enable Nergal's hooks with `/hooks` in Codex (and to rerun Nergal's Codex setup if one is missing), with a Rescan action that refreshes the status. The notice SHALL NOT render for `ok` or `unknown`.

#### Scenario: Notice for hooks that need attention

- **WHEN** a Codex session view renders and the cached hook status is `needs_attention`
- **THEN** the notice SHALL render with a Rescan action

#### Scenario: No notice otherwise

- **WHEN** the cached hook status is `ok` or `unknown`, or the session is not a Codex session
- **THEN** the notice SHALL NOT render
