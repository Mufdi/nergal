## ADDED Requirements

### Requirement: Workspace commands

The system SHALL provide these workspace commands, all gated by agent control like every `ctl` command.

- `workspace.get` (read-only) SHALL take `{"workspace_id": string}` and return the workspace row (`id`, `name`, `repo_path`, `is_git`), its sessions and `env_shell_suggestions`. The OpenSpec and plans directory getters belong to FRI-689 (`openspec.dirs`), so this command does not return them. An unknown id SHALL return `unknown_workspace`.
- `workspace.create` SHALL take `{"path": string}`. The path SHALL be absolute, otherwise `invalid_args` with the reason `path_not_absolute`; the daemon never resolves a path against its own working directory. The system SHALL canonicalize the path (symlinks resolved, trailing separator dropped) before it compares or stores it. A path that is not a directory SHALL return `invalid_args`. A path whose canonical form already is a workspace SHALL return that workspace with `created: false` and SHALL NOT create a second row. Otherwise it SHALL create the workspace with the id and name rules of the Tauri command `create_workspace` and return `{workspace, created: true, shown}`, where `shown` tells whether the open window now lists it. A non-git directory SHALL create a workspace with `is_git: false`. A workspace that is inside its delete grace window SHALL return `pending_delete` and create nothing. The Tauri command `create_workspace` SHALL use the same core and so canonicalize too, and the idempotency lookup SHALL compare the canonical form of every stored `repo_path`, so a row stored before this change in a non-canonical spelling is still found; stored rows are not migrated.
- `workspace.delete` SHALL take `{"workspace_id": string}`, validate it, and schedule the deletion through the same grace window as the sidebar (the workspace leaves the window at once, the PTYs and worktrees go when the window ends, an Undo toast is shown). It SHALL return `{scheduled: true, finalizes_in_ms}` and SHALL NOT wait for the window to end. It SHALL return `frontend_unavailable` and delete nothing when the webview is not ready. Its rule is `always`.
- `workspace.reorder` SHALL take `{"ordered_ids": string[]}`. The list SHALL hold every workspace id exactly once, otherwise `invalid_order` and no change. It SHALL persist the order and update the sidebar.
- `workspace.set-openspec-dir` and `workspace.set-plans-dir` SHALL take `{"workspace_id": string, "dir": string|null}`. `null` or a blank string SHALL clear the override. They are destructive when `dir` is a non-blank string.
- `workspace.set-env-shells` SHALL take `{"workspace_id": string, "suggestions": [{"label", "command", "cwd"?}]}` and store them with the blank-command entries dropped, as the Tauri command does. It is destructive when any stored entry has a non-blank `command`.
- `workspace.init-git` SHALL take `{"workspace_id": string}` and run `git init` in the workspace directory when it is not a repository. It SHALL return `{initialized: bool}`, `false` when the directory already was a repository, and SHALL update `is_git` in the sidebar.

#### Scenario: Create a workspace

- **GIVEN** agent control is on and `/work/api` is a git directory that is not a workspace
- **WHEN** an agent runs `nergal ctl workspace.create path=/work/api --json`
- **THEN** the result SHALL hold `created: true`, `workspace.list` SHALL list one workspace named `api`, and the sidebar SHALL show it

#### Scenario: Create is idempotent

- **GIVEN** `/work/api` already is a workspace
- **WHEN** an agent runs `workspace.create path=/work/api`
- **THEN** the result SHALL hold `created: false` and the same workspace id, and `workspace.list` SHALL still list one workspace for that path

#### Scenario: Create rejects a file

- **WHEN** an agent runs `workspace.create path=/work/api/README.md`
- **THEN** the error reason SHALL be `invalid_args` and no workspace SHALL be created

#### Scenario: Delete asks first and honors the Undo window

- **GIVEN** agent control is on, free mode is off, and workspace `W1` holds two sessions
- **WHEN** an agent runs `workspace.delete workspace_id=W1` and the user clicks "Allow"
- **THEN** the result SHALL hold `scheduled: true`, `W1` SHALL leave the sidebar at once, and the worktrees of its sessions SHALL still exist until the grace window ends

#### Scenario: Delete needs the window

- **GIVEN** the webview is not ready
- **WHEN** an agent runs `workspace.delete workspace_id=W1` in free mode
- **THEN** the error reason SHALL be `frontend_unavailable` and `W1` SHALL still exist

#### Scenario: Reorder rejects a partial list

- **GIVEN** workspaces `A`, `B` and `C`
- **WHEN** an agent runs `workspace.reorder ordered_ids='["A","C"]'`
- **THEN** the error reason SHALL be `invalid_order` and the stored order SHALL NOT change

#### Scenario: Reorder persists

- **WHEN** an agent runs `workspace.reorder ordered_ids='["C","A","B"]'`
- **THEN** `workspace.list` SHALL return `C`, `A`, `B` in that order

#### Scenario: Directory override asks, clearing does not

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `workspace.set-plans-dir workspace_id=W1 dir=/tmp/plans` and then `workspace.set-plans-dir workspace_id=W1 dir=null`
- **THEN** the first call SHALL raise the dialog and the second SHALL run without one

#### Scenario: Env shell command asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `workspace.set-env-shells workspace_id=W1 suggestions='[{"label":"api","command":"pnpm dev"}]'`
- **THEN** the dialog SHALL show the command text, and nothing SHALL be stored before "Allow"

#### Scenario: Init git

- **GIVEN** workspace `W2` points to a directory without `.git`
- **WHEN** an agent runs `workspace.init-git workspace_id=W2` twice
- **THEN** the first result SHALL hold `initialized: true`, the second `initialized: false`, and `workspace.get` SHALL report `is_git: true`

### Requirement: Session commands

The system SHALL provide these session commands.

- `session.create` SHALL take `{"workspace_id": string, "name": string, "agent"?: string, "launch_options"?: {"permission_preset"?, "startup_command"?, "allow_skip_in_cycle"?}, "env_shells"?: [{"label", "command", "cwd"?}], "prompt"?: string, "placement"?: "focused"|"side"}`. It SHALL create the session with the rules of the Tauri command `create_session` (the first session of a workspace uses the repository root, later sessions of a git workspace get a worktree), SHALL queue `prompt` as the session's first turn when it is non-blank, SHALL open the session with `placement` (default `focused`) and SHALL return `{session_id, name, workspace_id, worktree_path, opened, activation}` as `session.create-worktree` does. A blank `name` SHALL return `invalid_args`, an unknown workspace `unknown_workspace`, an unknown agent `invalid_args`. When the agent is omitted, the agent of the project SHALL be resolved through one resolver shared by the precheck, the worktree gate and the executors (`agent_overrides`, then `default_agent`, then Claude Code; an id that is not valid falls through to Claude Code), and the precheck SHALL pin the resolved agent into the arguments; `settings.set default_agent` SHALL accept only a registered agent id or null, and an explicit agent SHALL be checked against the registered agents. The core SHALL take the resolved agent as an input. Every created session SHALL get a unique id and worktree slug even when two creates run in the same second, and a failed database insert SHALL remove the worktree it just built. It SHALL check the spawn limits of `session.create-worktree` before the dialog and again before it builds, and SHALL hold a spawn ticket while it builds. A session that gets no worktree (the first session of a workspace, or any session of a non-git workspace) SHALL take its ticket with the resume kind (rate window and auto budget, no worktree cap, no disk check); a non-git workspace SHALL create a repository-root session and SHALL NOT fail with `failed` for an unavailable worktree count. The ticket rule SHALL be: `try_acquire` when a dialog confirmed the call, `try_acquire_auto` with `register_session` otherwise.
- `session.rename` SHALL take `{"session_id": string, "name": string}`. A blank name or a name over 200 characters SHALL return `invalid_args`. It SHALL rename through the same path as the sidebar (a Codex session also gets its rename delivered) and update the window. Renaming a session other than the caller's own SHALL be destructive (it asks with free mode off), because a renamed session can pass for another in every dialog; renaming the caller's own session SHALL NOT ask. The dialog SHALL show the target's id, name, workspace and branch.
- `session.delete` SHALL take `{"session_id": string}`, validate it, and schedule the deletion through the same grace window as the sidebar. It SHALL return `{scheduled: true, finalizes_in_ms}`. An unknown id SHALL return `unknown_session`. The last repository-root session of a workspace SHALL return `last_root_session`, as the Tauri command refuses it. It SHALL return `frontend_unavailable` and delete nothing when the webview is not ready. Its rule is `always`.
- `session.set-env-shells` SHALL take `{"session_id": string, "env_shells": [{"label", "command", "cwd"?}]}`.
- `session.search-output` (read-only) SHALL take `{"session_id": string, "query": string, "case_sensitive"?: bool, "limit"?: integer}` and search the screen and scrollback of that session's terminal. `limit` SHALL default to 20 and SHALL NOT exceed 100. It SHALL return `{matches: [{row, text}], truncated}` with one entry per terminal row (several hits in one row count once) and `text` set to the whole logical line, cut to 200 characters. `limit` SHALL apply after that row grouping. A blank query SHALL return `invalid_args`, and a query over 256 characters SHALL return `invalid_args` with the reason `query_too_long` instead of an empty list. A session without a terminal SHALL return `not_live`.

