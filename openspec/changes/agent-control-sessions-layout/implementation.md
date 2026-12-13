# Implementation Plan: agent-control-sessions-layout

> Grounded in the working tree of the FRI-678 worktree, symbols verified 2026-12-13. FRI-687 (`agent-control-foundation`) is built in the same tree and not merged. Every `ctl/` fact is marked "(FRI-687, re-verify after merge)". Behaviour, not only existence, was checked for the facts below. No schema change: no migration is needed (the latest is `src-tauri/migrations/037_agent_activity.sql`).

## Verified codebase facts (do not re-assume)

### FRI-687 surface this change builds on (FRI-687, re-verify after merge)

- `execute(ctx, caller, params, cancel)` is at `src-tauri/src/ctl/mod.rs:139`. It reads `params.command` and `params.args` and hard-codes `transport: "cli"` for the activity record at `ctl/mod.rs:180`. Plan: add a `Transport` parameter.
- `run_call` is at `ctl/mod.rs:204`; `dispatch` is at `ctl/mod.rs:323`.
- `Precheck` has one variant, `CreateWorktree` (`ctl/registry.rs:22-24`). Plan: add `CreateSession`, `SendTarget`, `ApproveRequest`.
- `CtlHost` is at `ctl/host.rs:54`. `approve_request(&self, &str) -> Result<Session, String>` is at `:79` and `resolve_request(&self, &str, RequestOutcome)` at `:80`. `FakeHost` implements both at `:132` and `:136` (this is the default-method block; the scripted fake lives in `ctl/fake_host.rs`).
- `classify_caller` is at `ctl/caller.rs:80`. It takes `(agents, resolved, peer_pid, recorded_start, proc, session_name)`.
- `commands/` today: `agent_control.rs`, `session.rs`, `settable.rs`, `settings.rs`, `workspace.rs` (683 bytes: `workspace.list` only). New files go beside them: `commands/workspace.rs` (extend), `commands/layout.rs`, `commands/ui_actions.rs`, `commands/worktree.rs`.
- `ctl/coverage.rs` holds `TAURI_COMMANDS` (about `:9`) and `SHORTCUT_ACTIONS` (about `:417`). Its test (`ctl/coverage_tests.rs:4`) parses `lib.rs` with `include_str!`. The foundation test asserts the frontend-executor names equal `src/lib/ctl/frontend-commands.json`.

### Daemon and MCP

- `tool_ok` is at `src-tauri/src/mcp/mod.rs:219`, `tool_definitions()` at `:316`. `dispatch_with_caller` handles `nergal/ctl` at `:509` through `crate::ctl::execute(ctx, caller, &req.params, CancelToken::never())`. `handle_connection` has the second `nergal/ctl` branch at `:983`: it resolves identity (`conn_identity.resolve`), calls `classify_caller`, builds the cancel token, and races the call against the connection close. A `tools/call` for `ctl` must reach the same code.
- `tools/call` is gated by `mcp_server_enabled`; the `nergal/ctl` method is not (comment at `mcp/mod.rs:508`).
- `SessionDelivery::ready_for_wake(&self, &str) -> Option<OwnerKey>` is at `mcp/delivery.rs:51`; `draft_clean` at `:74` (default true; the PTY implementation at `:154` reads the terminal grid); `wake_idle(&self, &str, &str, SettleCallback)` at `:48` (trait) and `:119` (PTY); `try_mark_in_flight(&str) -> bool` at `:379`; `sanitize_for_pty` at `:344` (and a `pub(crate)` copy at `pty.rs:2563`).
- (FRI-687 review fixes in progress, re-verify after merge) `approve_worktree_core` is at `mcp/worktree_sessions.rs:959`; `list_worktree_requests` at `:816`, `deny_worktree_request` at `:834`, `approve_worktree_request` at `:862`, `build_worktree_session` at `:1092`, `resume_delivery` at `:1261`, `escalation_inputs` at `:299`, `refresh_resume_escalation` just below it, `try_auto_approve` at `:329`, `outcome_note` at `:609`, `notify_outcome` at `:634`, `BuildStamp` at `:905`. The old `resume_blocked_reason`/`resume_with_delivery` anchors (`:1200`, `:1264`) moved; find them by name.
- (FRI-687, re-verify after merge) `SpawnGuard::try_acquire` is at `ctl/spawn_guard.rs:113` and `try_acquire_auto` (global budget of sessions started without a human) at `:120`; both return a `SpawnTicket` (`:46`).
- `reserve_wake_turn` is at `agents/state.rs:517`; the idle drain calls it at `mcp/delivery.rs:505`. `delivery_busy` (`mcp/messaging.rs:43`) turns true only on the `UserPromptSubmit` hook, which is why the reservation is needed.
- `apply_codex_registration` is at `mcp/registration.rs:124` and sets no timeout; the Codex 0.177.1 binary knows `tool_timeout_sec`. The Claude Code binary knows `MCP_TOOL_TIMEOUT`. `CONFIRM_TIMEOUT` is `ctl/mod.rs:30` (90 s). The shim loop is `mcp/shim.rs:59-119`; the close-watch `tokio::select!` is near `mcp/mod.rs:1004`.
- `create_session` builds `session_id` and the slug from a second-resolution timestamp and creates the worktree before the insert, with no rollback (`commands/workspaces_sessions.rs:495-540`); `resolve_default_agent` is at `:1279`; `CLAUDE_CONFIG_DIR` is read at `agents/claude_code/conversation.rs:205`.
- `closeTabAction` (`src/stores/rightPanel.ts:197`) returns nothing and does `if (tab.dirty) return prev`; it has no discard branch. `openPanel`'s focus call is the `requestAnimationFrame(() => focusZone("panel"))` in `togglePanel` (`src/stores/shortcuts.ts:203`).
- `find_matches` (`src-tauri/src/terminal/session.rs:1554`) returns one `SearchMatch` per hit with `segments`, returns empty for a query over `SEARCH_MAX_QUERY_CHARS` (256) and scans up to `SEARCH_MAX_MATCHES` (10,000) before any limit.

