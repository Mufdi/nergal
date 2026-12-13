# Implementation Plan: agent-control-foundation

> Grounded in the worktree branch `mufdidev/fri-678-terminal-capabilities` (base `5c302e31` plus the terminal batch), symbols verified 2026-12-12. Behaviour (not just symbol existence) verified for the load-bearing claims below. Read proposal.md, specs/ and design.md first.

## Verified codebase facts (do not re-assume)

CLI and transport
- `src-tauri/src/main.rs:12-29` — `enum Commands { Hook, RescanAgents, PostSession, Mcp }`; `main.rs:72-159` matches them. A `nergal://` first arg short-circuits to the GUI (`main.rs:62-68`) before clap runs. The new `Ctl` variant goes here.
- `src-tauri/src/mcp/shim.rs:21-24` — `shim::run()` builds its own tokio runtime and `block_on`s; `shim.rs:27-41` resolves the hint from `NERGAL_SESSION_ID`, then `CLAUDE_CODE_SESSION_ID`, then `platform_proc::ancestor_env`. The ctl client reuses this hint logic (extract it into a shared fn).
- `src-tauri/src/mcp/shim.rs:46-48` — the shim connects with `crate::platform::PlatformStream::connect(&super::socket_path())`; failure means "daemon unreachable". Reuse for `app_not_running`.
- `src-tauri/src/mcp/transport.rs` — `read_frame`/`write_frame`, 4-byte LE length + JSON, 16 MiB cap. Reuse unchanged.
- `src-tauri/src/mcp/mod.rs:57` — `socket_path()` resolves through `platform::mcp_socket_path()`.

Daemon
- `src-tauri/src/mcp/mod.rs:85-94` — `DaemonContext { db, agents, delivery: Arc<dyn SessionDelivery>, worktree_gate }`, `Clone`. Built once at `lib.rs:950-957`. Tests build it in `mcp/mod.rs:901-910` with `NoopDelivery`.
- `src-tauri/src/mcp/mod.rs:421-699` — `dispatch(ctx, identity: Option<&str>, enabled, req)` matches `initialize`, `tools/list`, `tools/call`; any other method returns `METHOD_NOT_FOUND` (`:692-697`). `tools/call` is refused with `MCP_DISABLED` when `!enabled` (`:430-440`). `nergal/ctl` is a new arm placed before the catch-all and NOT behind `enabled`.
- `src-tauri/src/mcp/mod.rs:709-737` — `serve` drops peers whose `PeerIdentity::matches_current_process()` is false (`:717`, defined `platform/mod.rs:578`), and caps connections at 32.
- `src-tauri/src/mcp/mod.rs:742-808` — `ConnIdentity` keeps `peer_pid` (private field) and resolves a session via `agents.resolve_caller(hint, &ancestors_of(pid, 16))` on Linux (`:777-791`), via the hint elsewhere (`:793-801`). `dispatch` only receives the resolved `Option<String>`; the ctl arm also needs the peer pid for the external label, so `handle_connection` (`:810-862`) must pass a `CallerInfo { session: Option<String>, peer_pid: Option<u32> }`.
- `src-tauri/src/mcp/mod.rs:841-849` — the hint latches on the first `initialize` carrying `_nergal_session_hint`. The ctl client sends `initialize` first.
- `src-tauri/src/mcp/mod.rs:853` — `Config::load().mcp_server_enabled` is read per frame.
- `src-tauri/src/agents/state.rs:663-681` — `resolve_caller` returns the live session whose PTY shell is the nearest ancestor; a mismatching hint makes the caller unidentified.
- `src-tauri/src/platform_proc.rs:656` (Linux) / `:662` (other) — `exe_file_name_of(pid) -> Option<String>`; the non-Linux stub exists, so the external label is cross-platform safe.