#### Scenario: Create a session with a first prompt

- **GIVEN** agent control is on and workspace `W1` is a git repository with one session
- **WHEN** an agent runs `nergal ctl session.create workspace_id=W1 name=docs prompt="update the README" --json`
- **THEN** a new session `docs` SHALL exist in `W1` with its own worktree, it SHALL be the active session, its first turn SHALL be `update the README`, and the result SHALL carry its `session_id`

#### Scenario: First session of a workspace

- **GIVEN** workspace `W3` has no session
- **WHEN** an agent runs `session.create workspace_id=W3 name=main`
- **THEN** the session SHALL use the repository root and its `worktree_path` SHALL be `null`

#### Scenario: Escalation input or env shell asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `session.create workspace_id=W1 name=x env_shells='[{"label":"s","command":"make dev"}]'`
- **THEN** the dialog SHALL show the env shell command and no session SHALL exist before "Allow"

#### Scenario: Plain create does not ask

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `session.create workspace_id=W1 name=docs`
- **THEN** no dialog SHALL appear and the session SHALL be created

#### Scenario: Create obeys the spawn limits

- **GIVEN** workspace `W1` is at the worktree cap
- **WHEN** an agent runs `session.create workspace_id=W1 name=extra`
- **THEN** the error reason SHALL be `worktree_limit` and no session SHALL be created

#### Scenario: Rename

- **WHEN** an agent runs `session.rename session_id=S1 name="parser tests"`
- **THEN** `session.list` SHALL show the new name and the sidebar SHALL show it without a reload

#### Scenario: Delete refuses the last root session

- **GIVEN** `R1` is the only repository-root session of its workspace
- **WHEN** an agent runs `session.delete session_id=R1` in free mode
- **THEN** the error reason SHALL be `last_root_session` and `R1` SHALL still exist

#### Scenario: Delete is soft and asks

- **GIVEN** agent control is on, free mode is off, and `S2` is a worktree session
- **WHEN** an agent runs `session.delete session_id=S2` and the user clicks "Allow"
- **THEN** `S2` SHALL leave the sidebar and the tab bar at once, an Undo toast SHALL be shown, and its worktree SHALL still exist until the grace window ends

#### Scenario: Search the output

- **GIVEN** the terminal of live session `S1` shows the line `error[E0382]: borrow of moved value`
- **WHEN** an agent runs `session.search-output session_id=S1 query=E0382`
- **THEN** the result SHALL hold one match whose `text` contains `E0382`

#### Scenario: Search caps the result

- **GIVEN** the scrollback of `S1` holds 500 matching lines
- **WHEN** an agent runs `session.search-output session_id=S1 query=line limit=500`
- **THEN** the error reason SHALL be `invalid_args`, and with `limit=100` the result SHALL hold at most 100 matches and `truncated: true`

### Requirement: Send a prompt to a live session only when it is ready

`session.send` SHALL take `{"session_id": string, "text": string}`. It SHALL paste `text` into the target's agent terminal and submit it, with the delivery primitive of the cross-session wake, and ONLY when the target is ready by the same rule as the wake: the session has a live agent terminal, its last turn has completed, the terminal is in raw mode in the process group that completed the turn, nothing else reads the terminal, and the input draft is clean. In every other case it SHALL deliver nothing, SHALL queue nothing and SHALL return `not_ready` with a hint to retry after the session goes idle. An unknown session SHALL return `unknown_session`, a session without a live terminal `not_live`, a target equal to the caller's own session `self_send`, a blank text or a text over 16000 characters `invalid_args`. Control characters and paste markers SHALL be stripped from `text` before delivery. A second send to a session whose previous send is still settling SHALL return `not_ready`. The result SHALL be `{delivered: true}` once the submit is confirmed, `delivery_failed` when the paste or the submit fails.

The command SHALL be destructive when the target session escalates: its stored launch options carry a preset that runs without approval (`bypass`; for Claude Code also `auto`; for Codex also `Accept edits`, which launches with approval set to never), `allow_skip_in_cycle`, or a `startup_command`, or the `permission_mode` that its hooks last reported is `bypassPermissions` or `auto`. Nergal SHALL store that field per session from the raw hook payload of the `SessionStart`, `UserPromptSubmit`, `Stop` and `PreToolUse` events; the value stays as old as the last hook, so a Shift+Tab switch is seen at the next hook (accepted). One helper, `session_escalates(agent, options, live_mode)`, builds on the existing `launch_escalates(options)` and decides this for `session.send`, `session.resume` and `session.open`; it does not replace `escalation_inputs` of the auto-approve path (design D6). A Claude Code session launched with the `default` preset (Nergal passes no permission flag, so the CLI starts in the `permissions.defaultMode` of its settings) whose hooks have not reported a mode yet SHALL be judged by that setting: the helper SHALL read the settings layers in the order managed settings, `<cwd>/.claude/settings.local.json`, `<cwd>/.claude/settings.json`, the user's `settings.json` (in `$CLAUDE_CONFIG_DIR` when that variable is set and not empty, else in `~/.claude`), the first layer that sets `defaultMode` decides, and `bypassPermissions` or `auto` escalate; a layer that exists but cannot be read or parsed, or holds a `defaultMode` that is not a string, ahead of the deciding layer SHALL count as escalating until a hook reports the mode. A reported mode and an explicit preset SHALL win over the setting. Every caller of the helper (`session.send`, `session.resume`, `session.open`, `session.create`, `session.create-worktree` and the auto-approval) SHALL apply this, with the session's worktree, else its workspace's repository, as `<cwd>`. A resume request SHALL use the target session's worktree as `<cwd>`. A call that starts a session in a new worktree (`session.create-worktree`, `session.create` of a worktree session, and a create request of the auto-approval) SHALL judge the repository twice, with its `.claude/settings.local.json` and without it, because git does not copy that untracked file into the new worktree; it SHALL escalate when either view escalates. `execute` SHALL learn this in a precheck (after `authorize::decide`, before the dialog); a precheck that marks a call destructive SHALL follow the destructive rule (a dialog unless free mode is on) and SHALL set `destructive` in the activity entry. A target that is not in the database SHALL return `unknown_session` from the same precheck.

#### Scenario: Delivered to an idle agent

- **GIVEN** agent control is on, session `S1` is live and idle in raw mode
- **WHEN** another session runs `nergal ctl session.send session_id=S1 text="run the parser tests"`
- **THEN** the text SHALL be pasted into the terminal of `S1` and submitted, and the result SHALL be `{delivered: true}`

#### Scenario: Busy agent gets nothing

- **GIVEN** session `S1` is live and running a turn
- **WHEN** an agent runs `session.send session_id=S1 text="hi"`
- **THEN** the error reason SHALL be `not_ready`, nothing SHALL be written to the terminal of `S1`, and no message SHALL be queued

#### Scenario: Session without a terminal

- **GIVEN** session `S3` ended and has no terminal
- **WHEN** an agent runs `session.send session_id=S3 text="hi"`
- **THEN** the error reason SHALL be `not_live`

#### Scenario: Self send is refused

- **WHEN** session `S1` runs `session.send session_id=S1 text="hi"`
- **THEN** the error reason SHALL be `self_send`

#### Scenario: Paste markers are stripped

- **GIVEN** session `S1` is idle
- **WHEN** an agent runs `session.send` with a text that holds the bracketed paste end marker
- **THEN** the bytes written to the terminal SHALL hold no paste marker besides the one pair that wraps the text

#### Scenario: Bypassed target asks

- **GIVEN** agent control is on, free mode is off, and session `S4` was launched with `permission_preset: bypass`
- **WHEN** an agent runs `session.send session_id=S4 text="clean the repo"`
- **THEN** the dialog SHALL appear before anything is delivered, and the activity entry SHALL have `destructive: true`

#### Scenario: Ordinary target does not ask

- **GIVEN** agent control is on, free mode is off, session `S1` runs with the default preset, and no Claude settings layer sets `permissions.defaultMode` to `auto` or `bypassPermissions`
- **WHEN** an agent runs `session.send session_id=S1 text="hi"` while `S1` is idle
- **THEN** no dialog SHALL appear

#### Scenario: Settings default mode escalates before the first hook

- **GIVEN** agent control is on, free mode is off, the user's `~/.claude/settings.json` holds `{"permissions":{"defaultMode":"auto"}}`, and Claude Code session `S6` was launched with the default preset and no hook has reported its mode yet
- **WHEN** an agent runs `session.send session_id=S6 text="hi"` while `S6` is idle
- **THEN** the dialog SHALL appear before anything is delivered, and the activity entry SHALL have `destructive: true`

#### Scenario: Unparsable settings layer asks

- **GIVEN** agent control is on, free mode is off, `S6` is as above, and its worktree holds `.claude/settings.local.json` with the text `{ not json`
- **WHEN** an agent runs `session.send session_id=S6 text="hi"`
- **THEN** the dialog SHALL appear

#### Scenario: Reported mode wins over the settings

