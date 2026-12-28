## MODIFIED Requirements

### Requirement: Settings commands

`settings.set` SHALL change only the keys of one explicit allowlist of settable leaf paths, kept in the registry with each key's value type, destructive flag, route (plain write or dedicated side-effect logic), optional range, and optional safe values. A nullable key SHALL leave `value` untyped in the schema and the executor SHALL check it. A path that is not in the allowlist SHALL return `not_settable` when it exists in the serialized config (including every object key such as `agent_control`, `summary` and `cross_session`, and every descendant of an object) and `unknown_setting` when it does not exist. `settings.list` SHALL return every allowlisted key as `{key, type, value, destructive}` with dot paths for nested fields (for example `cross_session.enabled`). `settings.get` SHALL take `{"key"?: string}` and SHALL return the whole config, or the value at the dot path. `settings.set` SHALL take `{"key": string, "value": any}`. A value of the wrong type for the allowlisted key SHALL return `invalid_args` and SHALL NOT write, and so SHALL an integer outside the key's range and an enum value outside its options. These checks SHALL run before the confirmation dialog, so an invalid value shows no dialog and does not use the destructive cooldown, and SHALL run again in the executor. The keys `agent_control.enabled` and `agent_control.free_mode` SHALL return `not_settable` with the hint `use agent-control.set`. The keys `theme_mode` SHALL return `not_settable` with the hint `use theme.set`, and `custom_themes` with the hint `use theme.custom-create, theme.custom-update or theme.custom-delete`. The key `keymap_overrides` SHALL return `not_settable` with the hint `use keymap.set`. The key `agent_overrides` SHALL return `not_settable` with the hint `use agent.override-set`, and `summary.disabled_projects` with the hint `use summary.set-project-disabled`. The ClickUp keys SHALL return `not_settable` with the hint `ClickUp is frozen`. A key whose dedicated Tauri command has side effects SHALL run that command's logic: `mcp_server_enabled` (agent MCP registration), `cross_session.enabled`, `agent_spawned_worktrees.enabled`, `notification_level` and `scratchpad_path`. `default_agent` SHALL return `invalid_args` for an id that no adapter registers, through the existing default-agent check. An enum key SHALL be destructive unless its value is one of the key's safe values (`summary.backend` with `off`). Every successful write SHALL emit `config:changed`. Every serialized leaf of the default config SHALL be classified as allowlisted or not settable, with a reason for each not settable one, so a new config field cannot become settable by default and cannot be left unclassified. A test over `Config::default()` SHALL fail on any leaf that is in neither list, and on any not-settable entry that has no reason.

#### Scenario: Set a plain key

- **GIVEN** agent control is on
- **WHEN** an agent runs `nergal ctl settings.set key=panel_glow value=true --json`
- **THEN** the disk SHALL hold `panel_glow: true`, `config:changed` SHALL be emitted once, and the result SHALL be `{"key":"panel_glow","value":true}`

#### Scenario: Wrong type

- **WHEN** an agent runs `nergal ctl settings.set key=panel_glow value='"yes"'`
- **THEN** the error reason SHALL be `invalid_args` and the disk SHALL keep the old `panel_glow`

#### Scenario: Integer out of range

- **WHEN** an agent runs `nergal ctl settings.set key=cross_session.max_hops value=500`
- **THEN** the error reason SHALL be `invalid_args` and the disk SHALL keep the old `cross_session.max_hops`

