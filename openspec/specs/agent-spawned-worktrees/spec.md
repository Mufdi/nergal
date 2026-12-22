# agent-spawned-worktrees Specification

## Purpose
TBD - created by archiving change agent-spawned-worktrees. Update Purpose after archive.

## Requirements

### Requirement: create_worktree_session tool requests, never creates, and never blocks

The system SHALL expose a `create_worktree_session(workspace_id, prompt, branch_name?, agent?, launch_options?)` MCP tool that enqueues a pending creation request and **immediately** returns `{ pending_request_id }` without blocking. It SHALL NOT create a worktree or session synchronously, and SHALL NOT block the tool call waiting for the human decision (which can exceed the agent's tool-call timeout). The tool SHALL be gated by `agent_spawned_worktrees_enabled` (default off).

#### Scenario: Tool raises a request and returns immediately

- **WHEN** an agent calls `create_worktree_session` with a valid active workspace and a prompt
- **THEN** the system SHALL enqueue a pending request and return `{ pending_request_id }` immediately, creating nothing yet

#### Scenario: Disabled by setting

- **WHEN** `agent_spawned_worktrees_enabled` is off
- **THEN** the tool SHALL return a structured "disabled" error and enqueue nothing

#### Scenario: Invalid target workspace

- **WHEN** the workspace is not active/known (cannot resolve to a repo path)
- **THEN** the tool SHALL return a structured error and enqueue nothing

#### Scenario: Too many pending requests

- **WHEN** a session already has the maximum pending requests
- **THEN** the tool SHALL return `too_many_pending_requests` and enqueue nothing

### Requirement: Outcome delivered asynchronously; status pollable via a terminal ledger; request cancellable

The system SHALL deliver the request outcome to the requesting session via the `cross-session-messaging` `SessionDelivery` channel when the human decides. It SHALL maintain a **terminal-status ledger** separate from the pending queue: when a pending entry is removed (approve/deny/timeout/cancel/failure) the terminal state SHALL be written to the ledger at the same instant, with a retention TTL. `get_worktree_request_status(request_id)` SHALL check the pending queue then the ledger and return `pending | approved{session_id} | denied | timed_out | cancelled | failed{reason}`, or `not_found` for an unknown/expired id. `cancel_worktree_request(request_id)` SHALL withdraw a pending request.

#### Scenario: Approval is delivered and pollable after purge

- **WHEN** the user approves and a session is created (the pending entry is removed)
- **THEN** the requesting session SHALL receive `approved{session_id}` via `SessionDelivery`, and `get_worktree_request_status` SHALL still return `approved{session_id}` from the ledger

#### Scenario: Terminal status survives the queue purge

- **WHEN** a request is resolved (e.g. `timed_out`) and its pending entry removed
- **THEN** `get_worktree_request_status` SHALL return that terminal state from the ledger until the TTL expires, after which it returns `not_found`

#### Scenario: Agent cancels a pending request

- **WHEN** an agent calls `cancel_worktree_request` for a pending request
- **THEN** the request SHALL be removed from the queue, written `cancelled` to the ledger, and SHALL NOT be approvable afterward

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

### Requirement: Timeout atomically purges the request

A pending request SHALL have a configurable timeout (default ~1 hour, with an upper bound, e.g. 24 h). On timeout the system SHALL **atomically** remove the queue entry and write `timed_out` to the terminal ledger, so a later human action cannot create an orphaned session for a request the agent already abandoned.

#### Scenario: Timeout removes the entry and records terminal status

- **WHEN** a pending request reaches its timeout
- **THEN** the system SHALL atomically remove it from the queue, write `timed_out` to the ledger, and it SHALL NOT be approvable afterward

### Requirement: Approval reuses existing creation with a uniqueness check; no setup-runner

On approval, the system SHALL resolve `workspace_id → repo_path`, verify the target slug does NOT collide with an existing `.worktrees/nergal/{slug}`, create the worktree via the existing machinery, apply the existing `LaunchOptions` (permission preset + short `startup_command` prelude), submit the dedicated prompt as the first turn via `pending_prompts`, then transfer control to the user. The system SHALL NOT run a project setup-runner (none exists; "Workspace presets" is a separate unimplemented backlog item) and SHALL NOT claim to.

#### Scenario: Approved spawn runs the dedicated prompt

- **WHEN** the user approves a request whose slug is unique
- **THEN** a new worktree session SHALL start under the target workspace with the existing `LaunchOptions` applied, and the dedicated prompt SHALL be delivered as its first turn

#### Scenario: Slug collision is refused, never injected into a live worktree

- **WHEN** the target slug collides with an existing `.worktrees/nergal/{slug}`
- **THEN** the system SHALL refuse the create (surfacing it in the gate / requiring a branch edit) and SHALL NOT inject the prompt into or spawn a second PTY on the existing worktree

#### Scenario: Control passes to the user

- **WHEN** the dedicated initial prompt has been delivered
- **THEN** control of the new session SHALL belong to the user and nergal SHALL NOT drive it further

#### Scenario: Create failure resolves as failed

- **WHEN** `create_worktree` fails during approval (e.g. disk full)
- **THEN** the request SHALL resolve `failed{reason}` and that outcome SHALL be deliverable/pollable

#### Scenario: Spawn failure after create rolls back the worktree

- **WHEN** `create_worktree` succeeds but the subsequent PTY/session spawn fails
- **THEN** the system SHALL roll back the just-created worktree via `remove_worktree` before resolving `failed{reason}`, leaving no orphan worktree on disk (if rollback itself fails, the orphan path SHALL be named in the reason)

### Requirement: Worktree lifecycle via nergal tooling, no auto-delete

The created worktree SHALL use the existing `.worktrees/nergal/{slug}` convention and be removable via nergal's own `remove_worktree`. The system SHALL NOT auto-delete an approved worktree; the user owns its removal. The system SHALL NOT rely on CC's own `/worktree` unlock-on-finish behavior for externally-created worktrees.

#### Scenario: User owns cleanup

- **WHEN** an approved worktree session is later idle or finished
- **THEN** the system SHALL NOT auto-delete it, and it SHALL remain removable by the user via nergal's worktree tooling

### Requirement: Kill-switch and volatile-queue behavior

The tool SHALL be gated by `agent_spawned_worktrees_enabled` (default off). The pending queue and terminal ledger are in-memory and SHALL NOT be persisted (a stale approval after restart could create an orphan). On daemon restart both are empty: the daemon cannot push-notify (it no longer knows which sessions had requests), and a poll returns `not_found` — the agent treats the request as abandoned.

#### Scenario: Disabled tool

- **WHEN** the feature is disabled
- **THEN** `create_worktree_session` SHALL return a structured "disabled" error

#### Scenario: Daemon restart abandons in-flight requests

- **WHEN** the daemon restarts with pending requests
- **THEN** those requests SHALL be dropped, no push notification SHALL be attempted, and a subsequent `get_worktree_request_status` SHALL return `not_found` (the agent treats it as abandoned)

### Requirement: request_session_resume revives an existing inactive session through the same gate

The system SHALL expose a `request_session_resume(session_id, message?)` MCP tool that requests reviving an existing, currently-inactive session (the natural complement to `send_to_session` refusing an inactive target: that session exists and was worked before but is not live now). It SHALL go through the SAME human gate as `create_worktree_session`, be gated by `agent_spawned_worktrees_enabled`, and be non-blocking (return `{ pending_request_id }`). It SHALL validate that the session exists (`unknown_session` otherwise) and is not already live (`already_live`, pointing to `send_to_session`). A resume request SHALL carry NO agent-chosen escalation inputs — it reuses the target session's own launch options. On approval the system SHALL resume the session in its existing worktree ("continue" mode, no new worktree created). If a `message` was given, the system SHALL deliver it to the revived session: as a labeled, advisory relayed first turn when the agent's resume takes a launch prompt, and as a pending cross-session message for a Codex session (see "A relayed message to a revived Codex session waits for its first completed turn"). To avoid pasting into a not-yet-ready prompt, the target SHALL be marked busy the instant it is approved, and delivery to it SHALL queue until its first idle from the moment its agent PTY is reserved (for a Codex session, until its first completed turn). Between the approval and that reservation the session is not live, so `send_to_session` to it SHALL return `inactive_target`; the frontend reserves the PTY right after the approval returns, so this window is short.

#### Scenario: Resume requests through the gate, never creates directly

- **WHEN** an agent calls `request_session_resume` for an existing inactive session
- **THEN** the system SHALL enqueue a pending resume request behind the human gate and return `{ pending_request_id }`, reviving nothing until the user approves

#### Scenario: Unknown or already-live target

- **WHEN** the target session does not exist, OR is already live
- **THEN** the tool SHALL return `unknown_session` (does not exist) or `already_live` (use `send_to_session` instead), enqueuing nothing

#### Scenario: Approved resume revives in place and delivers the message

- **WHEN** the user approves a resume whose target is a Claude Code session that still exists and is still not live
- **THEN** the session SHALL be resumed in its existing worktree (no new worktree), and any provided message SHALL be delivered to it as a labeled advisory relayed turn

#### Scenario: No new escalation surface

- **WHEN** the gate shows a resume request
- **THEN** it SHALL NOT present create-only escalation inputs (branch, agent, permission preset, startup_command) — a resume reuses the target's own launch options

#### Scenario: Send before the PTY reservation is refused, after it queues

- **GIVEN** the user approved a resume of session S and S is marked busy
- **WHEN** `send_to_session` targets S before its agent PTY is reserved, and again after the reservation
- **THEN** the first send SHALL return `inactive_target`, and the second SHALL return `queued`

### Requirement: Resume approval refuses a session whose terminal is still open

The approval of a resume request SHALL fail when the target session still holds an agent PTY reservation while it is not live. A target that is live at approval SHALL keep failing with the existing "message it directly" reason, checked first. This happens when the agent PTY exited on its own while its tab stays open. The approval SHALL resolve the request as `failed` with a reason that tells the user to close the session's tab first, and SHALL queue no prompt for the session.

#### Scenario: Self-exited PTY in an open tab

- **GIVEN** session S is not live because its agent PTY exited on its own, and its tab is still open
- **WHEN** the user approves a `request_session_resume` request for S
- **THEN** the request SHALL resolve as `failed` with a reason that says to close the tab of S first, and no prompt SHALL be queued for S

#### Scenario: Closed tab resumes normally

- **GIVEN** session S was closed (its tab was closed and its PTY killed)
- **WHEN** the user approves a `request_session_resume` request for S
- **THEN** the approval SHALL proceed as before and return the session

#### Scenario: Live session at approval still answers message it directly

- **GIVEN** a resume request for session S is pending, and the user then opened S by hand so it is live
- **WHEN** the user approves the request
- **THEN** the request SHALL resolve as `failed` with the reason that S became live and should be messaged directly, not the close-the-tab reason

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

### Requirement: A Codex revive with a message needs cross-session messaging

Only the cross-session wake delivers a relayed message to a revived Codex session. So, when cross-session messaging is off, `request_session_resume` for a Codex session with a non-blank message SHALL return status `cross_session_disabled` and SHALL enqueue nothing. The approval SHALL check it again and resolve as `failed` without launching when cross-session messaging was turned off while the request waited.

#### Scenario: Message with cross-session messaging off

- **GIVEN** inactive Codex session S with a stored thread id, and cross-session messaging disabled
- **WHEN** an agent calls `request_session_resume` for S with message `hola`
- **THEN** the tool SHALL return status `cross_session_disabled` and the gate SHALL hold no request for S

#### Scenario: Cross-session messaging turned off while the request waits

- **GIVEN** a pending resume request with message `hola` for Codex session S, made while cross-session messaging was on
- **WHEN** the user turns cross-session messaging off and then approves the request
- **THEN** the request SHALL resolve as `failed`, no message SHALL be stored and S SHALL NOT launch

#### Scenario: No message with cross-session messaging off

- **GIVEN** inactive Codex session S with a stored thread id, and cross-session messaging disabled
- **WHEN** an agent calls `request_session_resume` for S without a message
- **THEN** the tool SHALL return status `pending`

### Requirement: A relayed message to a revived Codex session is delivered once its agent is ready

When the user approves a resume of a Codex session with a non-empty message, the system SHALL store that message (the human-edited text when the gate edited it) as one pending cross-session message from the requester to the target. It SHALL store it in the requester–target pair thread (reused, or reopened when closed, or created when none exists; see cross-session-messaging "Threads with per-message hop cap, dedup, and an inactivity deadline") and SHALL emit `crossmsg:new`. The stored message SHALL NOT be suppressed as a duplicate, even when the pair thread already holds a consumed message with the same body. The thread's deadline SHALL be at least the approval time plus a 7-day fallback until the message is consumed. It SHALL NOT queue a launch prompt for the Codex session. The message SHALL reach the session only through the cross-session wake, which pastes it once the agent is ready (see cross-session-messaging "A wake pastes only into a ready agent"); no completed turn is required. When storing fails, the approval SHALL fail and SHALL NOT launch. When a later approval step fails, the stored message SHALL be removed.

#### Scenario: Approval stores the message in the pair thread, not a launch prompt

- **GIVEN** a pending resume request from session R for inactive Codex session S with a stored thread id and message `revisa el PR`, and a closed thread T between R and S
- **WHEN** the user approves it
- **THEN** S SHALL have exactly one undelivered cross-session message, from R, with body `revisa el PR`, in thread T, and T SHALL be `active`
- **AND** no launch prompt SHALL be queued for S

#### Scenario: The edited text is stored

- **GIVEN** the same request, and the user edits the message to `revisa el PR 42` in the gate
- **WHEN** the user approves it
- **THEN** the stored message body SHALL be `revisa el PR 42`

#### Scenario: A body the session already consumed is relayed again

- **GIVEN** a pair thread between R and S that holds a consumed message from R with body `revisa el PR`
- **WHEN** the user approves a resume of S with the message `revisa el PR`
- **THEN** S SHALL have one new undelivered message with body `revisa el PR`

#### Scenario: The relay thread outlives a slow first turn

- **GIVEN** an approved Codex revive of S with a stored message from R at time 1000, and a cross-session deadline of 3600 s
- **WHEN** S becomes ready 7000 s after the approval and the wake delivers the message
- **THEN** the thread SHALL still be `active`, and S's reply with `send_to_session` in that thread SHALL be accepted

#### Scenario: A ready revived session receives the message before its first turn

- **GIVEN** an approved Codex revive of S with the stored message `revisa el PR` from R, and S's agent leading the foreground group in raw mode, not busy, with no completed turn
- **WHEN** the wake runs
- **THEN** one wake note naming R and containing `revisa el PR` SHALL be pasted, and the message SHALL be marked consumed

#### Scenario: Nothing is pasted while the revived session is not ready

- **GIVEN** an approved Codex revive of S with a stored message, and S's foreground group is the shell
- **WHEN** another session sends to S
- **THEN** the send status SHALL be `queued` and no text SHALL be written to S's PTY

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

### Requirement: An agent may resolve gate requests through ctl

While agent control is on, an agent MAY approve or deny a pending worktree or resume request with `worktree.approve` and `worktree.deny` of the `agent-control` capability. This refines "Mandatory human gate, structurally un-bypassable": the gate stays the only place where a request leaves `pending` (`take_pending` claims it atomically), and a `ctl` approval uses the same approval core as the gate button, with the same re-checks (`agent_spawned_worktrees.enabled`, liveness of a resume target). `worktree.approve` is always destructive, so with free mode off it needs the user's click on a dialog. A request SHALL NOT be approved by the session that created it: the call SHALL return `self_approval` and leave the request pending. A request approved this way SHALL notify its requester with the same `approved` outcome and SHALL appear in the activity log with the approving caller. With agent control off, `worktree.approve` and `worktree.deny` SHALL be refused with `agent_control_disabled` and the gate button SHALL stay the only approval entry point.

#### Scenario: Approval through ctl reuses the core

- **GIVEN** agent control is on, `agent_spawned_worktrees.enabled` is on, and session `A` has pending request `R1`
- **WHEN** session `B` runs `worktree.approve request_id=R1` and the user clicks "Allow"
- **THEN** the ledger status of `R1` SHALL be `approved` with the new session id, and session `A` SHALL receive the approved outcome

#### Scenario: Feature switch still halts approval

- **GIVEN** agent control is on, `agent_spawned_worktrees.enabled` was turned off while `R1` was pending
- **WHEN** an agent runs `worktree.approve request_id=R1` in free mode
- **THEN** the error reason SHALL be `failed` with the text `feature disabled before approval`, and the status of `R1` SHALL be `failed`

#### Scenario: Agent control off keeps the gate human

- **GIVEN** agent control is off and request `R1` is pending
- **WHEN** an agent runs `worktree.approve request_id=R1`
- **THEN** the error reason SHALL be `agent_control_disabled` and `R1` SHALL stay pending

#### Scenario: A requester cannot approve itself

- **GIVEN** session `A` created pending request `R2`
- **WHEN** `A` runs `worktree.approve request_id=R2`
- **THEN** the error reason SHALL be `self_approval` and `R2` SHALL stay pending

#### Scenario: Deny through ctl

- **GIVEN** agent control is on and request `R3` is pending
- **WHEN** an agent runs `worktree.deny request_id=R3`
- **THEN** the status of `R3` SHALL be `denied` and its requester SHALL receive the denied outcome