- **GIVEN** the user's settings hold `defaultMode` `auto` and the last hook of Claude Code session `S6` reported `permission_mode` `default`
- **WHEN** an agent runs `session.send session_id=S6 text="hi"` with free mode off
- **THEN** no dialog SHALL appear

#### Scenario: New worktree session ignores the local layer that git does not copy

- **GIVEN** agent control is on, free mode is off, the user's settings hold `{"permissions":{"defaultMode":"auto"}}`, the repository of workspace `W1` holds `.claude/settings.local.json` with `{"permissions":{"defaultMode":"default"}}`, and the agent picked is Claude Code with the default preset
- **WHEN** an agent runs `session.create-worktree workspace=W1 prompt="hi"`
- **THEN** the dialog SHALL appear before the worktree is created, and the activity entry SHALL have `destructive: true`

#### Scenario: Local layer of the repository still counts for a new worktree

- **GIVEN** agent control is on, free mode is off, no user settings file sets `defaultMode`, and the repository of workspace `W1` holds `.claude/settings.local.json` with `{"permissions":{"defaultMode":"bypassPermissions"}}`
- **WHEN** an agent runs `session.create-worktree workspace=W1 prompt="hi"` for Claude Code with the default preset
- **THEN** the dialog SHALL appear

#### Scenario: Claude config directory holds the user layer

- **GIVEN** `CLAUDE_CONFIG_DIR` is set to directory `D`, `D/settings.json` holds `{"permissions":{"defaultMode":"auto"}}`, `~/.claude/settings.json` holds `{"permissions":{"defaultMode":"default"}}`, and Claude Code session `S6` has the default preset and no reported mode
- **WHEN** an agent runs `session.send session_id=S6 text="hi"` with free mode off
- **THEN** the dialog SHALL appear

#### Scenario: Resume request reads the target worktree

- **GIVEN** inactive Claude Code session `S7` with the default preset lives in worktree `T`, `T/.claude/settings.local.json` holds `{"permissions":{"defaultMode":"auto"}}`, and the repository root has no settings file that sets `defaultMode`
- **WHEN** an agent's resume request for `S7` reaches the auto-approval
- **THEN** the request SHALL wait for the user in the gate instead of being approved without it

### Requirement: Resume an inactive session

