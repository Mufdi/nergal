## MODIFIED Requirements

### Requirement: Mandatory human gate, structurally un-bypassable

The system SHALL surface a native confirmation UI for each pending request that is not auto-approved (see "Auto-approval under agent control"), showing the requesting session, target workspace, branch, prompt, the current worktree count + free disk, and — **broken out explicitly** — the requested `agent` CLI and `permission_preset` (not buried in a generic launch-options blob, since both are agent-chosen escalation inputs), with Approve / Edit / Deny. The system MAY clamp which presets an agent can request. The approval entry points SHALL be exactly two: the `approve_worktree_request` Tauri command (GUI-only), and the daemon's auto-approval, which runs only when the user's `agent_control.enabled` switch reads `true` on disk at the moment the request is created. No MCP tool argument and no agent permission mode SHALL reach either entry point. While agent control is off, the gate SHALL be un-bypassable by construction: it lives outside every agent's permission system. In a headless run with no GUI, a request that is not auto-approved SHALL only resolve as `denied`/`timed_out`.

#### Scenario: Nothing created before approval

- **WHEN** a creation request is pending
- **THEN** no worktree and no session SHALL exist until the user approves

#### Scenario: Auto-mode cannot bypass the gate

- **GIVEN** agent control is off
- **WHEN** an agent runs under any bypass/auto permission mode and raises a request
- **THEN** the gate SHALL still require explicit human action — no agent permission mode can reach the nergal gate, by construction

#### Scenario: User edits before approving

- **WHEN** the user chooses Edit
- **THEN** the user SHALL be able to adjust the prompt and/or branch before approving

#### Scenario: User denies

- **WHEN** the user chooses Deny
- **THEN** nothing SHALL be created and the requester SHALL receive a `denied` outcome

#### Scenario: Headless run

- **WHEN** there is no GUI to present the gate
- **THEN** a request that is not auto-approved SHALL resolve as `denied` or `timed_out`, never silently hang

#### Scenario: No tool argument requests auto-approval

- **GIVEN** agent control is off
- **WHEN** an agent calls `create_worktree_session` with an extra argument `"auto_approve": true`
- **THEN** the call SHALL be refused by the schema or the argument SHALL be ignored, and the request SHALL wait in the gate

## ADDED Requirements

### Requirement: Auto-approval under agent control

When `create_worktree_session` or `request_session_resume` enqueues a request while `agent_control.enabled` is `true`, the system SHALL approve it without the gate UI, unless free mode is off and the request carries an escalation input. Escalation inputs are: `permission_preset` `bypass`, a non-blank `startup_command`, or `allow_skip_in_cycle: true`. A resume request carries the escalation inputs of the target session's stored launch options (the revived session relaunches with them), read when the request is filed and read again right before the build. The tool SHALL still return at once with `status: "pending"` and the `pending_request_id`, plus `auto_approve: true` when auto-approval will run and `auto_approve: false` otherwise. The approval SHALL run after the tool returns, through the same approval logic as `approve_worktree_request` with no edits. It SHALL open the new or revived session in the UI as a manual approval does, and SHALL deliver the outcome through the ledger and `SessionDelivery` as today. The system SHALL decide `auto_approve` when it creates the request, and SHALL decide `false` (the request waits in the gate) in each of these cases: the webview has not reported ready; the workspace is at its worktree cap (`soft_worktree_cap` when above zero, else 8) or has less than 2 GiB free disk (create requests only); the requesting session already made 6 create or resume requests in the last 60 seconds; 10 auto-approved sessions are already in flight or alive (a global budget over all requesters; a built session holds its slot while it is alive, and for 120 seconds after the build either way); the worktree count cannot be read (a git error). In-flight auto builds of the workspace count towards the cap, and a request that auto-approves holds its in-flight slot until its build ends. Immediately before it builds, the auto-approval SHALL evaluate again the condition that allowed it (`agent_control.enabled` and, unless free mode is on, no escalation input). When `agent_control.enabled` is `false` it SHALL resolve the request `failed` with the reason `agent control disabled before build`; when only free mode went off and the request carries an escalation input it SHALL resolve it `failed` with the reason `auto-approval conditions changed before build`; either way it builds nothing. An auto-approved request SHALL NOT enter the pending list at all: the gate UI SHALL NOT list it, no timeout sweep SHALL touch it, and `cancel_worktree_request` SHALL leave it unchanged. While it runs, `get_worktree_request_status` SHALL return `pending`. If the webview cannot open the session after the build, the system SHALL try the activation at most 2 times, 5 seconds each and 1 second apart, while the webview stays ready; if it still fails, or the webview reloads, the session SHALL be opened when the webview next reports ready, as a fresh session with its first turn. A request created while agent control was off SHALL stay in the gate when the user later turns agent control on. Each auto-approval SHALL be logged in the agent activity log as the command `worktree.auto-approve` with the requester as caller, and SHALL raise its toast.

#### Scenario: Request approved at once

