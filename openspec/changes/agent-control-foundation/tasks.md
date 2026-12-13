Read implementation.md first: it holds the verified facts, the file plan and the execution order.

## 1. Activity table

- [ ] 1.1 Test (Red): in `src-tauri/src/db/agent_activity_tests.rs`, insert one entry and read it back with every column; insert 5001 entries and assert 5000 rows remain and the first id is gone ("Activity log" → Retention); `list_agent_activity(2, None)` returns the two newest, `before_id` pages older rows.
- [ ] 1.2 Add `src-tauri/migrations/037_agent_activity.sql`: table `agent_activity` (`id INTEGER PRIMARY KEY AUTOINCREMENT`, `ts_ms INTEGER NOT NULL`, `transport TEXT NOT NULL`, `caller_kind TEXT NOT NULL`, `caller_session_id TEXT NULL`, `caller_label TEXT NOT NULL`, `command TEXT NOT NULL`, `args_summary TEXT NOT NULL`, `destructive INTEGER NOT NULL`, `confirmation TEXT NOT NULL`, `outcome TEXT NOT NULL`, `error_reason TEXT NULL`, `duration_ms INTEGER NOT NULL`; no FK) and index `idx_agent_activity_ts(ts_ms)`; register it at the end of `migrate()` in `src-tauri/src/db/mod.rs`.
- [ ] 1.3 Add `src-tauri/src/db/agent_activity.rs` with `ActivityEntry`, `insert_agent_activity` (insert + prune to 5000 newest) and `list_agent_activity(limit, before_id)`.

## 2. Config switches and change notifier

- [ ] 2.1 Test (Red): in `src-tauri/src/config_agent_control_tests.rs`, a config JSON without `agent_control` loads with both switches `false`; in `src-tauri/src/commands/config_misc.rs` tests, `merge_config_over` drops `agent_control` from the overlay ("A stale frontend save keeps the switch"); a registered test listener fires once after a successful `save()` to a temp path and not after a failed write ("Failed write emits nothing").
- [ ] 2.2 Add `AgentControlConfig { enabled, free_mode }` (serde default, both `false`) and the `agent_control` field to `Config` in `src-tauri/src/config.rs`.
- [ ] 2.3 Add the process-global change listener (`set_change_listener`, `notify_change`) to `config.rs`; call it in `save()` after `write_atomic` succeeds.
- [ ] 2.4 Add `"agent_control"` to `BACKEND_OWNED_CONFIG_KEYS`; call `notify_change` after the raw write in `set_notification_level`.
- [ ] 2.5 Add the Tauri command `agent_control_set(enabled: Option<bool>, free_mode: Option<bool>)` that refuses `free_mode: true` while `enabled` ends `false` (`invalid_state`) and saves.

## 3. Registry, schema validator, redaction, authorization

- [ ] 3.1 Test (Red): `src-tauri/src/ctl/schema_tests.rs` — a missing required key, a wrong type, an extra key with `additionalProperties: false`, and a value outside an `enum` each fail; a valid object passes ("Missing required argument", "Extra argument").
- [ ] 3.2 Test (Red): `src-tauri/src/ctl/registry_tests.rs` — `help_json` lists exactly the 14 public names of "Help lists the first command set"; every name matches the name pattern; names are unique; every schema uses only supported keywords; `help_json(None, false)` has `app_running: false` and `agent_control: null`.
- [ ] 3.3 Test (Red): `src-tauri/src/ctl/redact_tests.rs` — `{"api_key":"sk-123","prompt":"hola"}` → `{"api_key":"***","prompt":"hola"}`; a 300-char prompt → 80 chars + `…`; `settings.set` keeps `"key":"claude_binary"`; summary length ≤ 400.
- [ ] 3.4 Test (Red): `src-tauri/src/ctl/authorize_tests.rs` — table over switch states: off + `settings.get` → `agent_control_disabled`; off + `agent-control.status` → run without confirm; off + `agent-control.set {enabled:true}` → confirm; off + `agent-control.set {free_mode:true}` → `invalid_state`; on/free off + `settings.set claude_binary` → confirm; on/free off + `settings.set panel_glow` → run, `not_needed`; on/free on + `settings.set claude_binary` → run, `free_mode`; on/free on + `agent-control.set {enabled:true}` (stored free mode true, enabled false) → confirm; on + `agent-control.set {enabled:false}` → run without confirm; `session.create-worktree` with `permission_preset: bypass`, non-blank `startup_command`, or `allow_skip_in_cycle: true` → destructive.
- [ ] 3.5 Implement `src-tauri/src/ctl/{mod.rs,schema.rs,registry.rs,redact.rs,authorize.rs}` per implementation.md §3, with `CtlError` reason constructors.

## 4. Host, bridge and activity recording