Config
- `src-tauri/src/config.rs:118-260` — `Config` is `#[serde(default)]`; nested sections such as `cross_session: CrossSessionConfig` (`:213`) and `agent_spawned_worktrees: AgentWorktreesConfig` (`:220`) have their own `Default`. `agent_control: AgentControlConfig` follows the same shape.
- `src-tauri/src/config.rs:496` `load()`, `:534` `load_read_only()` (never writes a `.corrupt` backup), `:557-565` `save()` = `create_dir_all` + `serde_json::to_string_pretty` + `atomic_write::write_atomic`. The notifier call goes after `write_atomic` succeeds.
- `src-tauri/src/commands/config_misc.rs:21-28` — `BACKEND_OWNED_CONFIG_KEYS`; `:35-39` `save_config` merges via `merge_config_over` (`:44-59`), which skips those keys. Add `"agent_control"`.
- `src-tauri/src/commands/config_misc.rs:109-121` — `set_notification_level` writes the raw text with `write_atomic` and does NOT call `Config::save`; it needs its own notifier call.
- Setters with side effects: `mcp::mcp_set_enabled(enabled)` `mcp/mod.rs:71-81` (plain fn: save + register/deregister); `messaging::cross_session_set_enabled(enabled)` `mcp/messaging.rs:980-984`; `worktree_sessions::agent_worktrees_set_enabled(enabled)` `mcp/worktree_sessions.rs:1198-1202`; `scratchpad::commands::scratchpad_set_path(new_path, state, app)` `scratchpad/commands.rs:74-91` (needs `ScratchpadState` + `AppHandle`).
- Every in-app config writer goes through `Config::save` (`mcp/mod.rs:74`, `mcp/messaging.rs:983`, `mcp/worktree_sessions.rs:1201`, `mcp/summary/mod.rs:202` and `:217`, `scratchpad/commands.rs:86`, `config_misc.rs:36-38`) except `set_notification_level`.

Worktree gate
- `src-tauri/src/mcp/worktree_sessions.rs:74-95` — `PendingWorktreeRequest` breaks out `permission_preset: Option<String>`, `startup_command: Option<String>` (already trimmed, blank → `None`, `:339-343`) and `allow_skip_in_cycle: bool`.
- `src-tauri/src/mcp/worktree_sessions.rs:282-373` — `create_worktree_session` validates, inserts pending (`:368`), emits `worktree:request` (`:370-371`) and returns `{"status":"pending","pending_request_id"}`. `request_session_resume` `:383-475` is the same shape.
- `src-tauri/src/mcp/worktree_sessions.rs:749-916` — `approve_worktree_request` takes `tauri::State` for gate, db, agents, plan watcher and `PtyManager`, claims the request with `take_pending` (`:766`), re-checks `agent_spawned_worktrees.enabled` (`:775-797`), builds via `build_worktree_session` (`:821-838`) or `resume_with_delivery` (`:839-850`), queues the prompt with `crate::pty::queue_session_prompt(pty, ...)` (`:855`), and resolves + `notify_outcome` on every path.
- `src-tauri/src/mcp/worktree_sessions.rs:922` — `build_worktree_session(req, edited_*, db, agents, plan_watcher) -> Result<(Session, String), String>` takes plain references; reusable without Tauri state.
- `src-tauri/src/pty.rs:2637-2651` — `queue_session_prompt` is a Tauri command taking `State<PtyManager>`; it only inserts into `PtyManager.pending_prompts` (`pty.rs:158`). An inner fn taking `&PtyManager` is needed for the daemon path.
- `src/stores/worktreeGate.ts:64-110` — after `approve_worktree_request` returns, the FRONTEND adds a created session to `workspacesAtom`, marks it fresh, expands its workspace and sets `activeSessionIdAtom`. Without that the session never spawns.
- `src/components/terminal/terminalService.ts:496-529` — `showInPane` calls `start_claude_session` with `resume: mode === "new" ? null : mode`; the PTY starts only when a pane shows the session.