### Backend commands to extract cores from (verified against the working tree)

- `create_workspace` `commands/workspaces_sessions.rs:130` does a plain `INSERT`; a duplicate path fails on the UNIQUE index. `probe_workspace_path` `:176`, `delete_workspace` `:246`, `reorder_workspaces` `:409`, `create_session` `:465`, `refuse_last_root_session` `:572`, `delete_session` `:688`, `rename_session_inner` `:842` (no Tauri types), `update_session_env_shells` `:1150`, workspace env shell getters/setters `:1161` / `:1171`.
- `commands/openspec.rs`: `get_workspace_openspec_dir` `:285`, `set_workspace_openspec_dir` `:305`, `get_workspace_plans_dir` `:326`, `set_workspace_plans_dir` `:351`, `watch_openspec_for_session` `:365`.
- `commands/git.rs:9` `init_git_repo`; `worktree.rs:24` `init_repo`.
- `pty.rs`: `write_to_session_pty` `:2552`, `queue_session_prompt_inner` `:2645`, `deliver_prompt_to_session` `:3038`, `terminal_search` `:3575`.
- `db/workspaces.rs:102` `set_workspace_order`.
- `models.rs`: `EnvShellDef { label, command, cwd }`; `LaunchOptions { permission_preset, allow_skip_in_cycle, startup_command }`.
- `atomic_write.rs:25` `write_atomic(path, contents)` is the file writer to use for the skill.

### Frontend

- `shortcutRegistryAtom` is at `src/stores/shortcuts.ts:529`; `togglePanel` at `:165` toggles (closes the open view) and is called by the `open-*` handlers from `:609`. Handlers are closures; `ui.action` calls `handler()`.
- The sidebar collapsed flag is `useState` at `src/components/layout/Workspace.tsx:62`, with an effect at `:116-119` that runs on change. There is no atom for it; `toggleSidebarAtom` is a counter.
- `SectionId` is local to `src/components/settings/SettingsPanel.tsx` (about `:2162`); `settingsOpenAtom` is in `src/stores/config.ts`.
- Deletes with an Undo window: `deleteSessionWithGraceAction` and `deleteWorkspaceWithGraceAction` in `src/stores/pendingDeletes.ts` (5000 ms grace plus 2000 ms slack); the finalize step invokes `delete_session` / `delete_workspace`.
- `src/lib/ctl/handlers.ts` and `src/lib/ctl/frontend-commands.json` hold the frontend-executor names. FRI-691 adds `browser.tab-open` and `browser.tab-close` to the same files.

### Not present today (verified absent)