- [ ] 4.1 Test (Red): `src-tauri/src/ctl/bridge_tests.rs` — `call` with the ready flag unset returns `frontend_unavailable` and emits nothing; a `respond` with the matching id resolves `call`; no response within a 50 ms test timeout returns `frontend_timeout` and a later `respond` for that id is ignored; `reset()` clears the ready flag ("Backend to frontend command bridge").
- [ ] 4.2 Test (Red): `src-tauri/src/ctl/activity_tests.rs` — `record` with a `FakeHost` inserts one row and emits one `ctl:activity` with the same id; a DB error still returns and emits nothing.
- [ ] 4.3 Implement `ctl/host.rs` (`CtlHost` trait with `async_trait`, `NoopHost`, test `FakeHost`), `ctl/bridge.rs` (`CtlBridge`, `AppCtlHost`) and `ctl/activity.rs` per implementation.md §4.

## 5. Worktree approval core and auto-approval

- [ ] 5.1 Test (Red): in `src-tauri/src/mcp/worktree_sessions_auto_tests.rs`, with agent control on and free mode off, `create_worktree_session` without launch options returns `status: "pending"` and `auto_approve: true`, emits no `worktree:request`, and calls the host's auto-approve once with the request id ("Request approved at once"); with `permission_preset: "bypass"` it returns `auto_approve: false` and emits `worktree:request` ("Escalation input waits in the gate"); with free mode on and `startup_command: "pnpm install"` it auto-approves ("Free mode approves escalation inputs"); with agent control off it never auto-approves; `request_session_resume` with agent control on auto-approves ("Resume is approved at once").
- [ ] 5.2 Test (Red): a request inserted while agent control was off stays pending after the config flips on and a sweeper tick runs ("Earlier request is not swept"); an extra `auto_approve: true` tool argument changes nothing ("No tool argument requests auto-approval").
- [ ] 5.3 Extract `queue_session_prompt_inner(&PtyManager, ..)` in `src-tauri/src/pty.rs`; the Tauri command wraps it.
- [ ] 5.4 Extract `approve_worktree_core(ApproveDeps, request_id, edits, require_feature_flag)` from `approve_worktree_request` in `src-tauri/src/mcp/worktree_sessions.rs` without behaviour change; make the Tauri command a wrapper; run the existing `worktree_sessions_*_tests.rs` green.
- [ ] 5.5 Add `escalation_inputs(&PendingWorktreeRequest)` and the auto-approval branch to `create_worktree_session` and `request_session_resume` (return `auto_approve`, skip the gate emit, call `host.spawn_auto_approve`).
- [ ] 5.6 Implement `AppCtlHost::spawn_auto_approve`: `spawn_blocking` → `approve_worktree_core` → `frontend_call("session.activate-new", ..)` → activity entry `worktree.auto-approve` with the requester as caller and outcome `ok` or `error` ("Auto-approval failure is reported").

## 6. Backend commands

- [ ] 6.1 Test (Red): `src-tauri/src/ctl/commands/settings_tests.rs` (temp config path) — `settings.set panel_glow true` writes it and fires the listener once ("Set a plain key"); `value: "yes"` → `invalid_args` and no write ("Wrong type"); `theme_mode` → `not_settable` with hint `use theme.set`; `agent_control.enabled` → `not_settable` with hint `use agent-control.set`; `keymap_overrides` → `not_settable`; `nope` → `unknown_setting`; `settings.get key=cross_session.enabled` returns the bool; `settings.list` holds `cross_session.enabled` with type `boolean`.
- [ ] 6.2 Test (Red): the side-effect table routes `mcp_server_enabled` to the `mcp_set_enabled` core (assert through an injected setter table, not real agent configs) ("Side-effect key uses the dedicated logic").
- [ ] 6.3 Test (Red): `src-tauri/src/ctl/commands/agent_control_tests.rs` — `status` returns both switches; `set {enabled:true}` writes and emits `ctl:switch-changed` with the caller label; `set {enabled:false}` writes without a confirm.
- [ ] 6.4 Test (Red): `src-tauri/src/ctl/commands/session_tests.rs` — `session.list workspace_id=W1` returns only `W1`'s sessions ("Filter by workspace"); `session.create-worktree` with a blank prompt → `invalid_args`; an external caller without `workspace_id`/`session_id` → `invalid_args`; an unknown workspace → `invalid_workspace`; with `agent_spawned_worktrees.enabled: false` it still calls the build ("Works with agent-spawned worktrees off"); an identified caller with no workspace argument uses its session's workspace; on success it queues the prompt and calls `session.activate-new` once.
- [ ] 6.5 Implement `src-tauri/src/ctl/commands/{agent_control,settings,workspace,session}.rs` per implementation.md §6.