Frontend
- `src/App.tsx:139-171` — `get_config` once at mount into `configAtom`; the keymap migration then saves the WHOLE config (`:155`). `App.tsx:198-205` applies the theme from `themeMode`/`customThemes` and syncs the palette to agents, so updating `configAtom.theme_mode` is enough to apply a theme.
- `src/App.tsx:207-220` — listener setup block (`setupHookListeners`, cross-session, deep links); the ctl bridge and `config:changed` listeners join it.
- `src/stores/config.ts:12-37` — `configAtom` default; no baseline atom exists.
- `src/components/settings/SettingsPanel.tsx:3346-3352` — form fields write `configAtom` directly (unsaved draft); `:3358-3359` `handleSave` sends `{ config }` whole.
- Other `save_config` callers already send one key: `stores/readingMode.ts:16`, `stores/linear.ts:279`, `:305`, `:362`.
- `src/components/settings/McpSection.tsx:10-120` — switches call dedicated commands with an optimistic `setConfig` and rollback; the Agent control group follows this pattern. The section renders at `SettingsPanel.tsx:3622`.
- `src/lib/confirm.ts:60-80` — `confirm(opts)` queues dialogs; `resolveConfirm` only resolves the active one; there is no cancel. `enterConfirms: false` already exists (`:24`).
- `src/stores/toast.ts:18-60` — `toastsAtom` write with optional `action: {label, onClick}`.
- `src/stores/rightPanel.ts:11` `TabType` union; `:17-34` `viewPanelLabel`; `:35-51` `PANEL_CATEGORY_MAP`; `:69` `SINGLETON_TYPES`. `src/components/layout/RightPanel.tsx:427-450` `ViewPanelContent` switch renders `crosssession` at `:445`.
- `src/stores/shortcuts.ts:672-683` — `open-crosssession` opens a view via `togglePanel(view, label)`; `:943` shows a key-less palette action (`keys: ""`).
- `src/stores/sessionTabs.ts:106` — `softCloseSessionAction(sessionId)` returns early when the session has no tab (`:109`), shows the Undo toast and finalizes after a TTL.
- `src/stores/sessionPlacement.ts:24-45` — `addAndPlaceSessionAction({session, placement, capacity})` adds the session, then focuses it or opens a side pane (falls back to focused with a toast when there is no room).
- `src/lib/themes.ts:95` `THEMES`, `:365` `normalizeThemeId` (unknown → default), `VISIBLE_THEMES` right below.

DB
- `src-tauri/src/db/mod.rs:258-308` — `migrate()` applies `include_str!` migrations in order; the last is `036_cross_session_thread_summary.sql` (`:308`). Next file: `src-tauri/migrations/037_agent_activity.sql`, registered at the end of that list.

Tests and tooling
- Rust tests sit in sibling files wired with `#[cfg(test)] #[path = "x_tests.rs"] mod x_tests;` (for example `mcp/mod.rs:875-893`).
- `package.json` `"test": "vitest run"`; vitest runs in node without jsdom, so frontend logic goes into pure helpers.
- `src-tauri/src/lib.rs:518` opens `tauri::generate_handler![`; 277 entries today (counted from the block). `src/stores/shortcuts.ts` holds 78 `id: "..."` actions.

## Execution order

1. Migration + DB accessors (`037_agent_activity.sql`, `db/agent_activity.rs`).
2. Config: `AgentControlConfig`, notifier, backend-owned key, notification-level notifier.
3. `ctl` core (pure): `ctl/schema.rs` (validator), `ctl/registry.rs`, `ctl/redact.rs`, `ctl/authorize.rs`.
4. `ctl/host.rs` (`CtlHost` trait + `FakeHost`), `ctl/bridge.rs` (`CtlBridge`), `ctl/activity.rs`.
5. Worktree refactor: `approve_worktree_core`, `queue_session_prompt_inner`, auto-approval hook in the two MCP tools.
6. Backend executors: `ctl/commands/{agent_control,settings,workspace,session}.rs`.
7. Daemon: `nergal/ctl` arm, `CallerInfo`, `DaemonContext.host`.
8. CLI: `Commands::Ctl`, `ctl/client.rs` (args parsing, envelope, exit codes, help offline).
9. `lib.rs` wiring: manage `CtlBridge`, set the config notifier, new Tauri commands (`ctl_respond`, `ctl_frontend_ready`, `agent_control_set`, `agent_activity_list`), page-load reset.
10. Frontend pure helpers + tests: `lib/configMerge.ts`, `lib/ctl/runRequest.ts`, `lib/ctl/activityToast.ts`, the `confirm()` abort option.
11. Frontend wiring: `stores/config.ts` baseline, `App.tsx` listeners, `SettingsPanel.tsx` changed-keys save, `lib/confirm.ts` abort, `lib/ctl/handlers.ts`, `stores/worktreeGate.ts` `activateApprovedSession`, `stores/agentActivity.ts`, the view component, `rightPanel.ts`/`RightPanel.tsx`, `McpSection.tsx` group, palette entry.
12. Coverage ledger (`ctl/coverage.rs` + test).
13. Docs: `docs/architecture.md` Communication patterns gains the ctl bridge line.

## Plan

### 1. Activity table

