## Context

`agent-control-foundation` (FRI-687, being built on this branch) gives agents `nergal ctl`: one registry (`src-tauri/src/ctl/registry.rs`), the `nergal/ctl` method on the MCP socket, the two switches, a confirmation dialog with caps, the backend-to-frontend bridge (`CtlHost::frontend_call`), the activity log, and fourteen commands. This change adds the domain the user named first in FRI-679: workspaces, sessions, the worktree gate and the window layout. It also finishes the exposure work that FRI-687 left out on purpose: the MCP tools and a skill.

Facts that shape the design, all read from the working tree of the branch (FRI-687 is not merged, so every `ctl/` line number can move; each is marked "re-verify after merge" in `implementation.md`):

- Workspace and session mutations are Tauri commands that take `tauri::State` (`commands/workspaces_sessions.rs:130`, `:246`, `:409`, `:465`, `:688`, `:829`). Only `rename_session_inner` (`:842`) is free of Tauri types. The worktree gate already has the pattern to copy: `approve_worktree_core` (`mcp/worktree_sessions.rs:923`) wraps a Tauri command (`:826`).
- Deleting a workspace or a session is a frontend flow with a 5 s Undo window plus 2 s slack (`stores/pendingDeletes.ts:135`, `:242`). The Tauri delete runs when the window ends. A backend-only delete would skip the Undo toast, the PTY teardown (`terminalService.destroy`) and the pane cleanup.
- Window layout is Jotai state: panes (`stores/panes.ts`), right-panel views and tabs (`stores/rightPanel.ts`), quake (`stores/quake.ts`), zen (`stores/zenMode.ts`). The sidebar collapsed flag is React state inside `Workspace.tsx:62`, with no atom, so no code outside that component can read it.
- A shortcut action is a closure in `shortcutRegistryAtom` (`stores/shortcuts.ts:529`). Many read the DOM focus zone, and `togglePanel` (`:165`) toggles instead of opening.
- A cross-session wake pastes only when `SessionDelivery::ready_for_wake` returns an owner and `draft_clean` holds (`mcp/delivery.rs:51`, `:74`; the same two checks guard `deliver_rename`, `:399`).
- The MCP `tools/call` path resolves identity but not the caller label that `execute` needs, and it is gated by `mcp_server_enabled` (`mcp/mod.rs:501-540`). Only the `nergal/ctl` arm of `handle_connection` builds a `CallerInfo` and watches the connection (`mcp/mod.rs:983-1025`).

The user settled: the switches, one-click enabling, free mode, an always-on log, same-uid external callers, auto-approval of agent worktrees, ONE generic MCP tool `ctl` plus a read-only `ctl_help` with honest annotations, and a skill in this sub-issue.

## Goals / Non-Goals

**Goals:**
- Every workspace, session and layout action of the inventory in FRI-679 is reachable by `nergal ctl` and by the `ctl` MCP tool, each with a destructive rule.
- `ui.action` runs every shortcut action by id and classifies each one, so the 79 actions of the ledger leave `pending`.
- `session.send` delivers a prompt to a live session only when the agent is ready.
- An agent learns the CLI exists: a skill written when agent control turns on, and a paragraph in the MCP `instructions`.
- Backend cores without `tauri::State`, so the logic is tested headless.

**Non-Goals:**
- Git, ship, PR, plans, tasks, files and OpenSpec artifacts (FRI-689). Linear, Obsidian, browser, scratchpad, notifications history, cross-session thread commands, summaries, keymap, custom themes, hooks setup and updater (FRI-690).
- Raw terminal input. `write_to_session_pty` and the `terminal_*` transport stay out; `session.send` is the supported way to talk to a session.
- A hard boundary against a same-uid agent (unchanged, see FRI-687 Security model).
- Project-scope skills (`.agents/skills` in a repo) and admin-scope skills. Only the two user directories are written.
- ClickUp (frozen). `open-clickup` stays `frozen` and is not runnable.

## Architecture

```mermaid
flowchart LR
  subgraph Callers["Callers (same uid)"]
    CLI["nergal ctl ..."]
    MCP["MCP tool ctl / ctl_help"]
  end
  subgraph Daemon["MCP daemon"]
    R["route: nergal/ctl or tools/call ctl"]
    CW["close watch (cancel token)"]
    EX["execute: lookup, validate, decide"]
    PC["precheck: spawn guard, send target, approve request"]
    CF["confirm dialog (unless free mode)"]
    BE["backend executor + core fn"]
    L["activity log (transport cli or mcp)"]
  end
  subgraph Web["Webview"]
    FH["frontend handlers (panes, tabs, panel, quake, zen, ui.action)"]
    IN["internal ui.* handlers (upsert, rename, delete, reorder)"]
  end
  CLI --> R
  MCP --> R
  R --> CW
  R --> EX --> PC --> CF --> BE
  PC -. "may mark the call destructive" .-> CF
  EX -- "executor = frontend" --> FH
  BE -- "reflect the change" --> IN
  BE -- "delete = validate, then schedule" --> IN
  EX --> L
```

```mermaid
stateDiagram-v2
  [*] --> Lookup
  Lookup --> Refused: unknown_session / self_send / invalid_args
  Lookup --> TargetPrecheck
  TargetPrecheck --> Ask: target runs with preset bypass and free mode is off
  TargetPrecheck --> Ready
  Ask --> Refused: Deny / timeout / cancelled
  Ask --> Ready: Allow
  Ready --> NotLive: no live agent terminal
  Ready --> NotReady: running, not raw mode, wrong group, foreign reader, dirty draft, send in flight
  Ready --> Deliver: ready_for_wake and draft_clean
  Deliver --> Delivered: paste + settle + submit confirmed
  Deliver --> DeliveryFailed: paste or submit failed
  NotLive --> [*]
  NotReady --> [*]
  Delivered --> [*]
  DeliveryFailed --> [*]
  Refused --> [*]
```