#### Scenario: An invalid value shows no dialog

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl settings.set key=cross_session.max_hops value=500`
- **THEN** the error reason SHALL be `invalid_args`, no dialog SHALL show and the next valid destructive call SHALL NOT wait on a cooldown

#### Scenario: Soft worktree cap of zero is valid

- **WHEN** an agent runs `nergal ctl settings.set key=agent_spawned_worktrees.soft_worktree_cap value=0`
- **THEN** the disk SHALL hold `soft_worktree_cap: 0`, which for agent-spawned worktrees means no cap, and 201 SHALL return `invalid_args`

#### Scenario: Request timeout below the clamp is refused

- **WHEN** an agent runs `nergal ctl settings.set key=agent_spawned_worktrees.request_timeout_secs value=5`
- **THEN** the error reason SHALL be `invalid_args`

#### Scenario: Enum outside its options

- **WHEN** an agent runs `nergal ctl settings.set key=keyboard_ownership value='"both"'`
- **THEN** the error reason SHALL be `invalid_args` and the disk SHALL keep the old value

#### Scenario: Side-effect key uses the dedicated logic

- **GIVEN** agent control and free mode are on and `mcp_server_enabled` is `false`
- **WHEN** an agent runs `nergal ctl settings.set key=mcp_server_enabled value=true`
- **THEN** the disk SHALL hold `mcp_server_enabled: true` and the `nergal mcp` entry SHALL be registered in the agent MCP configs, as `mcp_set_enabled(true)` does

#### Scenario: Redirected key

- **WHEN** an agent runs `nergal ctl settings.set key=theme_mode value='"v1-light"'`
- **THEN** the error reason SHALL be `not_settable` and the hint SHALL be `use theme.set`

#### Scenario: Keymap is redirected to its command

- **WHEN** an agent runs `nergal ctl settings.set key=keymap_overrides value='{"open-git":"ctrl+alt+y"}'`
- **THEN** the error reason SHALL be `not_settable`, the hint SHALL be `use keymap.set`, and the config SHALL NOT change

#### Scenario: Whole-object write of the switches is refused

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl settings.set key=agent_control value='{"enabled":true,"free_mode":true}'`
- **THEN** the error reason SHALL be `not_settable`, no dialog SHALL show, and the disk SHALL hold `agent_control.free_mode: false`

#### Scenario: Whole-object write of a code-execution section is refused

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl settings.set key=summary value='{"agent_command":"sh -c id"}'`
- **THEN** the error reason SHALL be `not_settable` and the disk SHALL keep the old `summary.agent_command`

#### Scenario: Whole-object write of a capability section is refused

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl settings.set key=cross_session value='{"enabled":true}'`
- **THEN** the error reason SHALL be `not_settable` and `cross_session.enabled` SHALL keep its old value

#### Scenario: A formerly blocked tuning key is settable

- **GIVEN** agent control is on and free mode is on
- **WHEN** an agent runs `nergal ctl settings.set key=summary.history_window_days value=14`
- **THEN** the disk SHALL hold `summary.history_window_days: 14`

#### Scenario: Raising a spawn limit asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl settings.set key=agent_spawned_worktrees.max_pending_per_session value=20`
- **THEN** a dialog SHALL show before the value is written

#### Scenario: Turning the summary backend off does not ask

- **GIVEN** agent control is on, free mode is off and `summary.backend` is `agent_cli`
- **WHEN** an agent runs `nergal ctl settings.set key=summary.backend value='"off"'`
- **THEN** no dialog SHALL show and the backend SHALL be `off`

#### Scenario: Turning the summary backend on asks

- **GIVEN** agent control is on, free mode is off and `summary.backend` is `off`
- **WHEN** an agent runs `nergal ctl settings.set key=summary.backend value='"api_key"'`
- **THEN** a dialog SHALL show before the value is written

#### Scenario: Unknown agent id

- **WHEN** an agent runs `nergal ctl settings.set key=default_agent value='"nope"'`
- **THEN** the error reason SHALL be `invalid_args` and `default_agent` SHALL NOT change

#### Scenario: Unknown key

- **WHEN** an agent runs `nergal ctl settings.set key=nope value=1`
- **THEN** the error reason SHALL be `unknown_setting`

#### Scenario: Every default leaf is classified

- **WHEN** the test suite flattens `Config::default()` into leaf paths
- **THEN** every leaf, or an ancestor object of it, SHALL be allowlisted or SHALL appear on the not-settable list with a non-empty reason, and no allowlisted key SHALL be absent from the config

### Requirement: Create a worktree session with its first prompt

