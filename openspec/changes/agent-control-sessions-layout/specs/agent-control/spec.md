## ADDED Requirements

### Requirement: Workspace commands

The system SHALL provide these workspace commands, all gated by agent control like every `ctl` command.

- `workspace.get` (read-only) SHALL take `{"workspace_id": string}` and return the workspace row (`id`, `name`, `repo_path`, `is_git`), its sessions, `openspec_dir` (`{configured, default_dir}`), `plans_dir` (`{configured, default_dir}`) and `env_shell_suggestions`. An unknown id SHALL return `unknown_workspace`.
- `workspace.create` SHALL take `{"path": string}`. A path that is not a directory SHALL return `invalid_args`. A path that already is a workspace SHALL return that workspace with `created: false` and SHALL NOT create a second row. Otherwise it SHALL create the workspace with the id and name rules of the Tauri command `create_workspace` and return `{workspace, created: true, shown}`, where `shown` tells whether the open window now lists it. A non-git directory SHALL create a workspace with `is_git: false`.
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

- `session.create` SHALL take `{"workspace_id": string, "name": string, "agent"?: string, "launch_options"?: {"permission_preset"?, "startup_command"?, "allow_skip_in_cycle"?}, "env_shells"?: [{"label", "command", "cwd"?}], "prompt"?: string, "placement"?: "focused"|"side"}`. It SHALL create the session with the rules of the Tauri command `create_session` (the first session of a workspace uses the repository root, later sessions of a git workspace get a worktree), SHALL queue `prompt` as the session's first turn when it is non-blank, SHALL open the session with `placement` (default `focused`) and SHALL return `{session_id, name, workspace_id, worktree_path, opened, activation}` as `session.create-worktree` does. A blank `name` SHALL return `invalid_args`, an unknown workspace `unknown_workspace`, an unknown agent `invalid_args`. When the agent is omitted, the agent of the project (`agent_overrides`, then `default_agent`, then Claude Code) SHALL be used. It SHALL check the spawn limits of `session.create-worktree` before the dialog and again before it builds, and SHALL hold a spawn ticket while it builds.
- `session.rename` SHALL take `{"session_id": string, "name": string}`. A blank name or a name over 200 characters SHALL return `invalid_args`. It SHALL rename through the same path as the sidebar (a Codex session also gets its rename delivered) and update the window.
- `session.delete` SHALL take `{"session_id": string}`, validate it, and schedule the deletion through the same grace window as the sidebar. It SHALL return `{scheduled: true, finalizes_in_ms}`. An unknown id SHALL return `unknown_session`. The last repository-root session of a workspace SHALL return `last_root_session`, as the Tauri command refuses it. It SHALL return `frontend_unavailable` and delete nothing when the webview is not ready. Its rule is `always`.
- `session.set-env-shells` SHALL take `{"session_id": string, "env_shells": [{"label", "command", "cwd"?}]}`.
- `session.search-output` (read-only) SHALL take `{"session_id": string, "query": string, "case_sensitive"?: bool, "limit"?: integer}` and search the screen and scrollback of that session's terminal. `limit` SHALL default to 20 and SHALL NOT exceed 100. It SHALL return `{matches: [{row, text}], truncated}` with each `text` cut to 200 characters. A blank query SHALL return `invalid_args`. A session without a terminal SHALL return `not_live`.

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

The command SHALL be destructive when the target session was launched with `permission_preset: bypass`, because the prompt then runs with no approval. `execute` SHALL learn this in a precheck (after `authorize::decide`, before the dialog) that reads the target's stored launch options; a precheck that marks a call destructive SHALL follow the destructive rule (a dialog unless free mode is on) and SHALL set `destructive` in the activity entry. A target that is not in the database SHALL return `unknown_session` from the same precheck.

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

- **GIVEN** agent control is on, free mode is off, and session `S1` runs with the default preset
- **WHEN** an agent runs `session.send session_id=S1 text="hi"` while `S1` is idle
- **THEN** no dialog SHALL appear

### Requirement: Resume an inactive session