```mermaid
sequenceDiagram
  participant S as Settings or ctl
  participant C as config (agent_control)
  participant K as agent_skill::sync
  participant F as skills directory of Claude Code
  S->>C: update enabled true
  S->>K: sync(true)
  K->>F: write SKILL.md (marker, atomic) if absent or different
  S->>C: update enabled false
  S->>K: sync(false)
  K->>F: remove SKILL.md only when it carries the marker
  Note over K,F: startup runs sync(config.enabled) once
```

## Decisions

### D1. The command set, by executor

Backend commands run where a core can be tested headless. Frontend commands are state of the window. A mutation that changes what the window shows is a backend command that then calls an internal `ui.*` frontend command (`public: false`, like `session.activate-new` of FRI-687). The registry holds 42 public commands and 7 internal ones.

| Command | Executor | Destructive | Reuses (`path:line`, re-verify) |
|---|---|---|---|
| `workspace.get` | backend | never | `commands/workspaces_sessions.rs:187` (`get_workspaces` DB call), `workspaces_sessions.rs:1161` (the directory getters belong to FRI-689 `openspec.dirs`) |
| `workspace.create` | backend, then `ui.workspace-upsert` | never | `workspaces_sessions.rs:130` (new `create_workspace_core`) |
| `workspace.delete` | backend validates, then `ui.workspace-delete` | always | `stores/pendingDeletes.ts:242` `deleteWorkspaceWithGraceAction` |
| `workspace.reorder` | backend, then `ui.workspaces-reordered` | never | `workspaces_sessions.rs:409`, `db/workspaces.rs:102` |
| `workspace.set-openspec-dir` | backend, then `ui.openspec-retarget` | depends: `dir` non-blank | `commands/openspec.rs:305` |
| `workspace.set-plans-dir` | backend | depends: `dir` non-blank | `commands/openspec.rs:351` |
| `workspace.set-env-shells` | backend | depends: a non-blank command | `workspaces_sessions.rs:1171` |
| `workspace.init-git` | backend, then `ui.workspace-upsert` | never | `commands/git.rs:9` |
| `session.create` | backend (spawn guard), then `session.activate-new` | depends: escalation input or env shell command | `workspaces_sessions.rs:465` (new `create_session_core`), `pty.rs:2645` |
| `session.rename` | backend, then `ui.session-renamed` | never | `workspaces_sessions.rs:842` |
| `session.delete` | backend validates, then `ui.session-delete` | always | `stores/pendingDeletes.ts:142`, `workspaces_sessions.rs:572` |
| `session.send` | backend | depends: escalating target (precheck) | `mcp/delivery.rs:51`, `:74`, `:379`, `agents/state.rs:517` |
| `session.resume` | backend, then `session.activate-new` | depends: stored options escalate (precheck) | `mcp/worktree_sessions.rs:1261`, `:1210`, `refresh_resume_escalation` |
| `session.set-env-shells` | backend | depends: a non-blank command | `workspaces_sessions.rs:1150` |
| `session.search-output` | backend | never | `pty.rs:3575` (new `terminal_search_core`) |
| `worktree.list` | backend | never | `mcp/worktree_sessions.rs:816` |
| `worktree.approve` | backend (host), then `session.activate-new` | always | `mcp/worktree_sessions.rs:959` |
| `worktree.deny` | backend (host) | never | `mcp/worktree_sessions.rs:834` |
| `layout.get` | frontend | never | atoms of `stores/panes.ts`, `rightPanel.ts`, `quake.ts`, `layout.ts` |
| `layout.set` | frontend | never | `toggleSidebarAtom`, `rightPanelCollapsedMapAtom`, `terminalFullscreenAtom` |
| `pane.split` | frontend | never | `openInNewPaneAction` (`stores/panes.ts:48`) |
| `pane.close` | frontend | never | `closePaneAction` (`:65`) |
| `pane.close-shell` | frontend | always | `closeShellPaneAction` (`:128`) |
| `pane.focus` | frontend | never | `focusPaneAction` (`:73`), `focusNeighborPaneAction` (`:85`) |
| `pane.open-shell` | frontend | never | `openShellPaneAction` (`:115`) |
| `panel.open`, `panel.close` | frontend | never | new `openPanel` extracted from `togglePanel` (`stores/shortcuts.ts:165`) |
| `tab.list`, `tab.open`, `tab.reopen`, `tab.focus` | frontend | never | `stores/rightPanel.ts:144`, `:302`, `:132` |
| `tab.close` | frontend | depends: `discard` | new `discardTabAction` (the interactive `closeTabAction`, `stores/rightPanel.ts:197`, returns nothing and skips dirty tabs) |
| `quake.set`, `quake.shell-new`, `quake.shell-focus` | frontend | never | `stores/quake.ts:30`, `:53`, `:86` |
| `quake.shell-close` | frontend | always | `stores/quake.ts:99` |
| `zen.set` | frontend | never | `stores/shortcuts.ts` `expand-zen` closure, `closeZenModeAtom` (`stores/zenMode.ts:75`) |
| `settings.open`, `settings.close`, `palette.set` | frontend | never | `settingsOpenAtom` (`stores/config.ts:5`), `commandPaletteOpenAtom` (`stores/shortcuts.ts:78`) |
| `ui.actions` | backend | never | the classification table |
| `ui.action` | frontend, after backend decision | depends: table | `shortcutRegistryAtom` (`stores/shortcuts.ts:529`) |