`session.resume` SHALL take `{"session_id": string, "message"?: string, "placement"?: "focused"|"side"}`. It SHALL revive an existing session that has no live terminal and no open tab, in its own worktree, with the machinery of the gated `request_session_resume` approval, and SHALL open it. A non-blank `message` SHALL reach the revived session as the relayed, advisory-labeled message that gated resume uses, naming the caller session as the requester. For an agent that takes no launch prompt, a non-blank `message` needs a requester thread: from an external caller, or while cross-session messaging is off, it SHALL return `message_unavailable` and SHALL NOT revive the session. An agent that takes a launch prompt receives the message as launch text and has no such limit. A live session SHALL return `session_live` with a hint to use `session.send`. A session whose tab is still open on a dead terminal SHALL return `tab_open` with a hint to close it first. An unknown session SHALL return `unknown_session`. The command SHALL count towards the per-caller rate limit and, when no dialog confirmed the call, towards the global auto budget (`try_acquire_auto`); a call the user confirmed in a dialog uses `try_acquire`. An auto ticket SHALL register the session it starts (`register_session`), so the cap counts live sessions. It SHALL NOT be subject to the worktree cap or the disk check. Its rule is `depends`: it is destructive when the options the revived session is stored with escalate (the same helper as the gate's resume escalation), because the revived agent then runs without prompts and receives the message as its first turn. A target inside its delete grace window SHALL return `pending_delete`.

#### Scenario: Revive with a message

- **GIVEN** agent control is on and session `S5` ended
- **WHEN** an agent runs `nergal ctl session.resume session_id=S5 message="continue with the failing test"`
- **THEN** `S5` SHALL open and resume its conversation, and its first input SHALL be the advisory-labeled relayed message

#### Scenario: Live session

- **GIVEN** `S1` is live
- **WHEN** an agent runs `session.resume session_id=S1`
- **THEN** the error reason SHALL be `session_live`

#### Scenario: Rate limit counts resume

- **GIVEN** the caller made 6 create or resume requests in the last 60 seconds
- **WHEN** it runs `session.resume session_id=S5`
- **THEN** the error reason SHALL be `rate_limited`

### Requirement: Worktree gate commands

The system SHALL provide `worktree.list`, `worktree.approve` and `worktree.deny` for the requests that wait in the worktree gate.

- `worktree.list` (read-only) SHALL return the pending requests with the same fields the gate shows (`id`, `kind`, `requesting_session`, `workspace_id`, `branch_name`, `prompt`, `agent`, `permission_preset`, `startup_command`, `allow_skip_in_cycle`, `resources`).
- `worktree.approve` SHALL take `{"request_id": string, "prompt"?: string, "branch"?: string, "preset"?: string, "agent"?: string}`. It SHALL approve with the same core as the gate button, with the same edits, SHALL open the resulting session, and SHALL return `{session_id, name, workspace_id, kind}`. A request that is not pending SHALL return `unknown_request`. A request whose requester is the caller's own session SHALL return `self_approval` and SHALL NOT run. This is a consistency check, not a security boundary: an agent can file a request from one session and approve it from another, so the dialog is the control. Before it builds, the command SHALL acquire a spawn ticket for the request's kind before it builds: `try_acquire` when the user confirmed the call in the dialog, and `try_acquire_auto` only in free mode, where no human confirmed. A request can reach the gate because the auto cap refused it, so a confirmed approval must not hit the auto cap again; an auto ticket SHALL register the session it starts. The error reasons SHALL be those of `session.create-worktree`: `worktree_limit` for the cap and for low disk, `rate_limited` for the rate window, the in-flight limit and the auto cap. Its rule is `always`. It SHALL respect `agent_spawned_worktrees.enabled` as the gate does.
- `worktree.deny` SHALL take `{"request_id": string}` and deny with the same core as the gate button. The requester SHALL receive the `denied` outcome, worded as denied through ctl by the caller's label and not as denied by the user. A request that is not pending SHALL return `unknown_request`. Its rule is `never`. When the caller is not the requester, the user SHALL get a toast naming the caller and the request (no dialog); the requester denying its own request SHALL stay silent.

#### Scenario: Approve a waiting request

- **GIVEN** agent control is on, free mode is off, and session `A` has a pending request `R1` with `permission_preset: bypass`
- **WHEN** session `B` runs `nergal ctl worktree.approve request_id=R1` and the user clicks "Allow"
- **THEN** the session SHALL be created and opened, the status of `R1` SHALL be `approved`, and the activity entry SHALL have confirmation `confirmed`

#### Scenario: Self approval

- **GIVEN** session `A` has a pending request `R2`
- **WHEN** session `A` runs `worktree.approve request_id=R2` in free mode
- **THEN** the error reason SHALL be `self_approval`, `R2` SHALL still be pending, and no session SHALL be created

#### Scenario: Deny

- **GIVEN** session `A` has a pending request `R3`
- **WHEN** session `B` runs `worktree.deny request_id=R3`
- **THEN** no dialog SHALL appear, the status of `R3` SHALL be `denied`, and `A` SHALL receive the denied outcome

#### Scenario: Request already resolved

- **GIVEN** request `R4` timed out
- **WHEN** an agent runs `worktree.approve request_id=R4`
- **THEN** the error reason SHALL be `unknown_request`

#### Scenario: Listing

- **GIVEN** two pending requests
- **WHEN** an agent runs `worktree.list`
- **THEN** the result SHALL hold both requests with their `resources` block

### Requirement: Layout state and placement commands

The webview SHALL execute these commands through the bridge of FRI-687, so each one needs `frontend_ready` and returns `frontend_unavailable` otherwise. A handler error SHALL be returned with the reason in its name when it has one, `frontend_error` otherwise.

- `layout.get` (read-only) SHALL return `{active_session_id, session_tabs: string[], panes: [{index, kind: "session"|"shell", id, focused}], focus_zone, sidebar: {collapsed}, right_panel: {view, collapsed, active_tab_id}, quake: {open, shells: [{id, label}], active}, zen_open, fullscreen}`.
- `layout.set` SHALL take `{"sidebar"?: "open"|"collapsed", "right_panel"?: "open"|"collapsed", "fullscreen"?: bool}` and SHALL be idempotent: a call that asks for the state already in effect SHALL change nothing.
- `pane.split` SHALL take `{"session_id"?: string}` and open that session (default: the next open session tab not yet in a pane) in a new pane beside the focused one. With no room it SHALL return `no_room` and change nothing. A session that is not an open tab SHALL return `not_open`.
- `pane.close` SHALL take `{"index"?: integer}` (default: the focused pane) and close a session pane. With one pane it SHALL return `last_pane`. A shell pane SHALL return `shell_pane` with a hint to use `pane.close-shell`.
- `pane.close-shell` SHALL take `{"shell_id": string}` and close that shell pane and dispose its shell. Its rule is `always`.
- `pane.focus` SHALL take exactly one of `{"index": integer}`, `{"direction": "left"|"right"}` or `{"session_id": string}`. An unknown target SHALL return `no_such_pane`.
- `pane.open-shell` SHALL open a new shell pane and return its `shell_id`. With no room it SHALL return `no_room`.
- `panel.open` SHALL take `{"view": "plan"|"file"|"diff"|"spec"|"git"|"browser"|"obsidiannote"|"linear"|"crosssession"}` and open that right-panel view for the active session. It SHALL NOT toggle: opening an open view keeps it open. It SHALL expand a collapsed right panel and SHALL NOT move the keyboard focus of the window. Another value, `agentactivity` included (FRI-687 keeps that view for the human), SHALL return `unknown_view`. It SHALL NOT apply the missing-configuration guards of the matching shortcut (no Linear key, cross-session off): the view shows its own empty state.
- `panel.close` SHALL close the standalone view of the right panel.
- `tab.list` (read-only) SHALL return the right-panel document tabs of the active session (`id`, `type`, `label`, `pinned`, `dirty`, `active`) and the count of reopenable closed tabs.
- `tab.open` SHALL take `{"type": "file"|"diff"|"transcript", "path"?: string, "session_id"?: string}` and open a document tab of the active session. `file` and `diff` SHALL need `path`, `transcript` SHALL need `session_id`, otherwise `invalid_args`. A relative `path` SHALL resolve against the working directory of the target session, never against the daemon.
- `tab.close` SHALL take `{"tab_id"?: string, "discard"?: bool}` (default: the active tab). A dirty tab SHALL return `tab_dirty` unless `discard` is `true`. It is destructive when `discard` is `true`. A pinned Obsidian note SHALL return `tab_pinned` and stay open. The handler SHALL report these outcomes from a dedicated discard action, because the interactive close action returns nothing.
- `tab.reopen` SHALL reopen the most recently closed document tab, or return `nothing_to_reopen`.
- `tab.focus` SHALL take exactly one of `{"tab_id": string}` or `{"direction": "next"|"prev"}`.
- `quake.set` SHALL take `{"open": bool}` for the active session and create the first ad hoc shell when it opens an empty quake terminal. `quake.shell-new` SHALL add a shell and return its id. `quake.shell-focus` SHALL take `{"shell_id"?: string, "direction"?: "next"|"prev"}`. `quake.shell-close` SHALL take `{"shell_id"?: string}` (default: the active shell), kill it and return `no_such_shell` for an unknown id. Its rule is `always`.
- `zen.set` SHALL take `{"open": bool}`. Opening SHALL do what the "Expand active panel to Zen" action does for the active panel and SHALL return `not_available` when the active panel has no Zen target. Closing SHALL close Zen.
- `settings.open` SHALL take `{"section"?: "paths"|"agents"|"editor"|"appearance"|"notifications"|"keymap"|"mcp"|"scratchpad"|"obsidian"|"linear"|"about"}` and open Settings on that section (default: the section last shown). `settings.close` SHALL close Settings. Another section SHALL return `invalid_args`.
- `palette.set` SHALL take `{"open": bool}`.

Fullscreen and reading mode have no command of their own: `layout.set` carries fullscreen, and the `settings.set` keys `reading_mode_terminal`, `reading_mode_markdown` and `reading_mode_full_width_tables` of FRI-687 carry reading mode.

#### Scenario: Layout snapshot

- **GIVEN** two panes (sessions `A` and `B`, `B` focused), the Git view open and the quake terminal closed
- **WHEN** an agent runs `nergal ctl layout.get --json`
- **THEN** the result SHALL list two panes with `B` focused, `right_panel.view` SHALL be `git`, and `quake.open` SHALL be `false`

#### Scenario: Idempotent layout set

- **GIVEN** the sidebar is collapsed
- **WHEN** an agent runs `layout.set sidebar=collapsed`
- **THEN** the sidebar SHALL stay collapsed

#### Scenario: Sidebar opens

- **GIVEN** the sidebar is collapsed
- **WHEN** an agent runs `layout.set sidebar=open`
- **THEN** the sidebar SHALL be open and `layout.get` SHALL report `sidebar.collapsed: false`

#### Scenario: Split needs room

- **GIVEN** the window fits only one pane
- **WHEN** an agent runs `pane.split session_id=B`
- **THEN** the error reason SHALL be `no_room` and the layout SHALL NOT change

#### Scenario: Close refuses a shell pane

- **GIVEN** the focused pane is a shell pane
- **WHEN** an agent runs `pane.close`
- **THEN** the error reason SHALL be `shell_pane`

#### Scenario: Close a shell pane asks

- **GIVEN** agent control is on, free mode is off, and a shell pane `sh1` is open
- **WHEN** an agent runs `pane.close-shell shell_id=sh1`
- **THEN** the dialog SHALL appear and the shell SHALL keep running until "Allow"

#### Scenario: Focus a pane by direction

- **GIVEN** two panes with the right one focused
- **WHEN** an agent runs `pane.focus direction=left`
- **THEN** the left pane SHALL be focused

#### Scenario: Panel open does not toggle

- **GIVEN** the Git view is open
- **WHEN** an agent runs `panel.open view=git`
- **THEN** the Git view SHALL stay open

#### Scenario: Panel open expands a collapsed panel

- **GIVEN** the right panel is collapsed
- **WHEN** an agent runs `panel.open view=diff`
- **THEN** the right panel SHALL be expanded and show the Diff view

#### Scenario: Unknown view

- **WHEN** an agent runs `panel.open view=clickup`
- **THEN** the error reason SHALL be `unknown_view`

#### Scenario: Dirty tab is protected

- **GIVEN** the active tab is a file tab with unsaved edits
- **WHEN** an agent runs `tab.close` in free mode
- **THEN** the error reason SHALL be `tab_dirty` and the tab SHALL stay open

#### Scenario: Discarding a dirty tab asks

- **GIVEN** agent control is on, free mode is off, and the active file tab is dirty
- **WHEN** an agent runs `tab.close discard=true`
- **THEN** the dialog SHALL appear before the tab closes

#### Scenario: Open and reopen a tab

- **WHEN** an agent runs `tab.open type=file path=docs/design.md`, then `tab.close`, then `tab.reopen`
- **THEN** the tab SHALL be open again after the third call

#### Scenario: Quake shell lifecycle

- **GIVEN** the quake terminal is closed and the session has no shell
- **WHEN** an agent runs `quake.set open=true`
- **THEN** the quake terminal SHALL open with one ad hoc shell, and `layout.get` SHALL list it

#### Scenario: Closing a quake shell asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `quake.shell-close`
- **THEN** the dialog SHALL appear before the shell is killed

#### Scenario: Zen without a target

- **GIVEN** the active panel is the Plan view
- **WHEN** an agent runs `zen.set open=true`
- **THEN** the error reason SHALL be `not_available`

#### Scenario: Settings opens on a section

- **WHEN** an agent runs `settings.open section=mcp`
- **THEN** Settings SHALL be open on the MCP section
- **AND** Settings SHALL open without taking the keyboard (no initial focus), like `ui.action id=open-settings`, while the user's own shortcut keeps the focus

#### Scenario: Unknown Settings section

- **WHEN** an agent runs `settings.open section=clickup`
- **THEN** the error reason SHALL be `invalid_args`

#### Scenario: Palette

- **WHEN** an agent runs `palette.set open=true` and then `palette.set open=false`
- **THEN** the command palette SHALL open and then close

#### Scenario: Window not ready

- **GIVEN** the webview is not ready
- **WHEN** an agent runs `pane.focus direction=left`
- **THEN** the error reason SHALL be `frontend_unavailable`

### Requirement: Run any shortcut action by id

`ui.actions` (read-only) SHALL list every shortcut action id with its label, its class (`view`, `session`, `zone`, `dialog`, `editor` or `excluded`), whether it is destructive (`always`, `never` or `depends` with a reason) and, for an excluded action, the reason and the command that replaces it.

`ui.action` SHALL take `{"id": string, "session_id"?: string, "zone"?: "terminal"|"panel"|"sidebar"}`. It SHALL run the same handler the keyboard runs for that id, in the webview. When `session_id` is set it SHALL equal the active session; otherwise the call SHALL return `not_active` with the hint to run `session.open` first. `ui.action` SHALL never change the active session, because a switch re-runs the focus effects of the workspace and would redirect the keystrokes of the user. When `zone` is set, the system SHALL set the focus zone before the handler runs, so a zone-dependent action (`next-tab`, `prev-tab`, `close-tab`, `reopen-tab`, `toggle-reading-mode`) is deterministic. `next-tab` and `prev-tab` switch the session outside the panel zone, so without `zone=panel` they SHALL return `zone_required` and change nothing. A handler that runs for an agent SHALL skip every step that moves the DOM focus or revives a closed session. An id that is not a shortcut action SHALL return `unknown_action`. An id classified `excluded` SHALL return `not_agent_facing` with the replacing command in the hint, and `open-clickup` SHALL return `frozen`. The handler SHALL run without moving the DOM focus where the action allows it, and SHALL restore the previous focus zone after it runs. The result SHALL be `{id, ran, effect}`: `effect` is `true` when state changed, and `false` with a `reason` when the action had nothing to do (`toggle-ports` with no open port, `close-pane` with one pane).

The classification SHALL live in one table in the backend, with one row per shortcut id. A test SHALL read the shortcut ids from `src/stores/shortcuts.ts` and SHALL fail when an id has no row or a row has no id. The table SHALL mark `close-session`, `close-pane`, `save-file`, `revise-or-resolve`, `ship-session`, `push-session`, `complete-merge` and `clear-completed-tasks` as `always` destructive, and `close-tab` as destructive unless `zone` is `panel`. The actions `leader`, `focus-left`, `focus-right`, `focus-terminal`, `focus-panel`, `nav-up`, `nav-down`, `terminal-find`, `browser-focus-url`, `open-agent-activity` and `command-palette` SHALL be `excluded`, and so SHALL the actions whose purpose is to switch a pane or move the focus, each pointing to its command: `focus-pane-left` and `focus-pane-right` (`pane.focus`), `open-tab-in-pane` (`pane.split`), `open-shell-pane` (`pane.open-shell`), `toggle-quake` (`quake.set`) and `project-1` to `project-9` (focus moves to the sidebar). `open-clickup` is frozen and SHALL NOT be runnable. Every other action SHALL be `never` destructive.

`ship-session` only opens the Ship dialog in the window; it is classified destructive because the human flow it starts ships a branch.

#### Scenario: Open the Git view by id

- **GIVEN** agent control is on
- **WHEN** an agent runs `nergal ctl ui.action id=open-git`
- **THEN** the Git view SHALL open, and the result SHALL be `{id: "open-git", ran: true}`

#### Scenario: Ship asks with free mode off

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `ui.action id=ship-session`
- **THEN** the dialog SHALL appear and the Ship dialog SHALL NOT open before "Allow"

#### Scenario: Ship in free mode

- **GIVEN** agent control is on and free mode is on
- **WHEN** an agent runs `ui.action id=ship-session` while a session is active
- **THEN** no dialog SHALL appear and the Ship flow SHALL start for the active session

#### Scenario: Target the active session

- **GIVEN** session `A` is active
- **WHEN** an agent runs `ui.action id=open-diff session_id=A`
- **THEN** the Diff view of `A` SHALL open

#### Scenario: Zone makes a tab action deterministic

- **GIVEN** the focus zone is `terminal` and the right panel holds two tabs
- **WHEN** an agent runs `ui.action id=next-tab zone=panel`
- **THEN** the next right-panel tab SHALL become active

#### Scenario: Closing a session tab asks unless the zone is the panel

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `ui.action id=close-tab` and then `ui.action id=close-tab zone=panel`
- **THEN** the first call SHALL raise the dialog and the second SHALL NOT

#### Scenario: A tab cycle outside the panel is refused

- **WHEN** an agent runs `ui.action id=next-tab` without `zone=panel`
- **THEN** the error reason SHALL be `zone_required` and the active session SHALL NOT change

#### Scenario: Excluded action

- **WHEN** an agent runs `ui.action id=nav-down`
- **THEN** the error reason SHALL be `not_agent_facing`

#### Scenario: Palette action points to its command

- **WHEN** an agent runs `ui.action id=command-palette`
- **THEN** the error reason SHALL be `not_agent_facing` and the hint SHALL name `palette.set`

#### Scenario: Unknown id

- **WHEN** an agent runs `ui.action id=teleport`
- **THEN** the error reason SHALL be `unknown_action`

#### Scenario: Classification table is complete

- **GIVEN** the shortcut ids of `src/stores/shortcuts.ts`
- **WHEN** the test suite runs
- **THEN** every id SHALL have exactly one row in the classification table and the table SHALL hold no other id

#### Scenario: Listing

- **WHEN** an agent runs `ui.actions`
- **THEN** the result SHALL hold one entry per shortcut id, and the entry of `push-session` SHALL say `always`

### Requirement: Destructive rules of the session and layout commands

In addition to the rules of the first command set, the rules of these commands SHALL be: `always` for `workspace.init-git` (it turns any directory into a repository), `workspace.delete`, `session.delete`, `worktree.approve`, `pane.close-shell` and `quake.shell-close`; `depends` for `workspace.set-openspec-dir` and `workspace.set-plans-dir` (a non-blank `dir`), `workspace.set-env-shells` and `session.set-env-shells` (an entry with a non-blank `command`), `session.create` (an escalation input as in `session.create-worktree`, an env shell entry with a non-blank `command`, or a preset that escalates for the agent that will run the session, as `session.send` decides it, in a precheck), `session.send` (the target escalates, decided in a precheck), `session.resume` (the stored options escalate, same helper), `tab.close` (`discard` is `true`) and `ui.action` (the table of "Run any shortcut action by id"); `never` for every other new command. A flat `permission_preset`, `startup_command` or `allow_skip_in_cycle` argument SHALL count as the same input in `launch_options`. A new command SHALL declare its rule in the registry in the change that adds it.

#### Scenario: Flat spelling of an escalation input

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `session.create workspace_id=W1 name=x permission_preset=bypass`
- **THEN** the dialog SHALL appear

#### Scenario: Never rule does not ask

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `session.rename session_id=S1 name=docs`
- **THEN** no dialog SHALL appear

#### Scenario: Free mode skips the dialogs of the new commands

- **GIVEN** agent control is on and free mode is on
- **WHEN** an agent runs `workspace.delete workspace_id=W1`
- **THEN** no dialog SHALL appear and the activity entry SHALL have confirmation `free_mode`

### Requirement: Prompts and commands are cut in the activity log

The activity log SHALL cut the arguments `text`, `message` and `prompt` to 80 characters, SHALL show each `env_shells` and `suggestions` entry as its label and the first 40 characters of its command, and SHALL show `ordered_ids` as a count. It SHALL NOT store the full text of a prompt sent to a session.

#### Scenario: Long prompt is cut

- **WHEN** an agent runs `session.send session_id=S1 text=<a 500 character text>`
- **THEN** the `args_summary` of the entry SHALL hold at most 80 characters of the text

#### Scenario: Env shell command is cut

- **WHEN** an agent runs `session.create` with an env shell whose command has 200 characters
- **THEN** the `args_summary` SHALL hold the label and at most 40 characters of the command

### Requirement: Skill for agents

Nergal SHALL keep one skill file for agents in the repository (`src-tauri/resources/agent-skill/nergal/SKILL.md`) and compile it into the binary. The skill SHALL tell an agent to prefer the MCP tools `ctl` and `ctl_help` when the `nergal` MCP server is present and to use `nergal ctl` from the shell otherwise. It SHALL say that inside Codex's sandbox the shell CLI cannot reach Nergal, so Codex uses the MCP tool, and that Claude Code's optional sandbox may block unix sockets too, in which case the MCP tool applies. The skill SHALL also tell an agent when to use agent control, to read `nergal ctl help --json` as the source of truth, the two switches, the exit codes, how identity works, the confirmation behavior (a dialog closes after 90 seconds; `--timeout` only sets how long the CLI waits for an answer) and `--timeout`, and SHALL carry examples for "create a worktree session and tell it to do Y", "change the theme", "send a prompt to a session", "open a view" and "approve a worktree request". It SHALL NOT copy the command list.

When agent control turns on, by any path, Nergal SHALL write the same skill into both user skills directories, the one of Claude Code and the one of Codex (`.agents/skills` under the home directory), and when it turns off SHALL remove it from both. Each directory SHALL be handled on its own: a failure in one SHALL NOT stop the other. The Claude Code directory SHALL follow the `CLAUDE_CONFIG_DIR` override that Nergal already honors when it reads Claude Code state, and removal SHALL also remove the empty `nergal` folder it leaves behind. The written file SHALL begin with YAML frontmatter that states `name` and `description` (both agents require them) and SHALL carry a marker comment on the line after the frontmatter that says Nergal manages it. Removal SHALL delete only a file that carries the marker and SHALL leave any other file in that directory alone. A write SHALL be idempotent and atomic. At startup Nergal SHALL reconcile: install when agent control is on and the file is absent or differs, remove when it is off and a marked file exists. A failure SHALL be logged and SHALL NOT fail the switch change; the `agent-control.set` result SHALL carry `skill` with the values `installed`, `removed`, `unchanged` or `failed` for each agent (`claude` and `codex`). A file without the marker SHALL NOT be overwritten and SHALL return `skill: "failed"` with a note.

#### Scenario: Install on enable

- **GIVEN** agent control is off and neither skills directory has a `nergal` skill
- **WHEN** the user turns agent control on in Settings
- **THEN** the skill file SHALL exist in both directories, begin with frontmatter holding `name` and `description`, and carry the marker comment

#### Scenario: Codex gets the skill too

- **GIVEN** agent control is off
- **WHEN** the user turns agent control on
- **THEN** a Codex session launched afterwards SHALL find the `nergal` skill in Codex's user skills directory, and Claude Code SHALL find it in its own

#### Scenario: One directory fails

- **GIVEN** Codex's skills directory cannot be created and Claude Code's can
- **WHEN** agent control turns on
- **THEN** `skill.claude` SHALL be `installed` and `skill.codex` SHALL be `failed`

#### Scenario: Install on enable through ctl

- **GIVEN** agent control is off
- **WHEN** an agent runs `agent-control.set enabled=true` and the user clicks "Allow"
- **THEN** the result SHALL hold `skill.claude` and `skill.codex` as `installed`

#### Scenario: Remove on disable

- **GIVEN** agent control is on and the skill is installed
- **WHEN** the user turns agent control off
- **THEN** the skill file SHALL be gone from both directories

#### Scenario: A file the user wrote is kept

- **GIVEN** the skills directory holds a `nergal` skill file without the marker
- **WHEN** agent control turns off, and again when it turns on
- **THEN** the file SHALL be unchanged both times

#### Scenario: Startup reconcile

- **GIVEN** the skill file is missing and agent control is on in the config
- **WHEN** the app starts
- **THEN** the skill file SHALL be written

#### Scenario: Startup removes a stale skill

- **GIVEN** a marked skill file exists and agent control is off in the config
- **WHEN** the app starts
- **THEN** the file SHALL be removed

#### Scenario: Config dir override

- **GIVEN** `CLAUDE_CONFIG_DIR` points to another directory
- **WHEN** agent control turns on
- **THEN** the skill SHALL be written under that directory, and removing it SHALL leave no empty `nergal` folder

#### Scenario: Unwritable directory

- **GIVEN** the skills directory cannot be created
- **WHEN** agent control turns on
- **THEN** the switch SHALL turn on, a warning SHALL be logged, and the result of `agent-control.set` SHALL hold `failed` for that directory while the other directory is still written

#### Scenario: Skill text is current

- **WHEN** the test suite runs
- **THEN** the embedded text SHALL name `nergal ctl help --json`, SHALL name exit codes 0 to 4, SHALL name the MCP tools `ctl` and `ctl_help`, SHALL state that the shell CLI cannot reach Nergal inside Codex's sandbox, and SHALL hold no absolute home path

### Requirement: Dialogs show what the call approves

A destructive call SHALL show the user what it acts on in readable words, not only the raw arguments. A precheck SHALL return `details`, a list of labeled lines that the confirmation dialog shows before the arguments (the `ConfirmPrompt`, the `ctl:confirm` payload and `confirmBody` of the frontend SHALL carry and render them). Every detail value comes from the database or from another agent, so the system SHALL escape control and bidi characters in it (the same escaping as `confirm_args`) and cut it, so a session named with a line break cannot forge another line, with free text cut and the escalation fields first (the direction of the FRI-687 review fixes). A call marked destructive by a precheck SHALL show that precheck's reason in the dialog sentence. The details SHALL be: for `worktree.approve`, the requester label, the kind, the preset, the agent, the branch, the `startup_command`, `allow_skip_in_cycle` and the prompt, each showing the value the approval will use and, beside an override of the approver, the value that was requested; for `session.delete` and `workspace.delete`, the name, branch, worktree path, whether the terminal is live and, for a workspace, the session count; for `session.send`, the target name, whether it escalates and the whole text; for `session.resume`, the target name, its stored preset and the whole message; for `session.create`, the name, the agent, the escalation inputs, the whole prompt and every env shell command; for a destructive `ui.action`, the session it acts on. Text an agent sends, and every value that runs as code (`startup_command`, env shell commands, the request prompt), SHALL be shown whole, escaped with the strict escape, in a scrollable block, and never cut; a value that runs as code and is longer than 300 characters is refused before the dialog, and a text longer than 16000 characters is refused with `invalid_args`.

#### Scenario: Approve shows the override

- **GIVEN** request `R1` asks for preset `default`
- **WHEN** an agent runs `worktree.approve request_id=R1 preset=bypass`
- **THEN** the dialog SHALL list the preset as `bypass (requested: default)`

#### Scenario: Approve shows the escalation

- **GIVEN** free mode is off and request `R1` asks for preset `bypass` with a `startup_command`
- **WHEN** an agent runs `worktree.approve request_id=R1`
- **THEN** the dialog SHALL list the requester, the preset `bypass` and the `startup_command` before any JSON argument

#### Scenario: Delete shows names, not ids

- **WHEN** an agent runs `session.delete session_id=S2`
- **THEN** the dialog SHALL show the session name, its branch and whether its terminal is live

#### Scenario: A forged name cannot fake a line

- **GIVEN** a session is named `x` followed by a line break and `Preset: default`
- **WHEN** an agent runs `session.delete` on it
- **THEN** the dialog SHALL show the name with the line break escaped, on one line

#### Scenario: Forced destructive call shows the precheck reason

- **GIVEN** `session.send` targets a session launched with preset `bypass`
- **WHEN** the call asks for confirmation
- **THEN** the dialog sentence SHALL say the target runs without approval prompts

#### Scenario: A command-like text asks even for an ordinary target

- **GIVEN** free mode is off and the target runs with preset `default`
- **WHEN** an agent runs `session.send` with `text="!rm -rf build"`, `session.resume` with a `message` starting with `/`, or `session.create` with a `prompt` starting with `#`
- **THEN** the call SHALL be destructive and the dialog sentence SHALL say the text runs as a command in the target agent; with free mode on there SHALL be no dialog

#### Scenario: The dialog shows the whole text

- **WHEN** a destructive `session.send`, `session.resume` or `session.create` carries a text of 5000 characters
- **THEN** the dialog SHALL list the whole text, escaped, in a scrollable block (`block: true` on the detail line) and SHALL NOT cut it; the text SHALL be at most 16000 characters (`invalid_args` above)

#### Scenario: Session lines carry the id

- **WHEN** a dialog shows a session
- **THEN** its `Session` line SHALL read `<name> (<id>)`

#### Scenario: Control bytes cannot hide the command prefix

- **GIVEN** free mode is off and the target runs with preset `default`
- **WHEN** an agent runs `session.send` with a text whose first printable character after sanitizing is `!`, behind control bytes that the sanitizer removes
- **THEN** the call SHALL be destructive, because the prefix is judged on the text as it is pasted

#### Scenario: Code that runs is never cut

- **WHEN** an agent runs `workspace.set-env-shells` with a command of 280 characters
- **THEN** the dialog arguments SHALL show all 280 characters, and a command of 301 characters SHALL return `invalid_args` before any dialog

#### Scenario: A destructive shortcut is pinned to the session the dialog named

- **WHEN** an agent runs `ui.action id=push-session` without `session_id`
- **THEN** the dialog SHALL name the active session at call time by name and id, and the window SHALL run the action only while that session is still the active one, else return `not_active`

#### Scenario: A busy target is refused before the dialog

- **WHEN** an agent runs `session.send` to a target that is not ready
- **THEN** the call SHALL return `not_ready` and no dialog SHALL open

### Requirement: An agent cannot hand the next keystroke of the user to an approval surface

`focus-worktree-gate` SHALL be `excluded` (replaced by `worktree.list` and `worktree.approve`). `palette.set open=true` SHALL open the command palette unarmed: its input SHALL NOT take focus, `Enter` SHALL NOT run an action, and the palette shortcut or a click on the input SHALL arm it and move the keyboard focus to its input. While unarmed, the arrow keys and `Enter` typed where the focus is SHALL NOT move or run anything in the palette, and `Escape` SHALL close the palette without reaching the terminal. A new worktree request SHALL show and highlight the gate without moving the keyboard focus; the user enters it with the `focus-worktree-gate` shortcut or a click. When the queue empties, focus SHALL return to the terminal only if the gate held it.

#### Scenario: Focus shortcut of the gate is not agent-facing

- **WHEN** an agent runs `ui.action id=focus-worktree-gate`
- **THEN** the call SHALL return `not_agent_facing` and the window SHALL not be called

#### Scenario: Palette opened by an agent ignores Enter

- **WHEN** an agent runs `palette.set open=true` and the user presses `Enter`
- **THEN** no action SHALL run and the palette SHALL stay open until the user arms or closes it

#### Scenario: Escape closes an unarmed palette without reaching the agent

- **GIVEN** an agent ran `palette.set open=true` while the keyboard focus is in a session terminal
- **WHEN** the user presses `Escape`
- **THEN** the palette SHALL close and the terminal SHALL receive no input

#### Scenario: Arming the palette moves the focus to its input

- **GIVEN** an agent ran `palette.set open=true` while the keyboard focus is in a session terminal
- **WHEN** the user presses the palette shortcut and then types `the`
- **THEN** the palette input SHALL read `the` and the terminal SHALL receive no input

#### Scenario: A new request does not take the keyboard

- **GIVEN** the user is typing in the terminal
- **WHEN** a worktree request arrives
- **THEN** the gate SHALL appear with an attention border and the keyboard focus SHALL stay in the terminal

### Requirement: Creating commands share one escalation rule

`session.create-worktree`, the auto-approval of `create_worktree_session` and `request_session_resume`, and the relaunch of a revived session SHALL decide with `session_escalates` on the resolved agent (the agent of the request, else the project default): `codex` with `accept-edits` and `claude-code` with `auto` escalate like `bypass`. A prompt that starts with `!`, `/` or `#` after sanitizing SHALL force a dialog (`session.create-worktree`) or the gate (auto-approval), shown whole, at most 16000 characters.

#### Scenario: Codex accept-edits asks in session.create-worktree

- **WHEN** an agent runs `session.create-worktree agent=codex permission_preset=accept-edits prompt="go"` with free mode off
- **THEN** a dialog SHALL open; with `agent` omitted the project default decides

#### Scenario: Auto-approval skips escalating requests

- **WHEN** `create_worktree_session` asks for `codex` with `accept-edits`, or for a prompt `/clear`, with agent control on and free mode off
- **THEN** the request SHALL wait in the gate and SHALL NOT be approved without the user

### Requirement: Switches are read again after the precheck

`execute` SHALL read `agent_control` again after the precheck and SHALL recompute whether the call is destructive and needs a dialog, so a user who turns free mode off while the precheck waits on the window is still asked. The permission mode a session reported SHALL be recorded only from top-level hook events, not from subagent events. The activity log SHALL keep `session.send`, `session.create`, `session.create-worktree`, `session.resume` and `worktree.auto-approve` at the evidence rank, so cheap writes cannot prune them.

#### Scenario: Free mode turned off during the precheck

- **GIVEN** free mode is on when a destructive call arrives and the user turns it off while the precheck runs
- **WHEN** the precheck ends
- **THEN** the dialog SHALL open

### Requirement: A delivered prompt holds the target until its turn starts

After a wake paste, the system SHALL record a hold on the live terminal: the owner and the `turns_started` value at the time of the paste, plus a 5 second deadline. The hold SHALL be set before the submit and by a method of `SessionDelivery` that every wake caller uses through one shared helper (`session.send`, the cross-session idle drain, the rename delivery and the outcome notes), so a fake delivery in a test exercises it. `ready_for_wake` SHALL return not-ready while a hold is set, the turn count has not passed the recorded value and the deadline has not passed. `begin_turn` (the `UserPromptSubmit` path), an owner change and the end of the terminal (`release_notes`) SHALL clear it. This changes the behavior of the existing drain: a second wake between the paste and the turn start now waits. The drain SHALL keep reserving its turn for note clearing as before.

#### Scenario: Two sends in a row

- **GIVEN** an idle agent and a first `session.send` that returned `delivered`
- **WHEN** a second `session.send` arrives before the agent reports the turn start
- **THEN** the second SHALL return `not_ready` with the reason `in_flight`

#### Scenario: The hold ends with the turn

- **GIVEN** a hold is set and the agent then reports the start of its turn and goes idle
- **WHEN** a second `session.send` arrives
- **THEN** it SHALL be delivered

#### Scenario: The hold expires

- **GIVEN** a hold is set and the agent never reports a turn start
- **WHEN** 5 seconds pass and a `session.send` arrives
- **THEN** it SHALL be delivered

#### Scenario: Drain waits for the hold

- **GIVEN** a cross-session note is queued and a `session.send` was just delivered
- **WHEN** the idle drain runs before the turn starts
- **THEN** it SHALL deliver nothing until the hold ends

### Requirement: Sessions inside a delete grace window are not targets

While a session or a workspace is inside its delete grace window, the backend SHALL ask the webview which ids are pending and SHALL return `pending_delete` for `session.send`, `session.open`, `session.resume`, `ui.action` with that `session_id`, `pane.split` with a `session_id` and `workspace.create` of that path. A workspace inside its grace window SHALL make every one of its sessions pending too (`ui.pending-deletes` lists them), and a workspace sent to the window by the backend (`ui.workspace-upsert`) SHALL carry the same runtime fields as `get_workspaces` and SHALL NOT show a workspace or a session that is inside its grace window. Without a ready webview there is no window and so no grace window; the check SHALL pass and the command SHALL continue (the commands that need the window, such as `session.delete`, still return `frontend_unavailable`). The delete handlers SHALL verify that the id is present in the window and SHALL return `pending_delete` when the id is already in the grace window, and `not_in_window` (with the hint to reload the window) when the id exists in the database but the window does not list it (a session created with `shown: false`); neither answers `scheduled: true`.

#### Scenario: Send to a session being deleted

- **GIVEN** `session.delete` scheduled `S2` and its Undo window is open
- **WHEN** an agent runs `session.send session_id=S2`
- **THEN** the error reason SHALL be `pending_delete` and nothing SHALL be pasted


#### Scenario: Other targets of a session being deleted

- **GIVEN** session `S2` is inside its delete grace window
- **WHEN** an agent runs `session.open session_id=S2`, `pane.split session_id=S2` or `ui.action id=open-git session_id=S2`
- **THEN** each error reason SHALL be `pending_delete` and the window SHALL NOT be called

#### Scenario: A workspace in its window takes its sessions with it

- **GIVEN** workspace `W1` is inside its delete grace window and `S2` belongs to it
- **WHEN** an agent runs `session.send session_id=S2 text=hi`
- **THEN** the error reason SHALL be `pending_delete` and nothing SHALL be pasted

#### Scenario: Double delete

- **GIVEN** `S2` is already inside its grace window
- **WHEN** an agent runs `session.delete session_id=S2` again
- **THEN** the result SHALL be `pending_delete` and no second window SHALL start

#### Scenario: Session not listed by the window

- **GIVEN** session `S9` exists in the database and the window does not list it
- **WHEN** an agent runs `session.delete session_id=S9`
- **THEN** the error reason SHALL be `not_in_window` and nothing SHALL be scheduled

### Requirement: Layout state is exact after a call

`layout.set` SHALL drive the real panel controls and not the size mirrors. `Workspace` SHALL apply a `sidebar` or `right_panel` request by calling `collapse()` or `expand()` on the panel reference, after checking `isCollapsed()`, through one helper that does not touch the focus (it SHALL NOT call `handleToggleRight`, which moves focus to the panel or the terminal). Applying a sidebar request SHALL clear the automatic preset collapse flag, as the sidebar toggle does. The collapsed flags SHALL stay derived from the panel size (`onResize`), `layout.get` SHALL read them, and `layout.set` SHALL answer after the flag shows the requested state or after 500 milliseconds, with `applied: false` in that case. A `fullscreen` request SHALL write the existing fullscreen atom, which is the control itself. Two calls in the same tick SHALL be idempotent because each checks `isCollapsed()` before it acts. A handler that opens a view for an agent SHALL NOT move the DOM focus, and `ui.action` with `zone` SHALL restore the previous focus zone after the handler ends.

#### Scenario: Two layout calls in a row

- **WHEN** an agent runs `layout.set sidebar=collapsed` twice without waiting
- **THEN** the sidebar SHALL be collapsed and `layout.get` SHALL report `collapsed`

#### Scenario: Focus zone is restored

- **GIVEN** the user types in the terminal zone
- **WHEN** an agent runs `ui.action id=next-tab zone=panel`
- **THEN** after the action the focus zone SHALL be `terminal` again, and Ctrl+W of the user SHALL act on the terminal zone

#### Scenario: Other session is refused

- **GIVEN** session `A` is active
- **WHEN** an agent runs `ui.action id=open-diff session_id=B`
- **THEN** the error reason SHALL be `not_active`, the hint SHALL name `session.open`, and `A` SHALL stay active

#### Scenario: Panel request uses the real control

- **GIVEN** the right panel is open
- **WHEN** an agent runs `layout.set right_panel=collapsed`
- **THEN** the panel SHALL collapse through the panel reference without moving the focus, and `layout.get` SHALL report `collapsed`

### Requirement: Unique ids for sessions created in a burst

`session.create` SHALL build its ids and worktree slug from a stamp that is unique within the process (the build stamp of the worktree gate), and SHALL remove the worktree it built when the database insert fails.

#### Scenario: Two creates in the same second

- **WHEN** two `session.create` calls for one workspace run within one second
- **THEN** two sessions SHALL exist with different ids and different worktree paths

#### Scenario: Insert failure leaves no worktree

- **GIVEN** the database insert of a new session fails
- **WHEN** `session.create` ends
- **THEN** the worktree it built SHALL be removed

#### Scenario: Approve obeys the spawn guard

- **GIVEN** the worktree cap is reached and request `R1` waits at the gate
- **WHEN** an agent runs `worktree.approve request_id=R1` and the user clicks "Allow"
- **THEN** the error reason SHALL be `worktree_limit` and no worktree SHALL be built

#### Scenario: Resume of an escalating session asks

- **GIVEN** free mode is off and the stored options of session `S5` hold preset `bypass`
- **WHEN** an agent runs `session.resume session_id=S5` with no message
- **THEN** the dialog SHALL appear and show the stored preset

#### Scenario: Message needs a session requester

- **WHEN** an external caller runs `session.resume session_id=S5 message="go"`
- **THEN** the error reason SHALL be `message_unavailable` and the session SHALL stay dormant

#### Scenario: Codex preset target asks

- **GIVEN** free mode is off and the target session runs under a Codex preset launched with approval set to never
- **WHEN** an agent runs `session.send` to it
- **THEN** the dialog SHALL appear

#### Scenario: Relative workspace path

- **WHEN** an agent runs `workspace.create path=.`
- **THEN** the error reason SHALL be `path_not_absolute` and no workspace SHALL be created

#### Scenario: Stored path was not canonical

- **GIVEN** a workspace stored before this change as `/work/api/`
- **WHEN** an agent runs `workspace.create path=/work/api`
- **THEN** the result SHALL be that workspace with `created: false`

#### Scenario: Equivalent paths are one workspace

- **GIVEN** workspace `W1` exists for `/work/api`
- **WHEN** an agent runs `workspace.create` with `/work/api/` or with a symlink to it
- **THEN** the result SHALL be `W1` with `created: false`

#### Scenario: Search over the length limit

- **WHEN** an agent runs `session.search-output` with a query of 300 characters
- **THEN** the error reason SHALL be `query_too_long`

#### Scenario: Search groups by row

- **GIVEN** a terminal row holds the word `error` three times
- **WHEN** an agent searches `error`
- **THEN** the result SHALL hold one match for that row, with the whole line as `text`

#### Scenario: Discard is reported

- **GIVEN** a dirty tab and a pinned note tab
- **WHEN** an agent runs `tab.close` on each without `discard`
- **THEN** the results SHALL be `tab_dirty` and `tab_pinned`, and with `discard=true` the dirty tab SHALL close

#### Scenario: Action with no effect

- **GIVEN** no port is open
- **WHEN** an agent runs `ui.action id=toggle-ports`
- **THEN** the result SHALL hold `ran: true` and `effect: false` with a reason

#### Scenario: Frozen action

- **WHEN** an agent runs `ui.action id=open-clickup`
- **THEN** the error reason SHALL be `frozen`

#### Scenario: Default agent is a registered agent

- **WHEN** an agent runs `settings.set key=default_agent value=Claude-Code`
- **THEN** the call SHALL return `invalid_args` and the stored value SHALL NOT change

#### Scenario: The agent the dialog named is the agent that launches

- **GIVEN** `default_agent` is `codex` and an agent runs `session.create-worktree permission_preset=accept-edits` without `agent`
- **WHEN** the user allows the dialog
- **THEN** the dialog SHALL name `codex` and the request SHALL carry `agent=codex`, whatever `default_agent` becomes meanwhile

#### Scenario: A destructive ui.action does not close a shell pane

- **WHEN** a shell pane is focused and an agent runs `ui.action id=close-session`, `close-pane` or `close-tab` (outside the panel zone)
- **THEN** the call SHALL return `shell_pane` and nothing SHALL close

#### Scenario: Deny names the caller

- **WHEN** an agent runs `worktree.deny` on a request filed by session `A`
- **THEN** `A` SHALL read that ctl denied it, naming the caller, and not that the user denied it

### Requirement: Opening a dormant session asks when it relaunches escalated

`session.open` of a session without a live terminal relaunches it with its stored launch options. The command SHALL be destructive when `session_escalates` is true for those options, for every agent (a Codex `Accept edits` or a Claude Code `auto` session included), through the same precheck as `session.resume`. The inline check that FRI-687 added to `run_call` for bypass options SHALL move into that precheck.

#### Scenario: Open a dormant auto session

- **GIVEN** free mode is off and session `S6` is dormant and stored with the Claude Code `auto` preset
- **WHEN** an agent runs `session.open session_id=S6`
- **THEN** the dialog SHALL appear before the session relaunches

### Requirement: Creating commands share one ticket rule

`session.create`, `session.create-worktree`, `session.resume` and `worktree.approve` SHALL take their spawn ticket with `try_acquire` when a dialog confirmed the call and with `try_acquire_auto` otherwise, and an auto ticket SHALL register the session it starts.

#### Scenario: Plain create counts towards the auto cap

- **GIVEN** ten sessions started without a dialog are live
- **WHEN** an agent runs `session.create` with no escalation input
- **THEN** the error reason SHALL be `rate_limited`

#### Scenario: Session in a non-git workspace

- **GIVEN** workspace `W2` is not a git repository
- **WHEN** an agent runs `session.create workspace_id=W2 name=x`
- **THEN** a repository-root session SHALL be created and the call SHALL NOT fail for an unavailable worktree count

### Requirement: Coverage of sessions, workspaces and layout

Every Tauri command and shortcut action that the ledger tagged `pending` for FRI-688 SHALL be `covered` (with its ctl command), `not_agent_facing` (with a reason) or re-tagged to the sub-issue of its domain. No `pending` entry SHALL name FRI-688. The ledger SHALL cover the shortcut actions of the sub-issues FRI-689 and FRI-690 with `ui.action` where this change makes them runnable, and SHALL keep `open-clickup` frozen. A shortcut that `ui.action` runs SHALL be `Covered("ui.action")`; one that `ui.action` excludes SHALL point to its dedicated command, or be `not_agent_facing` when none replaces it. A test SHALL compare the ledger with the `ui.action` table and fail with a `Fix:` message when they disagree. The Tauri commands `set_workspace_openspec_dir`, `set_workspace_plans_dir` and `init_git_repo` SHALL be `covered` by the workspace commands (FRI-689 expects them here). `get_workspace_openspec_dir` and `get_workspace_plans_dir` belong to FRI-689 (`openspec.dirs`) and the `search` row to FRI-689, and the nine `cross_session_*` rows to FRI-690; this change SHALL NOT cover them.

#### Scenario: No pending entry for this sub-issue

- **WHEN** the test suite runs
- **THEN** no ledger entry SHALL be `pending` with `FRI-688`

#### Scenario: Session and workspace commands are covered

- **WHEN** the test suite runs
- **THEN** the ledger SHALL map `create_workspace` to `workspace.create`, `delete_session` to `session.delete`, `rename_session` to `session.rename`, `deliver_prompt_to_session` to `session.send`, `terminal_search` to `session.search-output` (it is `not_agent_facing` today), `create_session` to `session.create` (it is `covered` by `session.create-worktree` today) and `approve_worktree_request` to `worktree.approve`

#### Scenario: Shortcut actions are covered

- **WHEN** the test suite runs
- **THEN** every shortcut id SHALL be `covered` by `ui.action` or by a named command, `not_agent_facing` with a reason, or `frozen`, and none SHALL be `pending` with `FRI-688`

#### Scenario: Re-tag keeps a reason

- **WHEN** the test suite runs
- **THEN** every `pending` entry SHALL name a sub-issue other than FRI-688

### Requirement: A session with browser control is a target that escalates

A session whose browser permission is on SHALL count as a target that escalates, like a session that runs without approval prompts, because a prompt sent to it would run with the browser authority the user gave to that session alone. `session.send`, `session.resume` and the MCP tool `request_session_resume` (its auto-approval) SHALL therefore ask the user once while free mode is off, through the same escalation seam as a bypassed target. The dialog of `session.send` and `session.resume` SHALL carry the line `Browser control: on`. Free mode SHALL still run these without a dialog. A session without the permission SHALL NOT be affected. The worktree gate that a resume request waits in SHALL NOT show a browser line: a target whose agent is dead has already lost the permission, so the gate only differs from the dialog in a case that does not occur in normal use.

#### Scenario: Sending a prompt to a session with browser control asks the user

- **GIVEN** agent control is on, free mode is off and session `S4` is live with its browser permission on
- **WHEN** an agent in session `S1` runs `session.send session_id=S4 text=...`
- **THEN** the user SHALL be asked once, the dialog SHALL carry the line `Browser control: on`, and nothing SHALL be pasted when the user denies

#### Scenario: Sending a prompt to a session without browser control does not ask

- **GIVEN** session `S4` is live and only another session has the browser permission
- **WHEN** an agent runs `session.send session_id=S4 text=hi`
- **THEN** no dialog SHALL be shown and the text SHALL be delivered

#### Scenario: Free mode sends to a session with browser control without a dialog

- **GIVEN** free mode is on and session `S4` has its browser permission on
- **WHEN** an agent runs `session.send session_id=S4 text=hi`
- **THEN** no dialog SHALL be shown and the text SHALL be delivered

#### Scenario: Resuming a session with browser control asks the user

- **GIVEN** agent control is on, free mode is off and session `S5` has its browser permission on
- **WHEN** an agent runs `session.resume session_id=S5`
- **THEN** the user SHALL be asked once with the line `Browser control: on`, and the session SHALL NOT be resumed when the user denies

#### Scenario: A resume of a session with browser control waits in the gate

- **GIVEN** agent control is on, free mode is off, `auto_approve` is available and session `T` has its browser permission on
- **WHEN** a session requests `request_session_resume` for `T`
- **THEN** the request SHALL be pending in the gate with `auto_approve` false and no session SHALL be spawned

#### Scenario: A resume of a session without browser control is still approved at once

- **GIVEN** the same setup with the browser permission of `T` off
- **WHEN** a session requests `request_session_resume` for `T`
- **THEN** the request SHALL be auto-approved and the resume SHALL start

#### Scenario: Free mode approves a resume of a session with browser control at once

- **GIVEN** free mode is on and session `T` has its browser permission on
- **WHEN** a session requests `request_session_resume` for `T`
- **THEN** the request SHALL be auto-approved