## 7. Daemon method

- [ ] 7.1 Test (Red): in `src-tauri/src/mcp/ctl_dispatch_tests.rs`, `nergal/ctl {command:"session.list"}` with `enabled=false` (MCP off) and agent control on returns `{ok:true}` ("ctl works with the MCP server off"); with agent control off `settings.get` returns `{ok:false, error.reason:"agent_control_disabled"}` and no JSON-RPC `error` ("Reason codes pass through"); `tools/list` still returns the 15 tools ("Tool list is unchanged"); an unresolved caller with peer pid `4242` and exe `zsh` is logged as `external: zsh (pid 4242)` ("External terminal of the same user"); a resolved caller is logged with its session id and name.
- [ ] 7.2 Add `host: Arc<dyn CtlHost>` to `DaemonContext` (tests: `NoopHost`), `ConnIdentity::peer_pid()`, `CallerInfo`, `dispatch_with_caller`, and the `nergal/ctl` arm calling `ctl::execute` in `src-tauri/src/mcp/mod.rs`.
- [ ] 7.3 Implement `ctl::execute` (lookup → validate → decide → confirm through the host with 120 s → run → record → envelope).

## 8. CLI

- [ ] 8.1 Test (Red): `src-tauri/src/ctl/client_tests.rs` — `parse_args(Some(r#"{"key":"panel_glow","value":false}"#), ["value=true"])` → `{"key":"panel_glow","value":true}` ("Pairs merge over --args"); `prompt=fix the build` → string ("Non-JSON pair value is a string"); `--args '{bad'` → usage error ("Invalid --args JSON"); `exit_code` maps ok→0, `invalid_args`→1, usage→2, `app_not_running`→3, `agent_control_disabled`/`confirmation_denied`/`confirmation_timeout`→4; offline `help` envelope has `app_running:false` ("Help without the app"); connect failure yields `app_not_running` ("App not running").
- [ ] 8.2 Add `Commands::Ctl` to `src-tauri/src/main.rs` and implement `src-tauri/src/ctl/client.rs` (shared hint fn extracted from `mcp/shim.rs`, initialize, `nergal/ctl`, timeout, envelope or summary output, exit code).

## 9. App wiring

- [ ] 9.1 Test (Red): `src-tauri/src/lib_ctl_tests.rs` — the names `ctl_respond`, `ctl_frontend_ready`, `agent_control_set` and `agent_activity_list` appear in the `generate_handler!` block (string check on `include_str!("lib.rs")`, same style as the coverage test).
- [ ] 9.2 Manage `Arc<CtlBridge>`, pass `AppCtlHost` into `DaemonContext`, set the config change listener to emit `config:changed`, register the four Tauri commands, and reset the bridge on `main` webview page-load start in `src-tauri/src/lib.rs`.

## 10. Frontend config sync

- [ ] 10.1 Test (Red): `src/lib/configMerge.test.ts` — "A ctl write shows in the UI", "Unsaved edit to another key survives", "Disk wins on the same key"; `changedConfigKeys` returns `{preferred_editor:"code"}` only for "A backend write is not rolled back by Settings Save" and `{}` for "Nothing changed".
- [ ] 10.2 Implement `src/lib/configMerge.ts`; add `configBaselineAtom` to `src/stores/config.ts`.
- [ ] 10.3 In `src/App.tsx`, set atom and baseline from `get_config`, listen to `config:changed` with `mergeConfigChange`, and make the keymap migration save `{ keymap_overrides }` only.
- [ ] 10.4 In `SettingsPanel.tsx` `handleSave`, send `changedConfigKeys(config, baseline)` and skip the call when empty.

## 11. Frontend bridge, handlers and dialog