Internal frontend commands (7): `ui.pending-deletes`, `ui.workspace-upsert`, `ui.workspaces-reordered`, `ui.session-renamed`, `ui.workspace-delete`, `ui.session-delete`, `ui.openspec-retarget`.

- Alternative: one `ui` command with a `kind` argument per surface. Rejected: help would not show the shape of each action, and the destructive rule could not depend on typed arguments.
- Alternative: `layout.*` as one `layout.apply {patch}`. Rejected for the same reason; a patch would hide `quake.shell-close` (always destructive) inside a command that is otherwise safe.

### D2. Cores without `tauri::State`

For every backend command whose Tauri command takes `State`, the body moves into a `*_core` function that takes plain references, in the pattern of `approve_worktree_core` and `rename_session_inner`. The Tauri command becomes a thin wrapper, and its existing tests run unchanged against the wrapper. Cores: `create_workspace_core(&Database, &Path)`, `create_session_core(CreateSessionDeps, CreateSessionInput)`, `deny_worktree_core`, `list_worktree_requests_core`, `terminal_search_core(&PtyManager, ...)`, `resume_session_core` (the resume arm of `approve_worktree_core`, `mcp/worktree_sessions.rs:975-1010`, taken out so a ctl resume needs no request in the gate). `AppCtlHost` gets the matching methods, because the daemon context has no `PtyManager` or plan watcher (`ctl/app_host.rs`); `FakeHost` gets scripted versions.

- Alternative: call the Tauri commands from the executor through `app.state()`. Rejected: the commands take `State<'_, T>` arguments that cannot be built outside the Tauri runtime, and tests would need a real app.
- Alternative: make the executors thin and let the frontend call the existing Tauri commands (frontend executor for every command). Rejected: it makes every command depend on the webview, and a headless `nergal ctl workspace.create` could not work while the window loads.

### D3. Backend writes are reflected by small internal frontend commands, never by a refetch

After `workspace.create`, `session.rename`, `workspace.reorder` and `workspace.init-git`, the backend asks the frontend to patch its atoms through an internal command (`ui.workspace-upsert {workspace}`, `ui.session-renamed {session_id, name}`, `ui.workspaces-reordered {ordered_ids}`). The result carries `shown: bool`; when the webview is not ready the DB write stands and the next `get_workspaces` at load shows it.

- Alternative: re-run `get_workspaces` and replace `workspacesAtom`. Rejected: a session in its delete grace window is removed from the atom but still in the DB (`stores/pendingDeletes.ts:142-160`), so a wholesale replace would bring it back for two seconds and break the Undo state.
- Alternative: emit a Tauri event and let a listener patch. Rejected: events have no answer, so `shown` could not be reported, and the bridge already exists.

### D4. Delete keeps the Undo window and is always destructive

`session.delete` and `workspace.delete` validate in the backend (`unknown_session`, `last_root_session`), then call an internal frontend command that runs the same `deleteSessionWithGraceAction` or `deleteWorkspaceWithGraceAction` as the sidebar. The result is `{scheduled: true, finalizes_in_ms: 7000}`. The rule is `always`: the finalize step removes the worktree and the DB row for good, and an Undo toast that the user may not be watching is not consent. A delete needs a ready webview; without it the command fails closed with `frontend_unavailable` rather than skip the grace window.

- Alternative: delete in the backend at once. Rejected: no Undo, no terminal teardown, and the PTY of the session would be orphaned.
- Alternative: `depends` (only sessions with a worktree or live PTY). Rejected: a reader of the table cannot predict it, and "delete" is the one verb users expect to ask.
- Alternative: expose `session.undo-delete`. Rejected for now: an agent that deletes and undoes needs no delete. The user's own Undo toast stays.

### D5. `session.send` follows the wake rule, delivers or says `not_ready`

The ready rule is the cross-session wake rule, reused through `SessionDelivery` (`ready_for_wake` plus `draft_clean`), plus the per-session in-flight marker (`try_mark_in_flight`, `mcp/delivery.rs:379`). The marker is released 250 ms after the paste, but the agent reports `busy` only when the `UserPromptSubmit` hook arrives, so a window remains where a second send sees an idle target. The command therefore calls `reserve_wake_turn` (`agents/state.rs:517`, the idle drain does the same at `mcp/delivery.rs:505`) after the submit, which keeps the target not ready until the turn starts or a 5 s timeout passes. The outcome notes of `notify_outcome` (`mcp/worktree_sessions.rs:634`) take the same reservation. A non-ready target gets nothing and nothing is queued: the user asked for delivery "only when ready", and a queue would turn a command into a promise that a later idle flip might fulfil minutes later with stale intent. The caller retries; the hint says so. The text goes through `sanitize_for_pty` (`pty.rs:2563`) and `wake_idle` (paste, 250 ms settle, submit; `mcp/delivery.rs:116`). The result waits for the settle outcome with a oneshot, so `delivered: true` means the submit was written.

The text is NOT labeled as advisory. The wake note labels relayed context because it comes from another agent; `session.send` is the agent doing what the user asked ("tell it to do Y"), like the first prompt of `session.create-worktree`. A target launched with `permission_preset: bypass` runs the text with no approval, so the call asks first (a precheck, below).