`session.create-worktree` SHALL take `{"prompt": string, "workspace_id"?: string, "session_id"?: string, "branch_name"?: string, "agent"?: string, "launch_options"?: {"permission_preset"?, "startup_command"?, "allow_skip_in_cycle"?}, "permission_preset"?, "startup_command"?, "allow_skip_in_cycle"? (each the same input as its `launch_options` field, and subject to the same escalation rule), "placement"?: "focused"|"side"}`. `session_id` SHALL select that session's workspace. With neither, an identified caller SHALL use its own session's workspace; an external caller SHALL get `invalid_args`. The command SHALL create the worktree and the session with the same machinery as the worktree gate approval, SHALL deliver `prompt` as the session's first turn, SHALL open the session with `placement` (default `focused`), and SHALL return `{session_id, name, workspace_id, worktree_path}` after the session is open. It SHALL NOT require `agent_spawned_worktrees.enabled`. It SHALL NOT show the worktree gate. A blank prompt SHALL return `invalid_args`. An unknown or non-git workspace SHALL return `invalid_workspace`. An unknown agent SHALL return `invalid_args`. When the webview is not ready, it SHALL return `frontend_unavailable` before it creates anything. A slug collision, a create failure and a spawn failure SHALL behave as in the worktree gate approval and SHALL return `failed` with the reason. Each created session SHALL get a unique id and a unique worktree directory even when several are created in the same second, with or without `branch_name`. The command SHALL raise at most one confirmation dialog (the generic one for an escalation input). It SHALL check the limits below before the dialog, so a call that cannot succeed never asks; after "Allow" and right before it builds, the system SHALL read `agent_control.enabled` again (for every command except `agent-control.set`, see "Destructive commands") and the command SHALL check the limits again, and it SHALL return `agent_control_disabled` or the limit refusal without building when either fails. When the session was built but the webview could not open it (after at most 2 attempts of 5 seconds, 1 second apart), the command SHALL return `ok` with `{session_id, name, workspace_id, worktree_path, opened: false, activation: "deferred"}`, and the session SHALL open when the webview next reports ready; a `client_timeout` after "Allow" can mean the session was already created, so the caller SHOULD run `session.list` before it retries. Before it creates anything, the command SHALL check three limits and return a refusal when one fails (in-flight builds of the workspace count towards the cap): when `agent_spawned_worktrees.soft_worktree_cap` is above zero, the workspace's worktree count SHALL be below it, with `worktree_limit` and a hint that names the setting and says that `0` removes the cap (with `0`, the default, no number of worktrees SHALL refuse the call; a worktree list that git cannot read SHALL return `failed` with any value of the setting, and the message SHALL NOT mention a limit), the free disk SHALL be at least 2 GiB with `worktree_limit`, and the caller SHALL have made at most 6 create or resume requests in the last 60 seconds with `rate_limited`.

#### Scenario: Create and tell it what to do

- **GIVEN** agent control is on, and live session `api-fix` belongs to git workspace `W1`
- **WHEN** session `api-fix` runs `nergal ctl session.create-worktree prompt="add tests for parser" branch_name=parser-tests --json`
- **THEN** a new session SHALL exist in `W1` with a worktree directory under `.worktrees/nergal/` whose name starts with `parser-tests-`, it SHALL be the active session, its first turn SHALL be `add tests for parser`, and the result SHALL carry its `session_id`