- `src-tauri/src/agent_skill.rs`, `src-tauri/resources/`, `sidebarCollapsedAtom`, `settingsSectionRequestAtom`, `openPanel`, `ctl/commands/{layout,ui_actions,worktree}.rs`.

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
- `list_worktree_requests_core`, `deny_worktree_core` take the bodies of `mcp/worktree_sessions.rs:780` and `:798`.
- `resume_session_core` is the resume arm of `approve_worktree_core` (`:923`) without the request bookkeeping; it reuses `resume_blocked_reason` and `resume_delivery` (find by name; line numbers moved). It computes escalation with `refresh_resume_escalation` from the stored launch options.
- `terminal_search_core(&PtyManager, session_id, query, limit)` takes the body of `pty.rs:3575`.
- Edge: every wrapper keeps its Tauri signature, so `src/` and `lib.rs` `generate_handler!` stay unchanged. The coverage test parses `lib.rs`, so no handler is added or removed.

### B. Pipeline (steps 3-4)

- `PrecheckOutcome { force_destructive: Option<&'static str> }` returned by the precheck hook in `run_call` (`ctl/mod.rs:204`). A `Some` reason sets `destructive = true` for the dialog and the log.
- `Precheck::CreateSession` reuses `check_create` (`ctl/commands/session.rs:235`). `Precheck::SendTarget` loads the target session, rejects unknown, self and non-live targets early, and forces destructive when its stored `LaunchOptions.permission_preset` is `bypass`. `Precheck::ApproveRequest` loads the request and returns `unknown_request` or `self_approval`.
- Destructive-rule predicates keep the `fn(&Value, &AgentControlConfig) -> bool` signature of FRI-687. FRI-691 changes it to a `SwitchContext`; the new predicates ignore the second argument.
- `CtlHost` additions: `create_workspace(path)`, `create_session(input)`, `session_info(id)`, `send_prompt(id, text, caller)` returning a `SendOutcome` (`Delivered`, `NotReady(reason)`, `NotLive`, `DeliveryFailed`), `resume_session(id)`, `list_requests()`, `approve_request_gated(id, ApproveEdits, caller)` (calls `approve_worktree_core` with `require_feature_flag: true`), `deny_request(id, reason)`, `search_output(id, query, limit)`. `AppCtlHost` implements them with the core functions and the shared `AppHandle`; `FakeHost` scripts them.
- `SendOutcome::NotReady` carries one of `running`, `not_raw_mode`, `wrong_group`, `foreign_reader`, `draft_dirty`, `in_flight`, derived from the same checks as `ready_for_wake` and `draft_clean`; the plan adds a `not_ready_reason(session_id)` method on `SessionDelivery` rather than re-deriving them in `ctl/`.

### C. Backend commands (step 5)

Files: `ctl/commands/workspace.rs` (extend), `session.rs` (extend), `worktree.rs` (new). Register each in `ctl/commands/mod.rs`. Each `CommandSpec` carries the name, schema, destructive rule, executor, timeout and `public` as in the design table. Key points:

- `workspace.delete`, `session.delete`: validate in the backend, then `host.frontend_call("ui.workspace-delete" | "ui.session-delete", ..)`. If `frontend_ready()` is false, return `frontend_unavailable` and change nothing. The frontend handler calls the existing grace actions and answers `{scheduled: true, finalizes_in_ms: 7000}`.
- `workspace.reorder`: reject a list that is not a permutation of the current ids (`invalid_order`) before the write; call `db::workspaces::set_workspace_order` (`db/workspaces.rs:102`); then `ui.workspaces-reordered`.
- `workspace.set-openspec-dir` / `set-plans-dir`: the destructive predicate is "`dir` is non-blank". Blank clears the override. After a set, `ui.openspec-retarget` makes the watcher restart (`watch_openspec_for_session`, `commands/openspec.rs:365`).
- `workspace.set-env-shells`, `session.set-env-shells`: destructive when any `command` is non-blank; labels and cwd alone are safe.
- `session.send`: text length 1..=16000 (`invalid_args` otherwise); `self_send` when the caller session equals the target; the readiness decision follows the state diagram in the design; one `try_mark_in_flight` guard, released on settle.
- `session.resume`: takes a ticket from `try_acquire_auto` (global budget) and counts towards the rate window, skips the cap and disk checks; `Precheck::ResumeTarget` forces destructive when the stored options escalate and returns `details`; a `message` from an external caller, or with cross-session off, returns `message_unavailable` before reviving; a target in its grace window returns `pending_delete`.
- `worktree.approve`: acquires a `SpawnTicket` for the request kind before the build (`rate_limited`, `worktree_limit`, `disk_low`, `builds_in_flight`); `Precheck::ApproveRequest` returns the readable `details`. `worktree.deny` passes the caller label to `deny_worktree_core` for the outcome note. `ApproveEdits` accepts the same optional edits as the gate button (prompt text, permission preset override). Edits that raise the preset are allowed because the call is always destructive and shows them in the dialog sentence.
- `session.search-output`: `limit` default 20, max 100; each hit cut to 200 characters; the log redacts `query` to its length.