- Alternative: queue the text and deliver on the next idle flip. Rejected: see above, and the cross-session queue is a separate store with its own consumed/deadline model that this command would have to bend.
- Alternative: write the text raw with `write_to_session_pty`. Rejected: a multi-line prompt would fragment into several turns, and the paste markers are the existing contract.
- Alternative: always destructive. Rejected: the user's main example, "tell session X to do Y", would always ask.

### D6. A precheck may mark a call destructive

`authorize::decide` is pure over `(spec, args, stored switches)` (`ctl/authorize.rs:44`), and `settings.set` can decide from the key alone. "The target escalates" needs the DB. `Precheck` (`ctl/registry.rs:22`, today only `CreateWorktree`) gains `SendTarget`, `ResumeTarget`, `CreateSession`, `ApproveRequest`, `DeleteSession` and `DeleteWorkspace`, and `execute` accepts a `PrecheckOutcome { force_destructive: Option<&'static str>, details: Vec<DetailLine> }` from it (`ctl/mod.rs:204` `run_call`). `details` are labeled readable lines that become part of `ConfirmPrompt`, shown before the JSON arguments with free text cut; this follows the FRI-687 review fixes (escalation fields first, truncated free text, Allow disabled for about 700 ms, Deny cooldown for destructive calls), so no second mechanism is added here. The dialog sentence uses the precheck reason when it forced the call. A forced call joins the destructive path: a dialog unless free mode is on, `destructive: true` in the log. `CreateSession` reuses the spawn guard check of `check_create` (`ctl/commands/session.rs:235`); `ApproveRequest` loads the request, refuses `self_approval` and `unknown_request`, and so keeps the dialog off for calls that cannot succeed.

- Alternative: let the predicate read the DB through a global. Rejected: predicates are `fn(&Value, &AgentControlConfig)` with no context, and a hidden global defeats the injectable test host.
- Alternative: skip the escalation check and document the risk. Rejected: `session.send` would be a dialog-free route to code execution in a session that runs without approval, which the destructive rule of FRI-687 exists to prevent.
- Alternative: only look at `permission_preset == bypass`. Rejected by review: `allow_skip_in_cycle` reaches bypass with Shift+Tab, Codex presets launched with approval set to never run commands unprompted, and Claude Code `auto` mode does too. One helper (`launch_escalates`, built on `escalation_inputs` at `mcp/worktree_sessions.rs:299` and the resume refresh `refresh_resume_escalation`) answers for `session.send`, `session.resume` and the gate, so the three cannot drift.

### D7. Approval, denial and resume through the gate machinery

