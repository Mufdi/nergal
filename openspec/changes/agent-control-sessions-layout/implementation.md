# Implementation Plan: agent-control-sessions-layout

> Grounded in the working tree of the FRI-678 worktree, symbols verified 2026-12-13 against the committed FRI-687 code (`ce984867`, review fixes included). FRI-687 was not merged into `main` then, so every `ctl/` fact was marked for a re-check after the merge; task 0.1 re-checked them on 2026-12-21 at `fe641444` (see the first subsection). Behaviour, not only existence, was checked for the facts below. No schema change: no migration is needed (the latest committed or pending ones are `src-tauri/migrations/037_agent_activity.sql` and `038_agent_activity_peer.sql`, both FRI-687's).

## Verified codebase facts (do not re-assume)

### FRI-687 surface this change builds on (re-verified 2026-12-21 at `fe641444`, task 0.1)

The facts of this section were first read on 2026-12-13 against `ce984867`. Task 0.1 re-read them on the merged branch: line numbers are the current ones, and a fact that this change (or a later change of the batch) altered says what it is now. No symbol of the list `execute`, `Precheck`, `ConfirmPrompt`, `CtlHost`, `classify_caller`, `TAURI_COMMANDS`, `SHORTCUT_ACTIONS` was renamed.

- `execute(ctx, caller, params, cancel)` is at `src-tauri/src/ctl/mod.rs:256`. It reads `params.command` and `params.args`. Now: it delegates to `execute_over(ctx, caller, params, cancel, peer, transport)` (`ctl/mod.rs:380`) with `Transport::Cli`; the `Transport` enum is at `ctl/mod.rs:271` and the activity record takes `transport.name()` (`ctl/mod.rs:433`) instead of the hard-coded `"cli"`.
- `run_call` is at `ctl/mod.rs:474`; `dispatch` is at `ctl/mod.rs:742`. `ConfirmPrompt` is `{caller_label, command, args_pretty, why, details}` (`ctl/host.rs:36`; `details: Vec<DetailLine>` was added after FRI-687); `ctl/bridge.rs:152-160` puts those fields into the `ctl:confirm` payload; `confirmBody` (`src/lib/ctl/bridge.ts:26`) renders them; `redact::confirm_args` (`ctl/redact.rs:329`, with the per-command `confirm_args_for` at `:411`) leads with `ESCALATION_KEYS` (9 names, `:188`) and escapes with `visible` (`:173`). Already done by FRI-687 and NOT planned here: the global auto cap of 10 (`SpawnGuard::try_acquire_auto`, `ctl/spawn_guard.rs:127`), resume escalation from stored options (`refresh_resume_escalation`, `mcp/worktree_sessions.rs:506`; it now keeps the `Bypass`, `Auto` and `AcceptEdits` presets), the 700 ms Allow delay, the 30 s destructive Deny cooldown, caller kind and id in `why` (`caller_identity`, `ctl/mod.rs:688`), and the `peer` column. `CONFIRM_TIMEOUT` is `ctl/mod.rs:33`.
- `Precheck` is at `ctl/registry.rs:25`. It had one variant, `CreateWorktree`; now it holds the seven this change added (`CreateSession`, `SendTarget`, `ResumeTarget`, `OpenTarget`, `ApproveRequest`, `DeleteSession`, `DeleteWorkspace`) plus the variants of the later changes of the batch (`UiAction`, `RenameSession`, the git and plan ones, `BrowserAccess`, `Integration(&'static str)`).
- `launch_escalates(lo: &LaunchOptions)` is at `mcp/worktree_sessions.rs:365` (bypass, skip in cycle, startup command; agent-blind), unchanged in name. `session_escalates` (`:444`) and `session_escalates_at` (`:462`) sit on top of it, and `request_escalates` (`:326`) applies them to a pending request. The inline forced-destructive `session.open` path of `run_call` is gone: it is `Precheck::OpenTarget` (`ctl/registry.rs:437`, executed at `ctl/precheck.rs:175`), with a `DestructiveRule::Depends` rule (`ctl/registry.rs:18`).
- `resolve_target` (`ctl/commands/session.rs:109`) filters out non-git workspaces (`is_git_repo`, `:137`), `worktree_count` is `None` on a git error (`ctl/app_host.rs:220-227`), and `limit_for` (`ctl/spawn_guard.rs:76-78`) then returns `CountUnavailable` (mapped to `failed`). `session.create-worktree` takes its ticket through `acquire_ticket` (`ctl/commands/session.rs:219`): `try_acquire` after a confirmed dialog (`:242`), else `try_acquire_auto` (`:248`). `register_session` (`ctl/spawn_guard.rs:178`) is now called by `ctl/auto_approve.rs:140`, `ctl/app_host.rs:430`, `ctl/commands/session.rs:370`, `ctl/commands/session_ops.rs:146` and `:393`, and `ctl/commands/git_files/branch.rs:85`. `FRONTEND_WAIT_SECS = 10` is at `ctl/registry.rs:73` (the default `timeout_secs` at `:261`, read per command at `:915`) and is applied only to frontend executors (`ctl/mod.rs:813`).
- The sidebar panel moves only through `sidebarPanelRef.current.collapse()/expand()` (`Workspace.tsx:204-209`, `:319-327`); `sidebarCollapsed` is derived in `onResize` (`:373-375`); the right panel flag likewise (`:422`); `handleToggleRight` (`:331-350`) moves focus. Each `activeSessionId` change runs a focus effect (`Workspace.tsx:169-174`). The project has no component test setup (no testing-library or DOM package in `package.json`).
- `HookEvent` (`hooks/events.rs:59`) is an enum whose variants drop `permission_mode`; `nergal hook` forwards the whole stdin object (`hooks/cli.rs:56`); the `HOOKS` rows of `setup.rs` for `UserPromptSubmit` (`:93`, `:101`), `Stop` (`:83`) and `PreToolUse` (`:33`, `:51`, `:122`) deliver it.
- `CtlHost` is at `ctl/host.rs:70`. `approve_request(&self, &str) -> Result<Session, String>` is at `:95` and `resolve_request(&self, &str, RequestOutcome)` at `:96`; `approve_request_gated` (`:115`) was added after FRI-687. `NoopHost` implements both at `ctl/host.rs:199` and `:203`; the scripted `FakeHost` (`ctl/fake_host.rs:296`) at `:400` and `:412`.
- `classify_caller` is at `ctl/caller.rs:145`. It still takes `(agents, resolved, peer_pid, recorded_start, proc, session_name)`.
- `commands/` at planning time: `agent_control.rs`, `session.rs`, `settable.rs`, `settings.rs`, `workspace.rs` (683 bytes: `workspace.list` only). Now it also holds the files this change added (`layout.rs`, `ui_actions.rs`, `worktree.rs`, `session_ops.rs`, `common.rs`, `resolve.rs`, `schemas.rs`, `blocking.rs`, an extended `workspace.rs`) and those of the later changes (`git_files/`, `integrations/`, `browser_access.rs`, `refs.rs`, `git_files_support.rs`).
- `ctl/coverage.rs` holds `TAURI_COMMANDS` (`:12`) and `SHORTCUT_ACTIONS` (`:817`). Its test (`ctl/coverage_tests.rs:4`) parses `lib.rs` with `include_str!`. The test that the frontend-executor names equal `src/lib/ctl/frontend-commands.json` is `frontend_commands_json_equals_the_registry_frontend_rows` (`ctl/commands/integrations/mod_tests.rs:137`).

### Daemon and MCP

- `tool_ok` is at `src-tauri/src/mcp/mod.rs:219`, `tool_definitions()` at `:316`. `dispatch_with_caller` handles `nergal/ctl` at `:509` through `crate::ctl::execute(ctx, caller, &req.params, CancelToken::never())`. `handle_connection` has the second `nergal/ctl` branch at `:983`: it resolves identity (`conn_identity.resolve`), calls `classify_caller`, builds the cancel token, and races the call against the connection close. A `tools/call` for `ctl` must reach the same code.
- `tools/call` is gated by `mcp_server_enabled`; the `nergal/ctl` method is not (comment at `mcp/mod.rs:508`).
- `SessionDelivery::ready_for_wake(&self, &str) -> Option<OwnerKey>` is at `mcp/delivery.rs:51`; `draft_clean` at `:74` (default true; the PTY implementation at `:154` reads the terminal grid); `wake_idle(&self, &str, &str, SettleCallback)` at `:48` (trait) and `:119` (PTY); `try_mark_in_flight(&str) -> bool` at `:379`; `sanitize_for_pty` at `:344` (and a `pub(crate)` copy at `pty.rs:2563`).
- (re-verified 2026-12-21 at `fe641444`) `approve_worktree_core` is at `mcp/worktree_sessions.rs:1183`; `list_worktree_requests` at `:1065` (over `list_worktree_requests_core`, `:374`), `deny_worktree_request` at `:1076`, `approve_worktree_request` at `:1092`, `build_worktree_session` at `:1316`, `resume_delivery` at `:1485` (its `takes_launch_prompt` branch at `:1501`), `resume_blocked_reason` at `:1460`, `escalation_inputs` at `:318` (still knows only the string `bypass` and is agent-blind; the agent-aware check is `request_escalates`, `:326`), `refresh_resume_escalation` at `:506` (now keeps the `Bypass`, `Auto` and `AcceptEdits` presets), `try_auto_approve` at `:544`, `outcome_note` at `:830`, `notify_outcome` at `:855`, `BuildStamp` at `:1135`.
- (re-verified 2026-12-21 at `fe641444`) `SpawnGuard::try_acquire` is at `ctl/spawn_guard.rs:118` and `try_acquire_auto` (global budget of sessions started without a human) at `:127`; both return a `SpawnTicket` (`:51`).
- `reserve_wake_turn` is at `agents/state.rs:517` and only raises `reserved_turn`; the idle drain uses the value as `clear_after` for note clearing (`mcp/delivery.rs:505`). No readiness check reads it: `ready_for_wake` (`mcp/delivery.rs:196`) combines `wake_ready`, `delivery_busy` (`mcp/messaging.rs:43`, true only after the `UserPromptSubmit` hook) and foreign readers. `begin_turn` (`agents/state.rs:485`) raises `turns_started`. There is no hold and no 5 s timeout today; this change builds them.
- `PermissionPreset` is `Default | Plan | AcceptEdits | Auto | Bypass` (`models.rs:133`). Codex maps `AcceptEdits` to `--ask-for-approval never --sandbox workspace-write` and `Bypass` to the bypass flag (`agents/codex/adapter.rs:296-304`). `permission_mode` appears only in a hook test fixture (`hooks/events_review_tests.rs:51`); no code stores it.
- `apply_codex_registration` is at `mcp/registration.rs:124`. It returns `false` as soon as the entry has the same `command` and `args == ["mcp"]` (`:131-146`), so the startup sync (`lib.rs:1031-1040`) never edits an existing entry, and its write branch builds a new `Table` and drops the user's other keys. It sets no timeout. The Codex 0.177.1 binary knows `tool_timeout_sec`. In the Claude Code 2.1.346 binary `MCP_TOOL_TIMEOUT` is global, and the per-server timeout is documented for the SDK server config only and applies at first registration. `CONFIRM_TIMEOUT` is `ctl/mod.rs:30` (90 s). `shim::run` (`mcp/shim.rs:50-58`) reads `tokio::io::stdin()` and a fixed socket path, so there is no seam for a test. The shim loop is `mcp/shim.rs:59-119`; the close-watch `tokio::select!` is near `mcp/mod.rs:1004`. `limit_error` (`ctl/commands/session.rs:74-94`) maps the cap and low disk to `worktree_limit`, and the rate window, the in-flight limit and the auto cap to `rate_limited`.
- `create_session` builds `session_id` from a second-resolution timestamp and the slug with `derive_worktree_slug` (`commands/workspaces_sessions.rs:35`; the unique variant with a numeric suffix is at `:51`), and creates the worktree before the insert with no rollback (`:495-540`); `resolve_default_agent` is at `:1279`; `create_workspace` derives the workspace id from a hash of the raw path (`:138-142`); `CLAUDE_CONFIG_DIR` is read at `agents/claude_code/conversation.rs:205`. `tauri` has no `test` feature (`Cargo.toml:10`), so a `State` cannot be built in a test.
- `closeTabAction` (`src/stores/rightPanel.ts:197`) returns nothing and does `if (tab.dirty) return prev`; it has no discard branch. `openPanel`'s focus call is the `requestAnimationFrame(() => focusZone("panel"))` in `togglePanel` (`src/stores/shortcuts.ts:203`).
- `find_matches` (`src-tauri/src/terminal/session.rs:1554`) returns one `SearchMatch` per hit with `segments`, returns empty for a query over `SEARCH_MAX_QUERY_CHARS` (256) and scans up to `SEARCH_MAX_MATCHES` (10,000) before any limit.

### Backend commands to extract cores from (verified against the working tree)

- `create_workspace` `commands/workspaces_sessions.rs:130` does a plain `INSERT`; a duplicate path fails on the UNIQUE index. `probe_workspace_path` `:176`, `delete_workspace` `:246`, `reorder_workspaces` `:409`, `create_session` `:465`, `refuse_last_root_session` `:572`, `delete_session` `:688`, `rename_session_inner` `:842` (no Tauri types), `update_session_env_shells` `:1150`, workspace env shell getters/setters `:1161` / `:1171`.
- `commands/openspec.rs`: `get_workspace_openspec_dir` `:285` and `get_workspace_plans_dir` `:326` belong to FRI-689 (`openspec.dirs`); `set_workspace_openspec_dir` `:305` and `set_workspace_plans_dir` `:351` belong to this change; `watch_openspec_for_session` `:365`.
- `commands/git.rs:9` `init_git_repo`; `worktree.rs:24` `init_repo`.
- `pty.rs`: `write_to_session_pty` `:2552`, `queue_session_prompt_inner` `:2645`, `deliver_prompt_to_session` `:3038`, `terminal_search` `:3575`.
- `db/workspaces.rs:102` `set_workspace_order`.
- `models.rs`: `EnvShellDef { label, command, cwd }`; `LaunchOptions { permission_preset, allow_skip_in_cycle, startup_command }`.
- `atomic_write.rs:25` `write_atomic(path, contents)` is the file writer to use for the skill.

### Frontend

- `shortcutRegistryAtom` is at `src/stores/shortcuts.ts:529`; `togglePanel` at `:165` toggles (closes the open view) and is called by the `open-*` handlers from `:609`. Handlers are closures; `ui.action` calls `handler()`.
- The sidebar collapsed flag is `useState` at `src/components/layout/Workspace.tsx:62`, driven by the `toggleSidebarAtom` counter (`:66`); an automatic preset collapse sets `sidebarAutoCollapsedRef` (`:79`, `:205-211`) and re-opens later. The effect at `:116-119` has an early return when the value did not change. There is no atom for the flag.
- `SectionId` is local to `src/components/settings/SettingsPanel.tsx` (about `:2162`); `settingsOpenAtom` is in `src/stores/config.ts`.
- Deletes with an Undo window: `deleteSessionWithGraceAction` and `deleteWorkspaceWithGraceAction` in `src/stores/pendingDeletes.ts` (5000 ms grace plus 2000 ms slack); the finalize step invokes `delete_session` / `delete_workspace`.
- `src/lib/ctl/handlers.ts` and `src/lib/ctl/frontend-commands.json` hold the frontend-executor names. FRI-691 adds `browser.tab-open` and `browser.tab-close` to the same files.

### Not present today (verified absent)

- `src-tauri/src/agent_skill.rs`, `src-tauri/resources/`, `sidebarRequestAtom`, `sidebarCollapsedAtom`, `rightCollapsedAtom`, `src/components/layout/panelRequests.ts`, `settingsSectionRequestAtom`, `openPanel`, `session_escalates`, `SessionDelivery::hold_wake`, `ctl/commands/{layout,ui_actions,worktree}.rs`.

## Execution order

The order keeps `cargo test` green after each step and puts the shared files (`registry.rs`, `coverage.rs`, `host.rs`, `mcp/mod.rs`) early so FRI-689 and FRI-691 can rebase on them.

1. Re-verify the FRI-687 facts above against the merged code; update this file where lines moved.
2. Core extractions with no behavior change (one commit each, existing tests stay green): `create_workspace_core`, `create_session_core`, `list_worktree_requests_core`, `deny_worktree_core`, `resume_session_core`, `terminal_search_core`.
3. Registry and pipeline: `Precheck` variants and `PrecheckOutcome`, `Transport` parameter of `execute`, `ctl/mod.rs` call sites.
4. `CtlHost` additions and the `FakeHost` / `AppCtlHost` pair.
5. Backend commands: workspace, session, worktree (each file with its tests).
6. Frontend foundations: `sidebarCollapsedAtom`, `openPanel` extraction, `settingsSectionRequestAtom`, then the handlers and `frontend-commands.json`.
7. Layout commands (frontend executors) and their Rust specs.
8. `ui.action` / `ui.actions`: classification table, Rust test against `shortcuts.ts`, frontend handler.
9. Ledger: resolve every `Pending("FRI-688")` and the shortcut entries `ui.action` covers.
10. MCP: `ctl` and `ctl_help` tools, `ctl_route`, `tool_result`, annotations, `instructions`.
11. Skill module, `SKILL.md`, wiring in `agent_control_set`, `agent-control.set`, `lib.rs` setup.
12. Docs: `docs/architecture.md`, `docs/shortcuts.md` (classification note), then the full check.

## Per-section plan

### A. Core extractions (step 2)

- `create_workspace_core(db: &Database, path: &Path) -> Result<Workspace>` takes the body of `workspaces_sessions.rs:130`. The Tauri command stays and calls it. The ctl command checks "path exists" and "path already registered" first, and returns the existing workspace with `created: false` (idempotent, spec scenario).
- `create_session_core(deps, input) -> Result<Session>` takes the body of `:465`. Inputs: workspace id, name, the resolved agent (the resolver behind `resolve_default_agent`, validated against the registered agents), `LaunchOptions`, env shells and a `BuildStamp` for the id and slug. Unlike the other extractions this one changes behavior on purpose: ids no longer collide within a second, and a failed insert removes the worktree. It does not start the PTY; activation does, through the frontend `session.activate-new`, as `session.create-worktree` does (`ctl/auto_approve.rs:95`, FRI-687).
- `list_worktree_requests_core`, `deny_worktree_core` take the bodies of `mcp/worktree_sessions.rs:818` and `:836`.
- `resume_session_core` is the resume arm of `approve_worktree_core` (`:961`) without the request bookkeeping; it reuses `resume_blocked_reason` and `resume_delivery` (find by name; line numbers moved). It computes escalation with `refresh_resume_escalation` from the stored launch options.
- `terminal_search_core(&PtyManager, session_id, query, limit)` takes the body of `pty.rs:3575`.
- Because a `State` cannot be built in a test, each extraction is done mechanically (the body moves, the wrapper calls it), and the tests target the core and the resulting database state, not the old body.
- Edge: every wrapper keeps its Tauri signature, so `src/` and `lib.rs` `generate_handler!` stay unchanged. The coverage test parses `lib.rs`, so no handler is added or removed.

### B. Pipeline (steps 3-4)

- `PrecheckOutcome { force_destructive: Option<&'static str>, details: Vec<DetailLine> }` returned by the precheck hook in `run_call` (`ctl/mod.rs:210`). A `Some` reason sets `destructive = true` for the dialog and the log, and `details` flow into `ConfirmPrompt`, the `ctl:confirm` payload (`ctl/bridge.rs:159`) and `confirmBody`; each value goes through `visible` and a length cut.
- `Precheck::CreateSession` reuses `check_create` (`ctl/commands/session.rs:235`). `Precheck::SendTarget` loads the target session, rejects unknown, self and non-live targets early, and forces destructive when `launch_escalates(agent, stored options, live mode)` is true (see section B2). `Precheck::ApproveRequest` loads the request and returns `unknown_request` or `self_approval`.
- Destructive-rule predicates keep the `fn(&Value, &AgentControlConfig) -> bool` signature of FRI-687. FRI-691 changes it to a `SwitchContext`; the new predicates ignore the second argument.
- `CtlHost` additions: `create_workspace(path)`, `create_session(input)`, `session_info(id)`, `send_prompt(id, text, caller)` returning a `SendOutcome` (`Delivered`, `NotReady(reason)`, `NotLive`, `DeliveryFailed`), `resume_session(id)`, `list_requests()`, `approve_request_gated(id, ApproveEdits, caller)` (calls `approve_worktree_core` with `require_feature_flag: true`), `deny_request(id, reason)`, `search_output(id, query, limit)`. `AppCtlHost` implements them with the core functions and the shared `AppHandle`; `FakeHost` scripts them.
- `SendOutcome::NotReady` carries one of `running`, `not_raw_mode`, `wrong_group`, `foreign_reader`, `draft_dirty`, `in_flight`, derived from the same checks as `ready_for_wake` and `draft_clean`; the plan adds a `not_ready_reason(session_id)` method on `SessionDelivery` rather than re-deriving them in `ctl/`.

### B2. Escalation helper and live mode (steps 3 and 5)

- New `session_escalates(agent_id, &LaunchOptions, live_mode: Option<&str>) -> bool` beside `launch_escalates` (`mcp/worktree_sessions.rs:307`, kept unchanged) and `escalation_inputs` (`:301`). It returns `launch_escalates(options)` or: preset `Auto` for Claude Code; preset `AcceptEdits` for Codex (launched with approval never, `agents/codex/adapter.rs:296-300`); live mode `bypassPermissions` or `auto`. It is NOT wired into `try_auto_approve` (design D6 explains the drift). `Precheck::SendTarget`, `ResumeTarget` and `OpenTarget` call it; the inline `session.open` check in `run_call` is deleted in favor of `OpenTarget`.
- Live mode source (new, Red test first): in `hooks/server.rs`, read `permission_mode` from the raw JSON of `UserPromptSubmit`, `Stop` and `PreToolUse` events before the `HookEvent` enum is parsed (the enum variants would drop it), store the last value per session in `AgentRuntimeState` next to `session_activity`, and add a getter. A test also checks that `nergal hook` (`hooks/cli.rs:56`) keeps the field. Codex events carry none, so the value is `None` there. The value lags a Shift+Tab switch until the next hook (accepted risk).

### B3. Wake hold (step 2b)

- `agents/state.rs`: add a hold record (owner, `turns_started` at paste, deadline) to the live terminal entry; `hold_wake(session, owner, ttl)` sets it; `wake_held(session)` is true while the owner matches, `turns_started` has not passed the recorded value and the deadline has not passed; `begin_turn` (`:486`), an owner change and `release_notes` (`:233`) clear it.
- `mcp/delivery.rs`: add `SessionDelivery::hold_wake(session_id, owner)` (default no-op; the `AppBridge` implementation calls the state method; fakes record it) and one shared helper `wake_with_hold(delivery, session, note, cb)` that calls `hold_wake` and then `wake_idle`; `session.send`, `drain_idle`, `deliver_rename` and `notify_outcome` use the helper. `ready_for_wake` (`:196`) returns `None` while `wake_held`; `not_ready_reason` returns `in_flight` for it.
- Tests: two wakes in a row, hold ends with `begin_turn`, hold expires (injected clock), the idle drain waits for the hold and then drains. The existing `delivery_wake_reserve_drain_tests.rs` must still pass; extend it with the hold cases.

### C. Backend commands (step 5)

Files: `ctl/commands/workspace.rs` (extend), `session.rs` (extend), `worktree.rs` (new). Register each in `ctl/commands/mod.rs`. Each `CommandSpec` carries the name, schema, destructive rule, executor, timeout and `public` as in the design table. Key points:

- `workspace.delete`, `session.delete`: validate in the backend, then `host.frontend_call("ui.workspace-delete" | "ui.session-delete", ..)`. If `frontend_ready()` is false, return `frontend_unavailable` and change nothing. The frontend handler calls the existing grace actions and answers `{scheduled: true, finalizes_in_ms: 7000}`.
- `workspace.reorder`: reject a list that is not a permutation of the current ids (`invalid_order`) before the write; call `db::workspaces::set_workspace_order` (`db/workspaces.rs:102`); then `ui.workspaces-reordered`.
- `workspace.set-openspec-dir` / `set-plans-dir`: the destructive predicate is "`dir` is non-blank". Blank clears the override. After a set, `ui.openspec-retarget` makes the watcher restart (`watch_openspec_for_session`, `commands/openspec.rs:365`).
- `workspace.set-env-shells`, `session.set-env-shells`: destructive when any `command` is non-blank; labels and cwd alone are safe.
- `session.send`: text length 1..=16000 (`invalid_args` otherwise); `self_send` when the caller session equals the target; the readiness decision follows the state diagram in the design; one `try_mark_in_flight` guard, released on settle; the wake hold (section B3) closes the window after the settle.
- `session.resume`: takes a ticket from `try_acquire` when a dialog confirmed the call and from `try_acquire_auto` otherwise, counts towards the rate window, skips the cap and disk checks; `Precheck::ResumeTarget` forces destructive when `launch_escalates` is true for the stored options and returns `details`; for an agent without `takes_launch_prompt`, a `message` from an external caller or with cross-session off returns `message_unavailable` before reviving; a target in its grace window returns `pending_delete`.
- `worktree.approve`: acquires a `SpawnTicket` for the request kind before the build, with `try_acquire` after a dialog and `try_acquire_auto` in free mode, and returns the reasons `limit_error` already maps (`worktree_limit`, `rate_limited`); `Precheck::ApproveRequest` returns the readable `details`. `worktree.deny` passes the caller label to `deny_worktree_core` for the outcome note. `ApproveEdits` accepts the same optional edits as the gate button (prompt text, permission preset override). Edits that raise the preset are allowed because the call is always destructive and shows them in the dialog details.
- `session.search-output`: `limit` default 20, max 100; each hit cut to 200 characters; the log redacts `query` to its length.

### D. Frontend foundations (step 6)

- `src/components/layout/panelRequests.ts` (new): `applyPanelRequest(ref, target)` checks `ref.isCollapsed()` and calls `collapse()` or `expand()`; it never touches focus. `Workspace.tsx` exposes the sidebar and right panel references to the `layout.set` handler through a small registry atom, clears `sidebarAutoCollapsedRef` for the sidebar, and writes `sidebarCollapsedAtom` and `rightCollapsedAtom` from the existing `onResize` callbacks (`:373-375`, `:422`). `layout.set` answers when the mirror shows the target (500 ms cap, `applied: false`). `fullscreen` writes `terminalFullscreenAtom`. No behavior change for the user. A vitest drives `applyPanelRequest` with fake references, because the project has no component test setup.
- `src/stores/shortcuts.ts`: extract `openPanel(type, label)` from `togglePanel` (`:165`); `togglePanel` keeps its logic and calls `openPanel` for the open branch. The tests for `togglePanel` stay unchanged.
- `src/stores/config.ts`: add `settingsSectionRequestAtom`; `SettingsPanel.tsx` reads it, sets `activeSection`, then clears it.
- `src/lib/ctl/handlers.ts` and `frontend-commands.json`: add the public frontend commands (`layout.get`, `layout.set`, `pane.*`, `panel.*`, `tab.*`, `quake.*`, `zen.set`, `settings.open`, `settings.close`, `palette.set`, `ui.action`) and the seven internal `ui.*` commands. The Rust test (names equal to frontend-executor commands) and the vitest (every name has a handler) enforce both lists.
- Handlers use the existing atoms and actions listed in the design table; none talks to Tauri directly except the delete handlers, which use the existing grace actions.

### E. `ui.action` and the classification (step 8)

- `ctl/commands/ui_actions.rs` holds `UI_ACTIONS: &[UiAction { id, class, destructive: UiDestructive }]`. A Rust test extracts the `id: "..."` values of `shortcutRegistryAtom` from `src/stores/shortcuts.ts` (same technique as `coverage_tests.rs`) and asserts the table has exactly those ids. The failure message ends with `Fix: add a row to ctl/commands/ui_actions.rs and an entry to ctl/coverage.rs.`
- `ui.actions` returns id, label, class and destructive flag per row, plus the preferred typed command in `prefer`.
- `ui.action` args: `id`, optional `session_id`, optional `zone` (`terminal`, `panel`, `sidebar`). The frontend handler activates the session, sets `focusZoneAtom`, then runs the handler. `close-tab` is destructive unless `zone` is `panel`; its predicate reads `args.zone`.
- The 79 rows are the table in `design.md` (D9). `open-agent-activity` has no key and is excluded; if FRI-687 changes it, update the row.

### F. Ledger (step 9)

- Agreed ownership with the committed FRI-689 (`agent-control-git-files`) and FRI-690 (`agent-control-integrations`) plans: this change covers `init_git_repo`, `set_workspace_openspec_dir`, `set_workspace_plans_dir` (FRI-689 design D10 and task 13.1 expect `Pending("FRI-688")` for them); FRI-689 keeps `get_workspace_openspec_dir`, `get_workspace_plans_dir` (`openspec.dirs`) and the `search` row; FRI-690 takes the nine `cross_session_*` rows. Also reclassify `create_session` (`Covered("session.create")`) and `terminal_search` (`Covered("session.search-output")`).
- Resolve each `Pending("FRI-688")` of `TAURI_COMMANDS` and `SHORTCUT_ACTIONS` as listed in design D13. Re-tag the nine `cross_session_*` entries to `Pending("FRI-690")`. Move every shortcut entry that `ui.action` makes runnable to `Covered("ui.action")`, including the ones tagged FRI-689 or FRI-690.
- Merge-conflict risk: FRI-689 (`agent-control-git-files`, untracked plan) and FRI-691 edit the same file. Resolve by keeping each entry's most specific `Covered` value; never delete another plan's entry.

### G. MCP (step 10)

- `mcp/mod.rs`: add a `ctl_route(&JsonRpcRequest) -> Option<CtlRoute>` helper. Use it in `dispatch_with_caller` (replacing the `:509` check) and in `handle_connection` (replacing the `:983` check) so both transports share the identity, cancel and close-watch code. For `tools/call` with name `ctl` or `ctl_help`, check `mcp_server_enabled` first. The daemon latches the session hint from any request of a connection (`mcp/mod.rs:971-980` latches it from `initialize` only today). `ctl_help` maps to `help` with `args.command`; `ctl` takes `command` and `args`.
- `ctl_help` maps to `help` with `args.command`; `ctl` takes `command` and `args`.
- `tool_result(id, envelope, is_error)`: one text item holding the JSON envelope; `isError = !ok`.
- `tool_definitions()` gets two entries (`:316`); update `initialize_result()` (`:275`) `instructions` with the `ctl_help` paragraph; update the shim tool list that mirrors it (verify its location in `mcp/registration.rs` or the shim module before editing; the shim vendors `tool_definitions()`).
- Registration: rewrite `apply_codex_registration` (`mcp/registration.rs:124`) so an existing entry is edited in place: set `tool_timeout_sec` to 120 when absent or lower, keep a higher value and every other user key, and update `command` or `args` in place. The startup sync (`lib.rs:1031`) already calls `register()`, so it reaches the fixed function. Claude Code: write no `MCP_TOOL_TIMEOUT` by default; task 0.2 verifies the Claude Code default and, only if it is below the budget, the launch environment raises it to the budget (never lowers; never overrides a higher user value).
- Shim (`mcp/shim.rs`): replace the single daemon connection and serial loop with a per-request task: read a line, inject the session hint into every request, connect, relay one request, write the response to a shared stdout under a mutex; keep a map from request id to the task handle so `notifications/cancelled` aborts it; other notifications are forwarded best effort on a short-lived connection; a failed connect answers that request in degraded mode and the next request tries again. Split the code into `run_with(reader, writer, connect)` so a test can drive it with fakes.
- Budget and execution: add a `CallBudget` (120 s, injectable) to `execute` for transport `mcp`, started when the shim receives the request. Add an execution allowance function in `ctl/registry.rs` (60 s for `session.create`, `session.create-worktree`, `session.resume`, `worktree.approve`; `timeout_secs` for the rest). The MCP confirmation wait is `min(90 s, budget - allowance - 5 s)`. After Allow, spawn the backend executor as a task; if the remaining budget ends first return `still_running` and let the task finish and write the activity record; return `confirmation_expired` before starting when less than the allowance is left.
- Annotations table test (existing, 15 rows) grows to 17; the `ctl` row is `readOnlyHint: false, destructiveHint: false, openWorldHint: false`.

### H. Skill (step 11)

- New `src-tauri/src/agent_skill.rs`: `SkillTarget { dir: PathBuf }`, `sync(&SkillTarget, enabled) -> SkillOutcome { Installed, Removed, Unchanged, Failed(String) }`. `SKILL.md` begins with frontmatter (`name: nergal`, `description`), then the marker `<!-- managed by Nergal -->` on the next line. Use `atomic_write::write_atomic` (`atomic_write.rs:25`). Production targets: the `skills/nergal/` folder of Claude Code's user skills directory (honoring `CLAUDE_CONFIG_DIR`, as `agents/claude_code/conversation.rs:205` does; removal also deletes the empty `nergal` folder) and the `.agents/skills/nergal/` folder under the home directory for Codex (Codex detects changes without a restart), both resolved with `dirs`; the code and tests never name a literal home path. `sync` runs once per target and a failure in one does not stop the other; `SkillOutcome` is reported per agent (`skill.claude`, `skill.codex`).
- Add `src-tauri/resources/agent-skill/nergal/SKILL.md` and `include_str!` it. No bundle config change.
- Wire `sync` after the config write in `agent_control_set` (FRI-687), in the `agent-control.set` executor (result field `skill` with `claude` and `codex`), and once in `lib.rs` setup (reconcile). A failure logs a warning and never blocks the switch.
- Cross-platform: `dirs` and `std::fs` only; no `cfg` seam is added.

## Per-phase risk

| Phase | Risk | Mitigation |
|---|---|---|
| 1 | FRI-687 changed names or lines | Task 1.1 re-verifies; every fact above is marked. |
| 1 | A core extraction changes behavior of a shipped Tauri command | The extraction is mechanical (a `State` cannot be built in a test); tests cover the cores and the resulting database state; one commit per extraction. |
| 3-4 | Precheck forced-destructive path skips the dialog in free mode wrongly | Table-driven test over `(free mode, forced, rule)`; reuse FRI-687 `decide` tests. |
| 5 | `workspace.delete` / `session.delete` with no webview deletes nothing and hangs | Fail closed with `frontend_unavailable`; test with a `FakeHost` whose `frontend_ready` is false. |
| 5 | `session.send` double-delivery or a stuck in-flight marker | Release the marker in the settle callback and on error; test the failure path. |
| 5 | `worktree.approve` approves the caller's own request | `ApproveRequest` precheck refuses `self_approval`; test with caller equal to requester. |
| 6 | `openPanel` extraction changes shortcut behavior | Keep the existing `togglePanel` vitest cases green; add open-twice-stays-open test. |
| 6 | A panel request leaves the panel size and the flag apart | `applyPanelRequest` drives the panel reference, never the flag; the flags stay derived from `onResize`; `layout.set` reports `applied` from the flag; vitest with fake references. |
| 7-8 | `ui.action` handler throws after the dialog was confirmed | Bridge catches and returns `frontend_error`; logged as `error`. |
| 8 | A new shortcut is added without a row | The coverage test fails with a remediation message. |
| 9 | Ledger merge conflict with FRI-689 / FRI-691 | Edit entries, never reorder or delete; rebase last-merged plan. |
| 10 | A client times out while a dialog is open, or a queued call starts late | `tool_timeout_sec` 120 at registration and reconcile; the concurrent shim means nothing queues; the MCP confirmation wait is bounded by budget minus the execution allowance; `still_running` and `confirmation_expired` cover the rest; no global `MCP_TOOL_TIMEOUT` change. Residual: a user-lowered timeout still cancels the call on the client side. |
| 5 | `session.send` double delivery in the window between the submit and the turn-start hook | `SessionDelivery::hold_wake` through one shared helper, keyed to owner and turn count and cleared by `release_notes`; tests with a fake delivery for two sends, hold cleared by `begin_turn`, expiry, and the drain waiting. The drain behavior change is declared in the spec. |
| 1 | The new `create_session_core` changes id and slug text for the sidebar path too | The core is the only creator; Red tests for unique ids and rollback; the format keeps the `-{n}` suffix of `derive_worktree_slug_unique`. |
| 7 | A session switch from `ui.action` re-runs the focus effects of `Workspace` | `ui.action` never changes the active session (`not_active`); `session-1` to `session-9` are excluded. |
| 5 | A creating command in a non-git workspace fails or escapes the limits | Resume-kind ticket for sessions without a worktree; Red test "Session in a non-git workspace". |
| 5 | The auto cap does not count sessions started through ctl | Auto tickets call `register_session`; test with ten live sessions. |
| 10 | The `ctl` tool route skips the close watch or the `mcp_server_enabled` gate | One shared `ctl_route`; tests for off-gate (`mcp_disabled`) and for cancel on close. |
| 10 | Annotations table conflicts with FRI-691 (33 tools) | Whichever archives second rebases to 35; noted in design Risks. |
| 11 | Skill removal deletes a user's own file | Marker check before delete; test with an unmarked file. |
| 11 | Startup reconcile removes the skill of a user who edited it | Same marker rule; an edited marked file is rewritten on enable only, removed on disable. |

## Task 0.2 result: Claude Code default MCP tool timeout

The Claude Code MCP documentation (code.claude.com/docs/en/mcp, section on time limits for MCP tool calls) states that when `MCP_TOOL_TIMEOUT` is unset the limit is about 28 hours. That is far above the 120 s call budget, so Nergal sets no `MCP_TOOL_TIMEOUT` at launch. The rule stays: Nergal never lowers a value and would only raise a user value below the budget. `MCP_TIMEOUT` (60 s) is the start-of-response limit for HTTP, SSE and connector servers; the Nergal shim is a stdio server, so it does not apply.

## Revision 3: settings `defaultMode` (group 14)

Verified codebase facts (do not re-assume):
- `session_escalates(agent, options, live_mode)` at `src-tauri/src/mcp/worktree_sessions.rs:437` is pure; its callers are `ctl/commands/common.rs:171` (`target_unprompted`), `ctl/precheck.rs:249` (`create_worktree_judging`), `ctl/precheck.rs:281` (`create_session`) and `mcp/worktree_sessions.rs:346` (`request_escalates`). The existing tests in `worktree_sessions_escalates_tests.rs` keep calling it unchanged.
- The Claude Code adapter pushes no flag for `PermissionPreset::Default` (`agents/claude_code/adapter.rs:264`), so the CLI starts in `permissions.defaultMode`.
- `agents/claude_code/plans_path.rs:57` already walks the user, project and local settings files for `plansDirectory`; the new reader follows its layout and adds the managed file.
- A session's cwd is `worktree_path`, else `db.workspace_repo_path(workspace_id)` (`commands/plans.rs:404`); the create prechecks have the workspace repo (`session::target_repo`, `plan.workspace.repo_path`); a gate request has `req.repo_path`.

Plan: `default_mode.rs` returns `ConfiguredMode::{Set, Unset, Unreadable}` from the first layer (managed, local, project, user) that sets `permissions.defaultMode`; a missing file is skipped, any other read error, a parse error or a non-string mode is `Unreadable`. `session_escalates_at` calls `session_escalates` and, only for `claude-code` with no live mode and the `default` preset (or no stored options), the settings closure. Callers pass `|| configured_default_mode(&cwd)`; with no cwd the closure returns `Unreadable` (fail closed). Risk: an extra file read per precheck, only on the narrow branch; no cache, so a settings edit is seen at once.

## Revision 4: the settings a new worktree sees (group 15)

Verified codebase facts (do not re-assume):
- `settings_layers(cwd, home, managed)` at `src-tauri/src/agents/claude_code/default_mode.rs:41` pushes the managed file, `<cwd>/.claude/settings.local.json`, `<cwd>/.claude/settings.json` and `<home>/.claude/settings.json`; `machine_layers()` at `src-tauri/src/agents/claude_code/default_mode.rs:30` returns `dirs::home_dir()` and is empty under `cfg(test)` (`src-tauri/src/agents/claude_code/default_mode.rs:37`).
- `projects_dirs` at `src-tauri/src/agents/claude_code/conversation.rs:205` resolves `CLAUDE_CONFIG_DIR` (non-empty) else `home/.claude`.
- `settings_mode_at(cwd)` at `src-tauri/src/mcp/worktree_sessions.rs:471` is the closure body of every caller; `create_worktree_judging` (`src-tauri/src/ctl/precheck.rs:257`), `create_session` (`src-tauri/src/ctl/precheck.rs:291`, a worktree when `plan.kind` creates one) and `request_escalates` (`src-tauri/src/mcp/worktree_sessions.rs:346`) read at the repository.
- `refresh_resume_escalation(req, stored)` at `src-tauri/src/mcp/worktree_sessions.rs:481` has two callers that hold the target `Session`: `src-tauri/src/mcp/worktree_sessions.rs:771` and `src-tauri/src/ctl/auto_approve.rs:92`.

Plan:
- `default_mode.rs`: the user layer becomes `<config dir>/settings.json`, where the config dir comes from a pure `user_config_dir(claude_config_dir, home)`; `machine_layers` passes `std::env::var_os("CLAUDE_CONFIG_DIR")`. Add a reader that walks the same layers without the local one.
- `worktree_sessions.rs`: add `settings_mode_new_worktree(repo)` that returns the stricter of the two views (a view that skips approval wins). The create paths call it; existing sessions keep `settings_mode_at`.
- Resume: `PendingWorktreeRequest` gains `settings_cwd: Option<PathBuf>` with `#[serde(skip)]`; `refresh_resume_escalation` takes the target's worktree path and stores it; `request_escalates` reads at `settings_cwd` for a resume, else at the repository.
- Risk: one more file read per create precheck, on the narrow branch only. No new lock or shared state.

## Revision 5: mouse reports do not dirty the draft (group 16)

Verified codebase facts (do not re-assume):
- `terminal_scroll_inner` at `src-tauri/src/pty.rs:3363` sets `edited = true` for every alt-screen tick (`:3384-3389`) and calls `note_input(.., InputKind::Edit)` at `:3403-3405`.
- `terminal_mouse_button_inner` notes `InputKind::Edit` when `session.is_mouse_grabbed()` and the kind is a press (`src-tauri/src/pty.rs:3487-3494`).
- `TerminalSession::is_mouse_grabbed` at `src-tauri/src/terminal/session.rs:998`; `mouse_wheel` at `:1069` sends the wheel to wezterm, which writes a mouse report when reporting is on and arrow keys on the alt screen otherwise.
- Existing tests to rewrite: `a_wheel_tick_dirties_the_draft_only_on_the_alt_screen` (`src-tauri/src/pty_launch_rename_input_tests.rs:95`) and `a_mouse_press_dirties_the_draft_only_while_mouse_reporting_is_on` (`:110`).

Plan:
- `terminal_scroll_inner`: read `is_mouse_grabbed()` under the same session lock, before `mouse_wheel`; `edited` is true only on the alt screen with reporting off.
- `terminal_mouse_button_inner`: drop the `note_input` call and the `reports` read that only fed it.
- Risk: none on locks (same lock order; one fewer `note_input`).