- [ ] 11.1 Test (Red): `src/lib/ctl/runRequest.test.ts` — a known handler's result is returned as `ok`; a missing handler and a throwing handler return `frontend_error`; `src/lib/ctl/handlers.test.ts` asserts every name in `frontend-commands.json` has a handler and no handler is unnamed; `src/lib/confirm.test.ts` — aborting a queued confirm removes it, aborting the active one resolves `false` and shows the next.
- [ ] 11.2 Test (Red): `src/lib/ctl/themeHandlers.test.ts` — `themeSetPlan("neon-pink", customs)` returns `unknown_theme`; `themeSetPlan("v1-light", [])` returns `{theme_mode:"v1-light"}` ("Set a theme", "Unknown theme"); `themeList` holds every visible built-in and every custom theme.
- [ ] 11.3 Test (Red): `src/stores/worktreeGateActivate.test.ts` — `activateApprovedSession` with kind `create` adds the session to its workspace, marks it fresh and activates it; with kind `resume` it activates without the fresh mark (same results as today's manual approval).
- [ ] 11.4 Add the `signal` option to `src/lib/confirm.ts`.
- [ ] 11.5 Implement `src/lib/ctl/{frontend-commands.json,runRequest.ts,handlers.ts,bridge.ts}` and wire `setupCtlBridge(store)` in `App.tsx`'s listener block; the confirm handler uses `destructive: true`, `enterConfirms: false`, escaped body, labels "Allow"/"Deny".
- [ ] 11.6 Move the activation block of `approveWorktreeRequest` into exported `activateApprovedSession` in `src/stores/worktreeGate.ts`; the manual path calls it.

## 12. Agent activity view, toasts and Settings group

- [ ] 12.1 Test (Red): `src/lib/ctl/activityToast.test.ts` — an `ok` call of a non-read-only command toasts; a read-only command does not ("Read-only call does not toast"); three refused calls from one caller label within 10 s toast once ("Refused calls are rate limited"); a switch change always toasts.
- [ ] 12.2 Implement `src/lib/ctl/activityToast.ts` and `src/stores/agentActivity.ts` (load via `agent_activity_list`, append on `ctl:activity`, toast with a "View" action that opens the view, `ctl:switch-changed` toast "Agent control enabled" / "Free mode enabled" with `by <caller>`).
- [ ] 12.3 Add `agentactivity` to `TabType`, `viewPanelLabel` ("Agent activity"), `PANEL_CATEGORY_MAP` (`tool`) and `SINGLETON_TYPES` in `src/stores/rightPanel.ts`; render `AgentActivityPanel` in `RightPanel.tsx` `ViewPanelContent`.
- [ ] 12.4 Screenshot check: Agent activity view vs spec (rows show time, caller, command, args summary and a result chip; newest first; PulseDots while loading).
- [ ] 12.5 Add the key-less palette action `open-agent-activity` ("Open Agent Activity") to `src/stores/shortcuts.ts`.
- [ ] 12.6 Add the "Agent control" group to `McpSection.tsx`: "Agent control" and "Free mode" switches through `agent_control_set` (optimistic + rollback), "Free mode" disabled while off, a confirm before turning free mode on, an "Open agent activity" button.
- [ ] 12.7 Screenshot check: Settings → MCP Agent control group vs spec ("Free mode is locked while agent control is off").

## 13. Coverage ledger and docs

- [ ] 13.1 Test (Red): `src-tauri/src/ctl/coverage_tests.rs` — every name in the `generate_handler!` block and every shortcut `id` appears exactly once in the ledger; at least 250 Tauri names parsed; every `Covered(name)` exists in `registry()` ("New Tauri command without a ledger entry", "Covered entry points to a real command").
- [ ] 13.2 Implement `src-tauri/src/ctl/coverage.rs` with every Tauri command and shortcut action classified (covered by this change, pending with the sub-issue id, not agent-facing with a reason, or frozen for ClickUp).
- [ ] 13.3 Add the ctl bridge to `docs/architecture.md` Communication patterns (one numbered item: `nergal ctl` → MCP socket `nergal/ctl` → registry → backend executor or `ctl:request`/`ctl_respond`).

## 14. Verification

- [ ] 14.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && rtk proxy cargo fmt --check`
- [ ] 14.2 `npx tsc --noEmit`
- [ ] 14.3 `pnpm test`
- [ ] 14.4 Comment audit on the diff (WHY-only) and the repo path check (no machine paths in added lines).
- [ ] 14.5 Manual walk in the installed app (`pnpm tauri build --bundles deb`, then `dpkg -i`), from a session terminal and from an external terminal:
  - A: with defaults, `nergal ctl settings.get --json` exits 4 with `agent_control_disabled`, and Agent activity shows the refused row.
  - B: `nergal ctl agent-control.set enabled=true` shows the dialog; Enter does not allow; "Allow" turns the Settings switch on without reopening Settings and shows the "Agent control enabled" toast.
  - C: `nergal ctl theme.set id=v1-light` switches the theme live; the toast "View" opens Agent activity with the row first.
  - D: `nergal ctl settings.set key=claude_binary value=/usr/bin/claude` asks; "Deny" exits 4; with free mode on it runs without a dialog.
  - E: from session X, `nergal ctl session.create-worktree prompt="list the TODO-free files" branch_name=ctl-walk --json` opens a new worktree session that starts working on the prompt; the result carries its id.
  - F: with agent control on and agent-spawned worktrees on, an agent's MCP `create_worktree_session` without launch options starts the session with no gate popup; with `permission_preset: bypass` the gate popup appears.
  - G: `nergal ctl session.close session_id=<id>` shows the Undo toast; `session.open` on the closed session resumes it.
  - H: change a setting through ctl while the Settings form holds an unsaved edit in another field; the edit survives and Save does not roll back the ctl change.