`worktree.approve` calls a new host method `approve_request_gated(id, edits)` that runs `approve_worktree_core` with `require_feature_flag: true` (the gate button's value; the auto path of FRI-687 passes `false`, `ctl/app_host.rs`), then `activate_with_retry` with the request's kind. `worktree.deny` calls `deny_worktree_core`. A requester cannot approve its own request. This is a consistency check and not a boundary: an escalated request already auto-approves in free mode (`try_auto_approve`, `mcp/worktree_sessions.rs:329`), a second session or a detached process evades the check, and with free mode off the dialog is the control. Before the build the command takes a `SpawnTicket` for the request's kind (`ctl/spawn_guard.rs:113`), because a request reaches the human gate exactly when the guard or the global auto-approve budget (`try_acquire_auto`, `:120`) refused it; without a ticket `worktree.approve` would build what the guard refused. `worktree.deny` passes the caller label so the requester reads "denied through ctl by <label>" and not "denied by the user" (`outcome_note`, `mcp/worktree_sessions.rs:609`). `session.resume` does not create a request; it builds an in-memory resume request like `session.create-worktree` builds a create request, runs `resume_session_core` (liveness, tab and stored-thread checks of the gated path, `resume_blocked_reason` at `mcp/worktree_sessions.rs:1200`) and activates in `resume` mode. It keeps the labeled relayed message of `resume_delivery` (`:1261`), computes escalation from the stored launch options with `refresh_resume_escalation` (so a bypass target asks even without a message), and rejects a `message` from an external caller or with cross-session off (`message_unavailable`), because `store_relayed_message` (`mcp/messaging.rs:379`) creates a thread whose `from` is the requester and a label like `external: bash` has no inbox.

- Alternative: `worktree.approve` also bypasses the escalation check for free mode. Rejected: it already runs in free mode without a dialog; no extra logic.
- Alternative: `session.resume` creates a request and auto-approves it. Rejected: an in-memory request avoids an entry in the gate that the UI could show and the user could deny mid-call.

### D8. Layout commands, an idempotent `panel.open`, a sidebar mirror

`togglePanel` (`stores/shortcuts.ts:165`) either closes the view that is open or opens another. `panel.open` needs "open, never close", so the open half becomes an exported `openPanel(type)` that `togglePanel` calls; the shortcut behavior does not change. `layout.set` is idempotent by reading state before it acts. The right panel collapse state is readable (`rightPanelCollapsedMapAtom`), the sidebar's is not (`Workspace.tsx:62` is `useState`). `Workspace.tsx` mirrors its flag into a new `sidebarCollapsedAtom` in `stores/layout.ts`, and the handler toggles `toggleSidebarAtom` only when the mirror differs. `layout.get` reads the same mirror.

`settings.open` needs a section, and `SectionId` is local state of `SettingsPanel.tsx:2162`. A new `settingsSectionRequestAtom` (`stores/config.ts`) holds a requested section; `SettingsPanel` applies and clears it when it mounts or the atom changes. `pane.close` and `pane.close-shell` are two commands because closing a shell pane kills a shell (data loss) while closing a session pane only hides a view; one `depends` command could not tell the two apart before it runs.

- Alternative: reuse the shortcut toggles through `ui.action` only. Rejected: a toggle depends on the previous state, so the same call opens or closes, and an agent cannot reason about it.
- Alternative: lift `sidebarCollapsed` to a Jotai atom and drop the `useState`. Rejected: a wider change to a component the review of this change would otherwise not touch; the mirror is one effect.

### D9. `ui.action` runs the keyboard handler, with a classification table

`ui.action` is the generic fallback so that "absolutely every" shortcut action is reachable, and the dedicated commands are the typed, idempotent path. The frontend handler finds the action in `shortcutRegistryAtom` and calls its `handler()`, so a new shortcut works with no new code. The backend holds the classification (one row per id) because the destructive decision happens before the webview is asked. A Rust test reads the ids out of `src/stores/shortcuts.ts` with `include_str!`, as `ctl/coverage_tests.rs` already does, and fails on a missing or extra row.

Three arguments cope with context. `session_id` makes a session active first. `zone` sets `focusZoneAtom` before the handler, because `next-tab`, `prev-tab`, `close-tab`, `reopen-tab` and `toggle-reading-mode` read it, and the agent has no reliable idea where the user's focus is. Excluded actions are the ones that only move DOM focus or a list cursor (`leader`, `focus-*`, `nav-*`, `terminal-find`, `browser-focus-url`): they have no effect an agent can use. `command-palette` has an empty handler (the dispatcher opens the palette), so `palette.set` replaces it. `open-agent-activity` stays excluded as FRI-687 decided ("opens the activity panel for the human").

Classes: `view` (opens or toggles a surface), `session` (acts on the active session), `zone` (reads the focus zone), `dialog` (opens a modal that needs a human to type), `editor` (acts on an editor buffer), `excluded`.

| Id | Class | Destructive | Note |
|---|---|---|---|
| `leader` | excluded | n/a | key state machine |
| `toggle-sidebar`, `toggle-sidebar-leader`, `toggle-right-panel` | view | never | prefer `layout.set` |
| `focus-left`, `focus-right`, `focus-terminal`, `focus-panel` | excluded | n/a | moves keyboard focus only |
| `toggle-quake` | view | never | prefer `quake.set` |
| `open-shell-pane` | view | never | prefer `pane.open-shell` |
| `toggle-ports` | view | never | refuses with a toast when no port is open |
| `toggle-notifications` | view | never | |
| `toggle-reading-mode` | zone | never | prefer `settings.set key=reading_mode_terminal` |
| `nav-up`, `nav-down` | excluded | n/a | list cursor |
| `session-1` to `session-9` | session | never | prefer `session.open` |
| `new-session` | dialog | never | opens the name input; prefer `session.create` |
| `focus-worktree-gate` | view | never | prefer `worktree.list` |
| `close-session` | session | always | first closes a focused shell pane, which kills the shell |
| `focus-pane-left`, `focus-pane-right` | session | never | prefer `pane.focus` |
| `open-tab-in-pane` | session | never | prefer `pane.split` |
| `close-pane` | session | always | may close a shell pane; prefer `pane.close` |
| `project-1` to `project-9` | view | never | moves the sidebar cursor |
| `add-workspace` | dialog | never | opens a native folder picker; prefer `workspace.create` |
| `next-tab`, `prev-tab` | zone | never | prefer `tab.focus` |
| `save-file` | editor | always | writes the human's editor buffer to disk |
| `close-tab` | zone | depends: always unless `zone=panel` | the terminal zone closes a session tab or a shell pane |
| `reopen-tab` | zone | never | prefer `tab.reopen` |
| `open-plan`, `open-files`, `open-diff`, `open-spec`, `open-git`, `open-browser`, `open-obsidian-finder`, `open-linear`, `open-crosssession` | view | never | toggles; prefer `panel.open` |
| `terminal-find` | excluded | n/a | opens a search box; `session.search-output` returns matches |
| `open-clickup` | excluded | n/a | frozen, ledger `frozen` |
| `browser-focus-url` | excluded | n/a | focuses the URL bar |
| `toggle-file-picker`, `toggle-activity`, `toggle-scratchpad`, `toggle-annotations`, `toggle-annotation-mode` | view | never | |
| `open-agent-activity` | excluded | n/a | FRI-687 decision |
| `obsidian-quick-capture`, `obsidian-vault-search` | dialog | never | opens a modal; refuses with a toast when the vault is not set |
| `revise-or-resolve` | zone | always | sends plan feedback, applies PR annotations or resolves a conflict, by context |
| `expand-zen` | view | never | prefer `zen.set` |
| `fullscreen-terminal` | view | never | prefer `layout.set` |
| `open-ide` | session | never | starts the configured editor on the active session |
| `ship-session` | session | always | opens the Ship dialog; the human flow ships a branch |
| `rename-branch` | dialog | never | opens the rename input |
| `clear-completed-tasks` | session | always | deletes task rows |
| `complete-merge` | session | always | creates a merge commit |
| `push-session` | session | always | pushes to the remote |
| `command-palette` | excluded | n/a | empty handler; `palette.set` |
| `open-settings` | view | never | prefer `settings.open` |
| `provider-status-claude`, `provider-status-openai` | view | never | key-less palette entries |

That is 79 ids: 67 runnable (8 `always`, 1 `depends`), 11 excluded or replaced, 1 frozen. `ship-session` opens a dialog, not a ship; it is still marked, as the acceptance criteria of FRI-688 require, because the call starts the flow that ships.

- Alternative: only the ledger entries that have no typed command get `ui.action`. Rejected: the table is cheap to keep complete and gives agents one place to look.
- Alternative: invoke the handler through a synthetic `KeyboardEvent`. Rejected: the dispatcher gates by focus zone and ownership mode, which is the thing that makes shortcuts unreliable for an agent.

### D10. MCP exposure: one route for both transports, tool results that carry the envelope

`handle_connection` today special-cases the method `nergal/ctl` to build a `CallerInfo` and to race the call against a one-byte read of the connection (`mcp/mod.rs:983-1025`). The special case becomes a function `ctl_route(&req) -> Option<CtlRoute { transport, command, args }>` that recognizes both `nergal/ctl` (transport `cli`) and `tools/call` with `params.name` of `ctl` or `ctl_help` (transport `mcp`). Both go through `classify_caller`, the close watch and `ctl::execute`, which now takes the transport (it hard-codes `"cli"`, see `implementation.md`). `ctl_help` becomes the `help` command with `args.command`. A route for the tool first checks `mcp_server_enabled` and returns the existing `mcp_disabled` error when off: the tool lives in the tool channel, which that switch governs, while the CLI does not (FRI-687 decision). The response is a `tools/call` result with one text item and `isError = !ok`; a new helper `tool_result(id, value, is_error)` sits next to `tool_ok` (`mcp/mod.rs:219`). FRI-691 adds an image-capable helper in the same place; the two helpers do not overlap.

`tool_definitions()` (`mcp/mod.rs:316`) gains two entries; the shim vendors that list, so degraded `tools/list` follows. Annotations: `ctl` is `readOnlyHint: false, destructiveHint: false, openWorldHint: false`, `ctl_help` is `readOnlyHint: true`. The hints are deliberately not the honest worst case. Nergal launches Codex with `--ask-for-approval never`, and in that mode Codex refuses every MCP tool that is not read-only and not annotated `destructiveHint: false` plus `openWorldHint: false` (the existing scenario "no tool needs Codex approval in auto mode"; FRI-691 made the same call for its browser tools). Codex cannot answer an approval inside Nergal, so the control is Nergal's own layer: agent control off refuses the call, free mode off asks the user in a dialog for every destructive command. Honest hints would make `ctl` unusable in Codex's normal presets.

The CLI is not the working path for Codex. Its auto preset runs `--sandbox workspace-write` (`src-tauri/src/agents/codex/adapter.rs:291-300`), and under the `:workspace` and `:read-only` sandbox profiles an AF_UNIX `connect()` to a socket outside the workspace fails with `EPERM` (measured with `codex sandbox -P :workspace` against a socket in the per-user runtime directory; it works only under `:danger-full-access`, Nergal's bypass preset). Codex runs MCP servers outside the sandbox, so for Codex the MCP `ctl` tool is the path and `nergal ctl` in the shell is the fallback for agents without a sandbox. Claude Code's optional sandbox, when the user enables it, may block unix sockets the same way.

Pairing `ctl` with the `instructions` paragraph and the skill (D11) is what makes the tool usable: the generic tool has no per-command schema, so the agent must call `ctl_help` to learn arguments. The `ctl` description says that.

- Alternative: one MCP tool per command. Rejected by the user (context cost of 60+ tool definitions on every agent).
- Alternative: the MCP `ctl` tool skips the `mcp_server_enabled` check. Rejected: it would let a tool work when the user turned the MCP server off, which that switch promises it blocks; the CLI remains available and the skill points to it.
- Alternative: a separate dispatch arm for the tool without the close watch. Rejected: a `ctl` tool call can wait 90 s on a dialog, and without the watch the dialog would outlive an agent that gave up.

### D11. Skill: embed, write on enable, remove on disable, reconcile at startup

`src-tauri/resources/agent-skill/nergal/SKILL.md` is the single source and is compiled in with `include_str!`, so it needs no bundle resource entry and cannot be missing at runtime. `agent_skill::sync(&SkillTarget, enabled)` (called once per target) writes with `atomic_write::write_atomic` when the file is absent or differs, removes only a file that holds the marker comment `<!-- managed by Nergal -->`, and never overwrites an unmarked file. It is called after the config write in the three places that change `agent_control.enabled`: the Tauri command `agent_control_set` of FRI-687, the `agent-control.set` executor, and `lib.rs` setup (reconcile). `SkillTarget` is injected, so tests use a temp directory and never touch a real skills directory; production builds two targets: Claude Code's user skills directory and Codex's user skills directory (`.agents/skills` under the home directory, official user scope; Codex detects changes without a restart). Both get the same file, marker and rules, and one failing does not stop the other. The skill does not copy the command list. It sends the agent to `nergal ctl help --json`, so the registry stays the one source of truth and the skill cannot go stale when commands are added.

- Alternative: ship the skill as a Tauri bundle resource and copy it. Rejected: the install path then depends on the bundle layout of deb, rpm and AppImage; an embedded string has one code path.
- Alternative: install the skill when the MCP server turns on. Rejected: the skill is about agent control, and an agent should not read instructions for commands that fail with `agent_control_disabled`.
- Alternative: always keep the skill installed. Rejected by the user's decision (install on enable, remove on disable) and because it would advertise a switch that is off.
- Alternative: install only for Claude Code. Rejected: the feature must work for both agents, and Codex reads user skills from its own directory, which Claude Code does not read.
- Alternative: write the skill into the legacy `.codex/skills` directory of Codex. Rejected: the official user scope is `.agents/skills`; the legacy path only survives in the binary.

### D12. Spawn limits and the rate window cover `session.create` and `session.resume`

`session.create` can build a worktree, so it reuses the guard of FRI-687 (`ctl/spawn_guard.rs`): worktree cap, free disk, 6 requests per 60 s per caller, 2 builds in flight. `session.resume` counts towards the rate window and skips the cap and the disk check, as the foundation spec already says for resume. Both commands, and `worktree.approve`, also count against the global budget of sessions started without a human that the FRI-687 fixes add, so a chain of sessions cannot fan out through ctl either; a direct ctl call over that budget returns `spawn_budget` instead of going to a gate. The first session of a workspace (repo root, no worktree) still passes the same check; its cost is one entry in the window.

- Alternative: apply the guard only when the session will get a worktree. Rejected: that needs the session count under the same lock as the build, which the pre-dialog check cannot hold.

### D13. Ledger: re-tag what belongs to another sub-issue, cover what this change can

The foundation ledger holds 69 `Pending("FRI-688")` entries (33 Tauri commands, 36 shortcut ids). This change resolves every one: `covered` by a command above, `not_agent_facing` with a reason (`probe_workspace_path`, `resolve_repo_root`, `get_session_layout`, `save_session_layout`, `start_claude_session`, `kill_session_pty`, `write_to_session_pty`, `save_config`), or re-tagged to FRI-690 for the nine `cross_session_*` entries, which `fri679-split.md` assigns to the integrations sub-issue (it covers thread and message commands). It also takes the `Pending("FRI-689")` and `Pending("FRI-690")` shortcut ids that `ui.action` makes runnable, and the Tauri commands `init_git_repo`, `set_workspace_openspec_dir` and `set_workspace_plans_dir`, which FRI-689 names as FRI-688's (its design D10 and task 13.1). The getters `get_workspace_openspec_dir` and `get_workspace_plans_dir` stay with FRI-689 (`openspec.dirs`). The nine `cross_session_*` rows go to FRI-690, and the `search` row goes to FRI-689 (`search.global`); neither is covered here. The reclassification of `create_session` (`Covered("session.create")`) and `terminal_search` (`Covered("session.search-output")`) is part of the ledger task. `save_config` is `not_agent_facing` because the whole-form save is the Settings UI's path; `settings.set`, `theme.set` and the commands of FRI-690 write the same keys.

- Alternative: leave the 689 and 690 shortcut ids for their sub-issues. Rejected: the acceptance criteria say every shortcut action moves out of `pending`, and `ui.action id=open-git` is named in them.
- Alternative: cover the `cross_session_*` commands with read commands here. Rejected: that is a domain of its own (threads, summaries, clearing) and FRI-690 owns it.

## Security model

This change widens what an agent can do, behind the same switches. The additions and their answers:

- **Deleting data** (`workspace.delete`, `session.delete`, `pane.close-shell`, `quake.shell-close`, `tab.close discard`, `save-file`): `always` or `depends`, so a dialog with free mode off. The Undo window is not consent.
- **Code execution** (env shell commands, bypass or startup command on `session.create`, directory overrides, a prompt into a bypassed session): destructive. `session.send` into a default-preset session does not ask; the target's own permission prompts stay in force.
- **Prompt injection through `session.send`**: any agent with agent control can type into any ready session as if the user did. The controls are the log (every send, 80 characters), the toast, and the ready rule (a busy agent is never interrupted). The text is not labeled advisory, because labeling would make "tell it to do Y" fail on agents that obey the label. This is a decided default.
- **Self-approval**: refused for `worktree.approve`.
- **Gate integrity**: with agent control off, `worktree.*` is refused, so the human stays the only approver.
- **MCP**: `ctl` carries non-alarming hints so Codex's auto preset can call it, which moves the whole control into Nergal: the switch, the dialog and the log. This is a trade-off: an agent that honors hints sees no warning from the tool metadata, and the dialog is the only prompt.
- **Skill file**: written only into the user skills directory of Claude Code; removed only when marked; never overwrites a user's file.
- **Cross-platform**: `agent_skill` and `LinuxProc`-style OS seams follow the repo rule: the skills directory code is plain `dirs` and `std::fs` (works on every target), no `cfg` needed; nothing here adds an `std::os::unix` seam.

## Risks / Trade-offs

- [FRI-687 is built in parallel and its registry, authorize and host differ from this plan] → every `ctl/` fact is marked "re-verify after merge" in `implementation.md`, and the first task of the change re-checks them.
- [Three plans edit `ctl/registry.rs`, `ctl/coverage.rs` and `nergal-mcp-server` (this one, FRI-689, FRI-691)] → each adds entries; none changes another's. FRI-691 changes the `Depends` predicate signature to take a `SwitchContext`; the new predicates here ignore the second argument, so the rebase is mechanical. The annotations table is MODIFIED by FRI-691 (33 tools) and by this change (17 tools); whichever archives second re-bases the table to 35.
- [`ui.action` runs handlers that read the DOM or ask a human to type] → classified `dialog`, `editor` or `excluded`; the doc of `ui.actions` says which prefer a typed command.
- [A handler throws after the destructive dialog was accepted] → the bridge wraps handlers (`runCtlRequest`) and answers `frontend_error`; the log shows the call as `error` with confirmation `confirmed`.
- [`layout.get` reads the sidebar mirror and the mirror lags] → the mirror is written in the same effect that flips the state, and `layout.set` re-reads it after the toggle in its result.
- [Skill install fails (read-only home, no directory)] → logged, `skill: "failed"` in the result, switch unaffected.
- [A prompt sent into a session lands while the user types in that terminal] → `draft_clean` withholds delivery when the terminal holds a draft (`mcp/delivery.rs:74`); where that check cannot tell, the call is `not_ready`.
- [`session.search-output` returns scrollback that holds secrets] → read-only and logged by query length only; the agent already can read its own session. Output of another session is the new exposure; accepted as read-only (decided default).
- [The 17-tool annotation count and the 35-tool count of FRI-691 collide on archive] → see above.

## Migration Plan

- No schema change and no config key. `agent_control.enabled` already exists (FRI-687).
- With agent control off nothing changes for the user, except that a skill file left by a crash is removed at the next startup.
- Rollback: turn agent control off (skill removed). A revert of the commit removes the commands; the registry and ledger tests keep passing because they read the same tables.
- The Tauri wrappers of the extracted cores keep their names and signatures, so the frontend needs no change for them.

## Revision 1: iprev round 1

The first plan review found 19 problems. Each is applied; the per-finding answers are in the round 1 response of the change handoff. The design changes are:

- **R1. MCP waits for a dialog (Codex and Claude Code).** Codex cuts a tool call at 60 s by default and the dialog waits 90 s (`ctl/mod.rs:30`). Nergal writes `tool_timeout_sec` in its Codex server entry (the key exists in the Codex 0.177.1 binary; `mcp/registration.rs`, `apply_codex_registration` at `:124`, sets none today) above the confirmation timeout plus a margin, and keeps a larger user value. Claude Code reads `MCP_TOOL_TIMEOUT` (present in the Claude Code binary), so Nergal sets it in the launch environment of Claude sessions when the user has not. A call over MCP carries a budget; an Allow after the budget returns `call_expired` and runs nothing, so a client that gave up cannot trigger the command late. The shim is serial (`mcp/shim.rs:59-119` reads a line, relays, waits); the close watch (`mcp/mod.rs:1004`, a one-byte read raced against the call) is only correct because of that, so a test pins the invariant. Alternative: return `confirmation_pending` and poll. Rejected: it needs a second command and the agent would have to loop; the timeout fix is one config value per agent.
- **R2. The dialog says what is approved.** D6 now carries `details`.
- **R3. `worktree.approve` takes a spawn ticket.** D7.
- **R4. One escalation helper.** D6, D7.
- **R5. Readiness reservation.** D5.
- **R6. Unique ids and rollback in `session.create`.** `create_session` builds `session_id` and the slug from a second-resolution timestamp (`commands/workspaces_sessions.rs:495-540`) and creates the worktree before the insert with no rollback. The core takes a `BuildStamp` (`mcp/worktree_sessions.rs:905`) for ids and slug and removes the worktree when the insert fails, as `build_worktree_session` does (`:1092`). This is a deliberate behavior change in the extraction, with a Red test, not "no behavior change".
- **R7. Agent resolution.** The core takes the resolved agent. The resolver is the code behind `resolve_default_agent` (`commands/workspaces_sessions.rs:1279`), which the old `create_session` ignored.
- **R8. Focus and zone.** Agent-initiated opens skip the `requestAnimationFrame(() => focusZone("panel"))` of `openPanel` (`stores/shortcuts.ts:203`); `ui.action zone=` restores the previous zone.
- **R9. Discard tab.** A new `discardTabAction` returns `closed`, `tab_dirty` or `tab_pinned`.
- **R10. Grace-window targets.** The frontend exposes the pending-delete ids through one internal command (`ui.pending-deletes`); the backend checks it for the targets listed in the spec. The delete handlers check presence.
- **R11. Sidebar mirror.** A dedicated effect without early return writes `sidebarCollapsedAtom`; `layout.set` computes the target state from the atoms and sets it, so two calls in one tick do not double toggle.
- **R12. Test placement.** Automated tests cover what runs without a real Codex; the three Codex and walk scenarios move to the manual walk. Frontend handler tests cover the seven internal handlers and the grace flows. The extraction tests are characterization tests written against the old Tauri bodies first (through a temporary harness around the `State` arguments), then repointed.
- **R13. Paths.** `workspace.create`, `tab.open` and the directory setters require absolute paths or resolve against the target session worktree, and compare canonical paths (the workspace id is the hash of the path and `repo_path` is unique).
- **R14. Ledger ownership.** D13, agreed with the FRI-689 and FRI-690 plans.
- **R15. `session.search-output`.** A search result holds one match per hit, with `segments` and not the row text (`terminal/session.rs:1554-1590`). The core reads the logical line of the row, groups by row and applies `limit` after grouping; a query over 256 characters (`SEARCH_MAX_QUERY_CHARS`) is an error and not an empty list.
- **R16. Self-approval wording.** D7.
- **R17. Resume from an external caller.** D7.
- **R18. Anchors.** All `worktree_sessions.rs` anchors moved by about ten lines; they are refreshed in `implementation.md` and marked for re-verification. The transport hard-code is cited once, in `implementation.md`.
- **R19. Small items.** `panel.open` drops `agentactivity`; `open-clickup` returns `frozen`; `ui.action` reports `effect`; the skill target honors `CLAUDE_CONFIG_DIR` (`agents/claude_code/conversation.rs:205`) and removes the empty `nergal` folder; deny is attributed to ctl.

## Decided defaults

The user can reverse any of these later.

- `session.send` sends the text verbatim, with no visible label.
- `session.search-output` of another session is read-only and does not ask.
- Reading mode has no command beyond the `settings.set` keys.
- `workspace.set-openspec-dir` and `set-plans-dir` stay commands, destructive when the value is non-blank.
- The skill is installed for Claude Code and Codex.