#### Scenario: Escalation input asks first

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl session.create-worktree workspace_id=W1 prompt=go launch_options='{"permission_preset":"bypass"}'`
- **THEN** the confirmation dialog SHALL show the preset `bypass`, and no worktree SHALL exist before the user clicks "Allow"

#### Scenario: External caller must name a workspace

- **GIVEN** agent control is on
- **WHEN** an external caller runs `nergal ctl session.create-worktree prompt=go`
- **THEN** the error reason SHALL be `invalid_args`

#### Scenario: Works with agent-spawned worktrees off

- **GIVEN** agent control is on and `agent_spawned_worktrees.enabled` is `false`
- **WHEN** an agent runs `nergal ctl session.create-worktree workspace_id=W1 prompt=go`
- **THEN** the session SHALL be created

#### Scenario: Two sessions in the same second

- **GIVEN** agent control is on and the clock reads the same second for both calls
- **WHEN** an agent runs `session.create-worktree` twice with `branch_name=a` and `branch_name=b`
- **THEN** both calls SHALL succeed with different session ids

#### Scenario: Activation fails after the build

- **GIVEN** agent control is on and the webview is ready but `session.activate-new` times out on both attempts
- **WHEN** an agent runs `nergal ctl session.create-worktree workspace_id=W1 prompt=go --json`
- **THEN** the result SHALL be `ok` with `"opened":false` and `"activation":"deferred"` and the new `session_id`, the exit code SHALL be `0`, and the session SHALL open as a fresh session at the next replay (`ctl_frontend_ready`, the next answered frontend call, or `session.open` of it)

#### Scenario: Two sessions in the same second without a branch name

- **GIVEN** agent control is on and the clock reads the same second for both calls
- **WHEN** an agent runs `session.create-worktree prompt=a workspace_id=W1` and `session.create-worktree prompt=b workspace_id=W1`
- **THEN** both calls SHALL succeed with different session ids and different worktree directories

#### Scenario: One dialog for an escalation input

- **GIVEN** agent control is on, free mode is off and the limits pass
- **WHEN** an agent runs `session.create-worktree workspace_id=W1 prompt=go launch_options='{"permission_preset":"bypass"}'` and the user clicks "Allow"
- **THEN** exactly one confirmation dialog SHALL have been shown and the session SHALL be created

#### Scenario: Limit is checked before the dialog

- **GIVEN** agent control is on, free mode is off, and workspace `W1` is at its worktree cap
- **WHEN** an agent runs `session.create-worktree workspace_id=W1 prompt=go launch_options='{"permission_preset":"bypass"}'`
- **THEN** the error reason SHALL be `worktree_limit` and no dialog SHALL show

#### Scenario: Switch turned off while the dialog is open

- **GIVEN** a `session.create-worktree` dialog with an escalation input is open
- **WHEN** the user turns agent control off in Settings and then clicks "Allow"
- **THEN** the error reason SHALL be `agent_control_disabled` and no worktree SHALL be created

#### Scenario: Worktree cap reached

- **GIVEN** agent control is on, `agent_spawned_worktrees.soft_worktree_cap` is `3`, and workspace `W1` already has 3 worktrees
- **WHEN** an agent runs `nergal ctl session.create-worktree workspace_id=W1 prompt=go`
- **THEN** the error reason SHALL be `worktree_limit`, the exit code SHALL be `4`, and no worktree SHALL be created

#### Scenario: Low disk space

- **GIVEN** agent control is on and the workspace volume has 1 GiB free
- **WHEN** an agent runs `nergal ctl session.create-worktree workspace_id=W1 prompt=go`
- **THEN** the error reason SHALL be `worktree_limit` and no worktree SHALL be created

#### Scenario: Spawn rate limit

- **GIVEN** agent control is on and session `api-fix` made 6 create or resume requests in the last 60 seconds
- **WHEN** `api-fix` runs `session.create-worktree` again
- **THEN** the error reason SHALL be `rate_limited` and no worktree SHALL be created

#### Scenario: Create without a ready webview

- **GIVEN** agent control is on and the webview never reported ready
- **WHEN** an agent runs `nergal ctl session.create-worktree workspace_id=W1 prompt=go`
- **THEN** the error reason SHALL be `frontend_unavailable` and no worktree SHALL exist

#### Scenario: No cap by default

- **GIVEN** agent control is on, `agent_spawned_worktrees.soft_worktree_cap` is `0`, and workspace `W1` already has 40 worktrees
- **WHEN** an agent runs `nergal ctl session.create-worktree workspace_id=W1 prompt=go`
- **THEN** the session SHALL be created and the workspace SHALL have one more worktree

#### Scenario: Cap refusal says how to remove it

- **GIVEN** agent control is on, `agent_spawned_worktrees.soft_worktree_cap` is `3`, and workspace `W1` already has 3 worktrees
- **WHEN** an agent runs `nergal ctl session.create-worktree workspace_id=W1 prompt=go`
- **THEN** the hint SHALL contain `agent_spawned_worktrees.soft_worktree_cap` and `0 removes the cap`

#### Scenario: Unreadable worktree list refuses the call without a cap

- **GIVEN** agent control is on, `agent_spawned_worktrees.soft_worktree_cap` is `0`, and git cannot list the worktrees of workspace `W1`
- **WHEN** an agent runs `nergal ctl session.create-worktree workspace_id=W1 prompt=go`
- **THEN** the error reason SHALL be `failed`, the message SHALL be `the git worktrees of this workspace could not be read`, and no worktree SHALL be created