`session.resume` SHALL take `{"session_id": string, "message"?: string, "placement"?: "focused"|"side"}`. It SHALL revive an existing session that has no live terminal and no open tab, in its own worktree, with the machinery of the gated `request_session_resume` approval, and SHALL open it. A non-blank `message` SHALL reach the revived session as the relayed, advisory-labeled message that gated resume uses, naming the caller as the requester (an external caller is named by its label). A live session SHALL return `session_live` with a hint to use `session.send`. A session whose tab is still open on a dead terminal SHALL return `tab_open` with a hint to close it first. An unknown session SHALL return `unknown_session`. The command SHALL count towards the per-caller rate limit and SHALL NOT be subject to the worktree cap or the disk check. Its rule is `never`: the revived session keeps the launch options it already had.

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
- `worktree.approve` SHALL take `{"request_id": string, "prompt"?: string, "branch"?: string, "preset"?: string, "agent"?: string}`. It SHALL approve with the same core as the gate button, with the same edits, SHALL open the resulting session, and SHALL return `{session_id, name, workspace_id, kind}`. A request that is not pending SHALL return `unknown_request`. A request whose requester is the caller's own session SHALL return `self_approval` and SHALL NOT run, so a requester cannot approve itself. Its rule is `always`. It SHALL respect `agent_spawned_worktrees.enabled` as the gate does.
- `worktree.deny` SHALL take `{"request_id": string}` and deny with the same core as the gate button. The requester SHALL receive the `denied` outcome. A request that is not pending SHALL return `unknown_request`. Its rule is `never`.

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
- `panel.open` SHALL take `{"view": "plan"|"file"|"diff"|"spec"|"git"|"browser"|"obsidiannote"|"linear"|"crosssession"|"agentactivity"}` and open that right-panel view for the active session. It SHALL NOT toggle: opening an open view keeps it open. It SHALL expand a collapsed right panel. Another value SHALL return `unknown_view`. It SHALL NOT apply the missing-configuration guards of the matching shortcut (no Linear key, cross-session off): the view shows its own empty state.
- `panel.close` SHALL close the standalone view of the right panel.
- `tab.list` (read-only) SHALL return the right-panel document tabs of the active session (`id`, `type`, `label`, `pinned`, `dirty`, `active`) and the count of reopenable closed tabs.
- `tab.open` SHALL take `{"type": "file"|"diff"|"transcript", "path"?: string, "session_id"?: string}` and open a document tab of the active session. `file` and `diff` SHALL need `path`, `transcript` SHALL need `session_id`, otherwise `invalid_args`.
- `tab.close` SHALL take `{"tab_id"?: string, "discard"?: bool}` (default: the active tab). A dirty tab SHALL return `tab_dirty` unless `discard` is `true`. It is destructive when `discard` is `true`. A pinned Obsidian note SHALL return `tab_pinned` as the UI does.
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

`ui.action` SHALL take `{"id": string, "session_id"?: string, "zone"?: "terminal"|"panel"|"sidebar"}`. It SHALL run the same handler the keyboard runs for that id, in the webview. When `session_id` is set, the system SHALL make that session the active session first and SHALL return `unknown_session` or `not_open` when it cannot. When `zone` is set, the system SHALL set the focus zone before the handler runs, so a zone-dependent action (`next-tab`, `prev-tab`, `close-tab`, `reopen-tab`, `toggle-reading-mode`) is deterministic. An id that is not a shortcut action SHALL return `unknown_action`. An id classified `excluded` SHALL return `not_agent_facing` with the replacing command in the hint. The result SHALL be `{id, ran: true}`.

The classification SHALL live in one table in the backend, with one row per shortcut id. A test SHALL read the shortcut ids from `src/stores/shortcuts.ts` and SHALL fail when an id has no row or a row has no id. The table SHALL mark `close-session`, `close-pane`, `save-file`, `revise-or-resolve`, `ship-session`, `push-session`, `complete-merge` and `clear-completed-tasks` as `always` destructive, and `close-tab` as destructive unless `zone` is `panel`. The actions `leader`, `focus-left`, `focus-right`, `focus-terminal`, `focus-panel`, `nav-up`, `nav-down`, `terminal-find`, `browser-focus-url`, `open-agent-activity` and `command-palette` SHALL be `excluded`. `open-clickup` is frozen and SHALL NOT be runnable. Every other action SHALL be `never` destructive.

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

#### Scenario: Target a session

- **GIVEN** sessions `A` (active) and `B` are open
- **WHEN** an agent runs `ui.action id=open-diff session_id=B`
- **THEN** `B` SHALL be the active session and its Diff view SHALL be open

#### Scenario: Zone makes a tab action deterministic

- **GIVEN** the focus zone is `terminal` and the right panel holds two tabs
- **WHEN** an agent runs `ui.action id=next-tab zone=panel`
- **THEN** the next right-panel tab SHALL become active

#### Scenario: Closing a session tab asks unless the zone is the panel

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `ui.action id=close-tab` and then `ui.action id=close-tab zone=panel`
- **THEN** the first call SHALL raise the dialog and the second SHALL NOT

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