- **GIVEN** agent control is on, free mode is off, and `agent_spawned_worktrees.enabled` is `true`
- **WHEN** session `R` calls `create_worktree_session` with workspace `W1` and prompt `write the docs`, without launch options
- **THEN** the tool SHALL return `status: "pending"` with `auto_approve: true`
- **AND** a new session SHALL start in `W1` with `write the docs` as its first turn, the gate UI SHALL never list the request, and `get_worktree_request_status` SHALL return `approved` with that session id

#### Scenario: Escalation input waits in the gate

- **GIVEN** agent control is on and free mode is off
- **WHEN** session `R` calls `create_worktree_session` with `launch_options.permission_preset` `bypass`
- **THEN** the tool SHALL return `auto_approve: false` and the request SHALL wait in the gate UI

#### Scenario: Free mode approves escalation inputs

- **GIVEN** agent control and free mode are on
- **WHEN** session `R` calls `create_worktree_session` with `launch_options.startup_command` `pnpm install`
- **THEN** the request SHALL be approved without the gate UI

#### Scenario: Earlier request is not swept

- **GIVEN** a request was created while agent control was off and is still pending
- **WHEN** the user turns agent control on
- **THEN** the request SHALL stay in the gate until the user decides or it times out

#### Scenario: Resume is approved at once

- **GIVEN** agent control is on and session `T` is inactive
- **WHEN** session `R` calls `request_session_resume` for `T` with message `continue the review`
- **THEN** `T` SHALL be revived without the gate UI and the message SHALL be delivered as in a manual approval

#### Scenario: Auto-approval failure is reported

- **GIVEN** agent control is on
- **WHEN** an auto-approved create runs after the workspace stopped being a git repository
- **THEN** the request SHALL resolve `failed` with the reason `workspace is not a git repository`, no worktree SHALL be created, and the activity entry SHALL have outcome `error`

#### Scenario: Per-project agent override is honored

- **GIVEN** workspace `W1` has a per-project agent override `codex` and the default agent is `claude-code`
- **WHEN** a request for `W1` is approved manually in the gate, and another is auto-approved
- **THEN** both new sessions SHALL use the agent `codex`

#### Scenario: Replay after reload opens the fresh session

- **GIVEN** an auto-approved session was built, its activation was deferred, and the webview reloads
- **WHEN** the webview has loaded the workspaces and restored its layout and then reports ready
- **THEN** the session SHALL be listed in its workspace, SHALL be the active session, and SHALL start as a fresh session with its first turn

#### Scenario: Webview not ready sends the request to the gate

- **GIVEN** agent control is on, free mode is off, and the webview never reported ready
- **WHEN** session `R` calls `create_worktree_session` without launch options
- **THEN** the tool SHALL return `auto_approve: false`, the request SHALL wait in the gate UI, and no worktree SHALL exist

#### Scenario: Worktree cap sends the request to the gate

- **GIVEN** agent control is on, `soft_worktree_cap` is `3`, and the workspace has 3 worktrees
- **WHEN** session `R` calls `create_worktree_session` without launch options
- **THEN** the tool SHALL return `auto_approve: false` and the request SHALL wait in the gate UI

#### Scenario: Spawn rate sends the request to the gate

- **GIVEN** agent control is on and session `R` made 3 create and 3 resume requests in the last 60 seconds
- **WHEN** `R` calls `create_worktree_session` or `request_session_resume` again
- **THEN** the tool SHALL return `auto_approve: false`

#### Scenario: Unreadable worktree count sends the request to the gate

- **GIVEN** agent control is on and `git worktree list` fails for the workspace
- **WHEN** session `R` calls `create_worktree_session` without launch options
- **THEN** the tool SHALL return `auto_approve: false` and the request SHALL wait in the gate UI

#### Scenario: Switch turned off before the build

- **GIVEN** request `X` was auto-approved and its build has not started
- **WHEN** the user turns agent control off and the build task starts
- **THEN** `X` SHALL resolve `failed` with `agent control disabled before build`, no worktree SHALL be created, and the activity entry SHALL have outcome `error`

#### Scenario: Free mode turned off before the build

- **GIVEN** free mode is on and request `X` with `startup_command: "pnpm install"` was auto-approved and its build has not started
- **WHEN** the user turns free mode off and the build task starts
- **THEN** `X` SHALL resolve `failed` with `auto-approval conditions changed before build`, no worktree SHALL be created, and the activity entry SHALL have outcome `error`

#### Scenario: Activation is retried while the webview stays ready

- **GIVEN** an auto-approved session was built and the first `session.activate-new` times out
- **WHEN** the second attempt succeeds
- **THEN** the session SHALL open once, as a fresh session with its first turn, and no deferred activation SHALL remain

#### Scenario: Auto-approved request is never listed

- **GIVEN** agent control is on and request `X` is auto-approved but not yet built
- **WHEN** the gate UI lists the pending requests, or the timeout sweep runs, or `R` calls `cancel_worktree_request` for `X`
- **THEN** `X` SHALL NOT be listed, SHALL NOT time out, and `get_worktree_request_status` SHALL return `pending` until the build ends

#### Scenario: Two auto-approved creates in the same second

- **GIVEN** agent control is on and the clock reads the same second for both calls
- **WHEN** session `R` creates two requests in workspace `W1`, one pair with different branch names and one pair with no branch name
- **THEN** all SHALL end `approved` with different session ids and different worktree directories