- `src-tauri/migrations/037_agent_activity.sql`: `CREATE TABLE IF NOT EXISTS agent_activity (id INTEGER PRIMARY KEY AUTOINCREMENT, ts_ms INTEGER NOT NULL, transport TEXT NOT NULL, caller_kind TEXT NOT NULL, caller_session_id TEXT, caller_label TEXT NOT NULL, command TEXT NOT NULL, args_summary TEXT NOT NULL, destructive INTEGER NOT NULL, confirmation TEXT NOT NULL, outcome TEXT NOT NULL, error_reason TEXT, duration_ms INTEGER NOT NULL); CREATE INDEX IF NOT EXISTS idx_agent_activity_ts ON agent_activity(ts_ms);`. No FK to sessions (external callers have none; history must survive session deletion).
- `src-tauri/src/db/agent_activity.rs`: `insert_agent_activity(&ActivityEntry) -> Result<i64>` that inserts then `DELETE FROM agent_activity WHERE id <= (SELECT MAX(id) FROM agent_activity) - 5000`; `list_agent_activity(limit, before_id) -> Result<Vec<ActivityEntry>>` ordered `id DESC`. Register the module in `db/mod.rs` like `db/session_layout.rs`.

### 2. Config

- `config.rs`: `pub struct AgentControlConfig { pub enabled: bool, pub free_mode: bool }` with `#[serde(default)]` and `Default` = both false; field `pub agent_control: AgentControlConfig` with a doc comment saying it is backend-owned.
- `config.rs`: `static CONFIG_LISTENER: OnceLock<Box<dyn Fn(&Config) + Send + Sync>>`, `pub fn set_change_listener(f)`, private `notify_change(&Config)`. `save()` calls `notify_change(self)` after `write_atomic` returns `Ok`.
- `commands/config_misc.rs`: add `"agent_control"` to `BACKEND_OWNED_CONFIG_KEYS`; after the raw write in `set_notification_level`, call `crate::config::notify_change(&Config::load_read_only())` (make `notify_change` `pub(crate)`).
- New Tauri command `agent_control_set(enabled: Option<bool>, free_mode: Option<bool>)` in `commands/config_misc.rs`: loads, applies, rejects `free_mode: true` while `enabled` ends false (`invalid_state`), saves. UI-only; it does not log as an agent action.

### 3. Pure ctl core (`src-tauri/src/ctl/`)