In addition to the rules of the first command set, the rules of these commands SHALL be: `always` for `workspace.delete`, `session.delete`, `worktree.approve`, `pane.close-shell` and `quake.shell-close`; `depends` for `workspace.set-openspec-dir` and `workspace.set-plans-dir` (a non-blank `dir`), `workspace.set-env-shells` and `session.set-env-shells` (an entry with a non-blank `command`), `session.create` (an escalation input as in `session.create-worktree`, or an env shell entry with a non-blank `command`), `session.send` (the target runs with `permission_preset: bypass`, decided in a precheck), `tab.close` (`discard` is `true`) and `ui.action` (the table of "Run any shortcut action by id"); `never` for every other new command. A flat `permission_preset`, `startup_command` or `allow_skip_in_cycle` argument SHALL count as the same input in `launch_options`. A new command SHALL declare its rule in the registry in the change that adds it.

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

Nergal SHALL keep one skill file for agents in the repository (`src-tauri/resources/agent-skill/nergal/SKILL.md`) and compile it into the binary. The skill SHALL tell an agent to prefer the MCP tools `ctl` and `ctl_help` when the `nergal` MCP server is present and to use `nergal ctl` from the shell otherwise. It SHALL say that inside Codex's sandbox the shell CLI cannot reach Nergal, so Codex uses the MCP tool, and that Claude Code's optional sandbox may block unix sockets too, in which case the MCP tool applies. The skill SHALL also tell an agent when to use agent control, to read `nergal ctl help --json` as the source of truth, the two switches, the exit codes, how identity works, the confirmation behavior and `--timeout`, and SHALL carry examples for "create a worktree session and tell it to do Y", "change the theme", "send a prompt to a session", "open a view" and "approve a worktree request". It SHALL NOT copy the command list.

When agent control turns on, by any path, Nergal SHALL write the same skill into both user skills directories, the one of Claude Code and the one of Codex (`.agents/skills` under the home directory), and when it turns off SHALL remove it from both. Each directory SHALL be handled on its own: a failure in one SHALL NOT stop the other. The written file SHALL begin with YAML frontmatter that states `name` and `description` (both agents require them) and SHALL carry a marker comment on the line after the frontmatter that says Nergal manages it. Removal SHALL delete only a file that carries the marker and SHALL leave any other file in that directory alone. A write SHALL be idempotent and atomic. At startup Nergal SHALL reconcile: install when agent control is on and the file is absent or differs, remove when it is off and a marked file exists. A failure SHALL be logged and SHALL NOT fail the switch change; the `agent-control.set` result SHALL carry `skill` with the values `installed`, `removed`, `unchanged` or `failed` for each agent (`claude` and `codex`). A file without the marker SHALL NOT be overwritten and SHALL return `skill: "failed"` with a note.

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

#### Scenario: Unwritable directory

- **GIVEN** the skills directory cannot be created
- **WHEN** agent control turns on
- **THEN** the switch SHALL turn on, a warning SHALL be logged, and the result of `agent-control.set` SHALL hold `failed` for that directory while the other directory is still written

#### Scenario: Skill text is current

- **WHEN** the test suite runs
- **THEN** the embedded text SHALL name `nergal ctl help --json`, SHALL name exit codes 0 to 4, SHALL name the MCP tools `ctl` and `ctl_help`, SHALL state that the shell CLI cannot reach Nergal inside Codex's sandbox, and SHALL hold no absolute home path

### Requirement: Coverage of sessions, workspaces and layout

Every Tauri command and shortcut action that the ledger tagged `pending` for FRI-688 SHALL be `covered` (with its ctl command), `not_agent_facing` (with a reason) or re-tagged to the sub-issue of its domain. No `pending` entry SHALL name FRI-688. The ledger SHALL cover the shortcut actions of the sub-issues FRI-689 and FRI-690 with `ui.action` where this change makes them runnable, and SHALL keep `open-clickup` frozen. The Tauri commands `get_workspace_openspec_dir`, `set_workspace_openspec_dir`, `get_workspace_plans_dir`, `set_workspace_plans_dir` and `init_git_repo` SHALL be `covered` by the workspace commands.

#### Scenario: No pending entry for this sub-issue

- **WHEN** the test suite runs
- **THEN** no ledger entry SHALL be `pending` with `FRI-688`

#### Scenario: Session and workspace commands are covered

- **WHEN** the test suite runs
- **THEN** the ledger SHALL map `create_workspace` to `workspace.create`, `delete_session` to `session.delete`, `rename_session` to `session.rename`, `deliver_prompt_to_session` to `session.send`, `terminal_search` to `session.search-output` and `approve_worktree_request` to `worktree.approve`

#### Scenario: Shortcut actions are covered

- **WHEN** the test suite runs
- **THEN** every shortcut id SHALL be `covered` by `ui.action` or by a named command, `not_agent_facing` with a reason, or `frozen`, and none SHALL be `pending` with `FRI-688`

#### Scenario: Re-tag keeps a reason

- **WHEN** the test suite runs
- **THEN** every `pending` entry SHALL name a sub-issue other than FRI-688