### D. Frontend foundations (step 6)

- `src/stores/layout.ts`: add `sidebarCollapsedAtom`. In `Workspace.tsx`, the effect at `:116-119` writes the flag into it. No behavior change for the user.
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

- `mcp/mod.rs`: add a `ctl_route(&JsonRpcRequest) -> Option<CtlRoute>` helper. Use it in `dispatch_with_caller` (replacing the `:509` check) and in `handle_connection` (replacing the `:983` check) so both transports share the identity, cancel and close-watch code. For `tools/call` with name `ctl` or `ctl_help`, check `mcp_server_enabled` first.
- `ctl_help` maps to `help` with `args.command`; `ctl` takes `command` and `args`.
- `tool_result(id, envelope, is_error)`: one text item holding the JSON envelope; `isError = !ok`.
- `tool_definitions()` gets two entries (`:316`); update `initialize_result()` (`:275`) `instructions` with the `ctl_help` paragraph; update the shim tool list that mirrors it (verify its location in `mcp/registration.rs` or the shim module before editing; the shim vendors `tool_definitions()`).
- Registration: `apply_codex_registration` (`mcp/registration.rs:124`) writes `tool_timeout_sec` (CONFIRM_TIMEOUT plus a 30 s margin, so 120) and keeps a larger existing value; the Claude Code launch environment gets `MCP_TOOL_TIMEOUT` (milliseconds) when the user has not set it (find the env builder of the Claude adapter before editing). `ctl_route` stamps the call start; after Allow, `execute` returns `call_expired` when the elapsed time exceeds the budget. The shim must stay serial: add the regression test next to the existing shim tests.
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
| 2 | A core extraction changes behavior of a shipped Tauri command | Existing tests run before and after; one commit per extraction. |
| 3-4 | Precheck forced-destructive path skips the dialog in free mode wrongly | Table-driven test over `(free mode, forced, rule)`; reuse FRI-687 `decide` tests. |
| 5 | `workspace.delete` / `session.delete` with no webview deletes nothing and hangs | Fail closed with `frontend_unavailable`; test with a `FakeHost` whose `frontend_ready` is false. |
| 5 | `session.send` double-delivery or a stuck in-flight marker | Release the marker in the settle callback and on error; test the failure path. |
| 5 | `worktree.approve` approves the caller's own request | `ApproveRequest` precheck refuses `self_approval`; test with caller equal to requester. |
| 6 | `openPanel` extraction changes shortcut behavior | Keep the existing `togglePanel` vitest cases green; add open-twice-stays-open test. |
| 6 | Sidebar mirror lags the real state | Write it in the effect that already tracks the flag; `layout.set` re-reads after toggling. |
| 7-8 | `ui.action` handler throws after the dialog was confirmed | Bridge catches and returns `frontend_error`; logged as `error`. |
| 8 | A new shortcut is added without a row | The coverage test fails with a remediation message. |
| 9 | Ledger merge conflict with FRI-689 / FRI-691 | Edit entries, never reorder or delete; rebase last-merged plan. |
| 10 | A Codex or Claude client times out while a dialog is open | `tool_timeout_sec` and `MCP_TOOL_TIMEOUT` above the 90 s dialog; `call_expired` guard; serial-shim test. Residual: a user-lowered timeout still cancels the call on the client side and the dialog can stay open until its own timeout. |
| 5 | `session.send` double delivery in the 250 ms to turn-start window | `reserve_wake_turn` after the submit; two-sends-in-a-row test. |
| 2 | The new `create_session_core` behavior change breaks the sidebar flow | Characterization test of the old output first; BuildStamp ids keep the format. |
| 10 | The `ctl` tool route skips the close watch or the `mcp_server_enabled` gate | One shared `ctl_route`; tests for off-gate (`mcp_disabled`) and for cancel on close. |
| 10 | Annotations table conflicts with FRI-691 (33 tools) | Whichever archives second rebases to 35; noted in design Risks. |
| 11 | Skill removal deletes a user's own file | Marker check before delete; test with an unmarked file. |
| 11 | Startup reconcile removes the skill of a user who edited it | Same marker rule; an edited marked file is rewritten on enable only, removed on disable. |