- `mod.rs`: `pub mod` list; `CtlError { reason: &'static str, message: String, hint: Option<String> }` with constructors per reason (`unknown_command`, `invalid_args`, `agent_control_disabled`, `confirmation_denied`, `confirmation_timeout`, `invalid_state`, `not_settable`, `unknown_setting`, `unknown_theme`, `unknown_session`, `not_open`, `invalid_workspace`, `failed`, `frontend_unavailable`, `frontend_timeout`, `frontend_error`, `internal`). Exit-code mapping lives in the client.
- `schema.rs`: `validate(schema: &Value, args: &Value) -> Result<(), String>` for the subset in design D1. Unit tests per keyword.
- `registry.rs`: `pub enum Executor { Backend, Frontend }`, `pub enum DestructiveRule { Always, Never, Depends { when: &'static str, predicate: fn(&Value) -> bool } }`, `pub struct CommandSpec { name, summary, args_schema: fn() -> Value, destructive, read_only, executor, timeout_secs: u64, public: bool }`, `pub fn registry() -> &'static [CommandSpec]`, `pub fn find(name)`, `pub fn help_json(status: Option<AgentControlConfig>, app_running: bool) -> Value`. `public: false` hides internal frontend commands (`session.activate-new`) from help. Predicates: `settings_set_is_destructive`, `create_worktree_is_destructive`, `agent_control_set_is_destructive` (any key set to `true`).
- `redact.rs`: `args_summary(&Value) -> String` (secret-like keys → `"***"` except `settings.set`'s `key` argument, strings > 80 chars cut + `…`, total ≤ 400 chars cut + `…`).
- `authorize.rs`: pure `decide(spec, args, cfg: AgentControlConfig) -> Decision { Refuse(CtlError) | Run { confirm: bool, confirmation_if_run: Confirmation } }` implementing the state diagram; switch-enabling = `agent-control.set` with any `true`. Exhaustive unit tests over the 3 switch states × destructive kinds.

### 4. Host, bridge, activity

- `ctl/host.rs`: `#[async_trait] pub trait CtlHost: Send + Sync { async fn frontend_call(&self, command: &str, args: Value, timeout: Duration) -> Result<Value, CtlError>; async fn confirm(&self, prompt: ConfirmPrompt, timeout: Duration) -> ConfirmOutcome; fn emit(&self, event: &str, payload: Value); fn approve_worktree(&self, request_id: &str) -> Result<Session, String>; fn build_worktree_now(&self, req: PendingWorktreeRequest) -> Result<Session, String>; fn scratchpad_set_path(&self, path: String) -> Result<String, String>; }`. `NoopHost` for headless tests (every call returns `frontend_unavailable`), `FakeHost` (records calls, scripted answers) under `#[cfg(test)]`.
- `ctl/bridge.rs`: `CtlBridge { next_id: AtomicU64, pending: Mutex<HashMap<u64, oneshot::Sender<FrontendReply>>>, ready_boot: Mutex<Option<String>> }`, `call(app, command, args, timeout)`, `respond(id, reply)`, `set_ready(boot_id)`, `reset()`. `AppCtlHost { app: AppHandle, bridge: Arc<CtlBridge> }` implements `CtlHost` by `app.try_state::<...>()` like `AppBridge::wake_idle` (`mcp/delivery.rs:118-130`).
- Confirmation uses the same pending map with a distinct event `ctl:confirm {id, caller_label, command, args_pretty, why}`; on timeout emit `ctl:confirm-cancel {id}`.
- `ctl/activity.rs`: `record(ctx, entry)` → `db.insert_agent_activity` under `ctx.with_db`, then `host.emit("ctl:activity", entry_json)`. A DB error is logged with `tracing::warn!` and never fails the command.

### 5. Worktree refactor and auto-approval

- `pty.rs`: extract `pub fn queue_session_prompt_inner(pty: &PtyManager, session_id: String, prompt: String) -> Result<(), String>`; the Tauri command wraps it.
- `mcp/worktree_sessions.rs`: extract `pub fn approve_worktree_core(deps: ApproveDeps<'_>, request_id, edits: ApproveEdits, require_feature_flag: bool) -> Result<Session, String>` holding today's body (`:766-915`). `ApproveDeps { gate, db, agents, plan_watcher, pty, delivery: &dyn SessionDelivery }`. `approve_worktree_request` becomes a wrapper that builds deps from `tauri::State` and passes `require_feature_flag: true` (keeps the `:775` re-check). The auto path passes `true` as well (the MCP tool is still gated by that flag); the ctl path does not use the gate.
- `escalation_inputs(&PendingWorktreeRequest) -> bool` (`permission_preset == Some("bypass")`, `startup_command.is_some()`, `allow_skip_in_cycle`).
- In `create_worktree_session` and `request_session_resume`, after `insert_pending`: read `Config::load_read_only().agent_control`; `auto = enabled && (free_mode || !escalation_inputs(&req))`; when `auto`, skip the `worktree:request` emit and call `ctx.host.spawn_auto_approve(id)`; return `auto_approve: auto`. `AppCtlHost::spawn_auto_approve` runs on `tauri::async_runtime::spawn_blocking`: `approve_worktree_core`, then `frontend_call("session.activate-new", {session, kind})`, then records the activity entry `worktree.auto-approve` with the requester as caller. On error the core already resolves `failed` + `notify_outcome`; record outcome `error`.
- The ctl path (`session.create-worktree`) builds a `PendingWorktreeRequest` in memory (never inserted), calls `build_worktree_session`, then `queue_session_prompt_inner`, then `frontend_call("session.activate-new", {session, kind: "create", placement})`. On a frontend failure after the build, the session stays (it exists in DB and shows on next load); the error names the session id.

### 6. Backend executors (`src-tauri/src/ctl/commands/`)

- `agent_control.rs`: `status`, `set` (writes through the same core as `agent_control_set`, emits the dedicated toast event `ctl:switch-changed {caller_label, enabled, free_mode}`).
- `settings.rs`: `flatten_settable(&Config) -> Vec<SettingInfo>` (dot paths over the serialized config; maps and arrays are leaves); `get(key)`; `set(key, value)`: redirect table first (`agent_control.*`, `theme_mode`, `custom_themes`, `keymap_overrides`), then unknown check, then validate by setting the dot path in `serde_json::to_value(Config::load())` and `serde_json::from_value::<Config>`, then the side-effect table (`mcp_server_enabled` → `mcp::mcp_set_enabled`, `cross_session.enabled` → `messaging::cross_session_set_enabled`, `agent_spawned_worktrees.enabled` → `worktree_sessions::agent_worktrees_set_enabled`, `notification_level` → `config_misc::set_notification_level`, `scratchpad_path` → `host.scratchpad_set_path`), else `merged.save()`.
- `workspace.rs`: `list` from `db.get_workspaces` (already used by the `get_workspaces` Tauri command; reuse its DB call).
- `session.rs`: `list` (DB sessions + `agents.is_live`; `is_open` from a frontend read `session.tabs` internal call, or from `session_tabs` persisted layout — use the frontend call, it is the source of truth), `create_worktree` (section 5), `open`/`close` delegate to the frontend handlers.

### 7. Daemon arm

- `mcp/mod.rs`: `DaemonContext.host: Arc<dyn CtlHost>`; tests use `NoopHost`. `handle_connection` builds `CallerInfo { session, peer_pid }` (add `pub(crate) fn peer_pid(&self)` on `ConnIdentity`). `dispatch` gains a `caller_pid: Option<u32>` parameter or takes `&CallerInfo`; existing arms keep using `identity`. New arm `"nergal/ctl" => ok(id, ctl::execute(ctx, &caller, &req.params).await)`. `ctl::execute` = lookup → validate → `authorize::decide` → confirm via host → run executor (backend fn or `host.frontend_call`) → `activity::record` → envelope.

### 8. CLI client

- `main.rs`: `Ctl { command: String, #[arg(long)] args: Option<String>, #[arg(long)] json: bool, #[arg(long, default_value_t = 180)] timeout: u64, #[arg(trailing_var_arg = true)] pairs: Vec<String> }` → `std::process::exit(nergal::ctl::client::run(...))`.
- `ctl/client.rs`: `parse_args(args_json: Option<&str>, pairs: &[String]) -> Result<Value, UsageError>` (pure, unit-tested); `help` handled locally (`registry::help_json`), probing the socket only for `app_running` and `agent-control.status`; other commands connect, send `initialize` with the shared hint fn, send `nergal/ctl`, await with the timeout, print the envelope (`--json`) or a summary line, return the exit code from `exit_code(&Envelope)` (pure, unit-tested).

### 9. lib.rs wiring

- `.manage(Arc<CtlBridge>)` next to `worktree_gate` (`lib.rs:506`); pass `AppCtlHost` into `DaemonContext` at `lib.rs:950-957`.
- In `setup`, `crate::config::set_change_listener(...)` with a cloned `AppHandle` emitting `config:changed` with the config JSON.
- Register `ctl_respond`, `ctl_frontend_ready`, `agent_control_set`, `agent_activity_list` in `generate_handler!` (`lib.rs:518`).
- Reset the bridge on page load: add `.on_page_load(...)` to the builder (none exists today; `on_window_event` is at `lib.rs:441`) calling `bridge.reset()` on `PageLoadEvent::Started`.

### 10–11. Frontend

- `src/lib/configMerge.ts`: `mergeConfigChange(current, baseline, disk)`, `changedConfigKeys(current, baseline)` (deep-equal per top-level key). Tests in `configMerge.test.ts`.
- `src/stores/config.ts`: `configBaselineAtom`. `App.tsx`: set both atoms from `get_config`; listen `config:changed` → `mergeConfigChange`; keymap migration saves `{ keymap_overrides: cleaned }`.
- `SettingsPanel.tsx:3358`: `handleSave` sends `changedConfigKeys(config, baseline)`; skip the call when empty; on success update the baseline for those keys (the `config:changed` echo also does).
- `src/lib/confirm.ts`: `ConfirmOptions.signal?: AbortSignal`; abort removes a queued entry or resolves the active one with `false`. Test in `confirm.test.ts`.
- `src/lib/ctl/frontend-commands.json`: `["theme.list","theme.set","session.open","session.close","session.tabs","session.activate-new"]`.
- `src/lib/ctl/runRequest.ts`: `runCtlRequest(handlers, req) -> Promise<Reply>` (missing handler → `frontend_error`, thrown error → `frontend_error` with message). Test with fake handlers.
- `src/lib/ctl/handlers.ts`: handlers using `appStore`: `theme.list` (`VISIBLE_THEMES` + `configAtom.custom_themes`), `theme.set` (validate, `save_config {theme_mode}`), `session.open` (find session in `workspacesAtom`; if not live and not fresh, activation resumes in continue mode, matching the sidebar click path), `session.close` (`softCloseSessionAction`, `not_open` when no tab), `session.tabs` (`sessionTabIdsAtom`), `session.activate-new` (`activateApprovedSession`).
- `src/lib/ctl/bridge.ts`: listens `ctl:request`, `ctl:confirm`, `ctl:confirm-cancel`; calls `ctl_frontend_ready` with a `crypto.randomUUID()` boot id after listeners attach.
- `src/stores/worktreeGate.ts`: move the activation block (`:81-100`) into exported `activateApprovedSession(store, session, kind, placement)` using `addAndPlaceSessionAction` for creates; `approveWorktreeRequest` calls it.
- `src/stores/agentActivity.ts`: `agentActivityAtom`, `loadAgentActivity`, listener for `ctl:activity` and `ctl:switch-changed`; toast decision in pure `src/lib/ctl/activityToast.ts` (`shouldToast(entry, lastRefusedToastAt, now)`), tested.
- `src/components/agentactivity/AgentActivityPanel.tsx`: list rows (time, caller, command, args summary, result chip), PulseDots while loading (`docs/patterns.md` §14). Add `"agentactivity"` to `TabType`, `viewPanelLabel` ("Agent activity"), `PANEL_CATEGORY_MAP` (`tool`), `SINGLETON_TYPES`; render in `ViewPanelContent`.
- `stores/shortcuts.ts`: `{ id: "open-agent-activity", label: "Open Agent Activity", keys: "", category: "panel", keywords: [...], handler: () => togglePanel("agentactivity", "Agent activity") }`.
- `McpSection.tsx`: "Agent control" group under the existing switches: two `Switch`es calling `agent_control_set`, free mode disabled while off, confirm before free mode on, button "Open agent activity".

### 12. Coverage ledger

- `src-tauri/src/ctl/coverage.rs`: `pub enum Coverage { Covered(&'static str), Pending(&'static str), NotAgentFacing(&'static str), Frozen }`, `pub const TAURI_COMMANDS: &[(&str, Coverage)]`, `pub const SHORTCUT_ACTIONS: &[(&str, Coverage)]`. Pending ids use the sub-issue Linear ids from the split (placeholders `FRI-679-2/3/4` until they exist; replace when the issues are created).
- `coverage_tests.rs`: `include_str!("../lib.rs")`, cut the `generate_handler![ ... ])` block, regex `([a-z_0-9]+),` on the last path segment; `include_str!("../../../src/stores/shortcuts.ts")`, regex `id: "([a-z0-9-]+)"`. Assert set equality and uniqueness, and that each `Covered(name)` is in `registry()`.

## Per-phase risk

- Phase 2 (notifier in `Config::save`): [a test calls `save()` and a stale listener from another test fires] → the listener is a process-global `OnceLock` set only in `lib.rs::run`; tests never set it.
- Phase 3 (validator subset): [a schema uses a keyword the validator ignores] → a registry test walks every schema and fails on unknown keywords.
- Phase 5 (approve refactor): [manual approval regresses] → move the body verbatim; run the existing `worktree_sessions_*_tests.rs` unchanged before adding the auto path.
- Phase 5 (auto-approve in a blocking task): [`approve_worktree_core` runs `git worktree add` on a tokio worker] → `spawn_blocking`, as `run_blocking_tool` does (`mcp/mod.rs:176-191`).
- Phase 7 (dispatch signature): [many test call sites of `dispatch`] → add `dispatch_with_caller` and keep `dispatch` as a wrapper with `peer_pid: None`.
- Phase 8 (CLI blocking on a dialog): [the agent's tool call times out first] → the CLI default timeout (180 s) exceeds the dialog timeout (120 s); `help` documents `--timeout`.
- Phase 9 (page load reset): [`on_page_load` fires for iframes in the browser panel] → reset only for the `main` webview label.
- Phase 11 (changed-keys save): [a Settings field edits a nested object partially] → `changedConfigKeys` compares top-level keys and sends the whole top-level value, matching `merge_config_over`'s top-level overlay.
- Phase 12 (regex over `lib.rs`): [formatting change breaks parsing] → the test asserts it parsed at least 250 names, so a silent empty parse fails.

## Verification

- `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && rtk proxy cargo fmt --check`
- `npx tsc --noEmit`
- `pnpm test`
- Manual walk in the installed app (`pnpm tauri build --bundles deb` + `dpkg -i`): rows in tasks.md group "Verification".
