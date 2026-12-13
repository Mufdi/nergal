## Verified codebase facts (do not re-assume)

Grounded in the branch of FRI-687 on 2026-12-13, re-anchored on its review-fix commit (41a93d28) and on the designs of FRI-688 (a66d534f) and FRI-689 (06d43f3d). Every `ctl/` fact is marked "(re-verify after merge)": line numbers move, symbols are expected to stay.

Foundation (re-verify after merge):

- `src-tauri/src/ctl/registry.rs:22` `enum Precheck` (one variant, `CreateWorktree`); `:26` `struct CommandSpec { name, summary, args_schema: fn() -> Value, destructive, read_only, executor, timeout_secs, public, precheck }`; `:230` `static REGISTRY: [CommandSpec; 16]` built with `const fn spec(...)`. `DestructiveRule::{Always, Never, Depends{when, predicate}}` at `:12`. FRI-689 turns this into a `LazyLock<Vec<CommandSpec>>` over slices.
- `ctl/mod.rs:204` `run_call`: schema validate, `authorize::decide`, precheck, dialog, `dispatch`. `:294` `redact::confirm_args` (`redact.rs:169`) builds the dialog text, cutting free text at 200 characters (`CONFIRM_FREE_TEXT`) and bodies at 1500 (`CONFIRM_BODY`), without masking secrets; `ConfirmPrompt {caller_label, command, args_pretty, why}` is in `ctl/host.rs`. `:314` `why_text` returns a generic sentence for `Always`. `:323` `dispatch` is a `match spec.name` with a frontend fallback arm.
- `ctl/redact.rs:9` `looks_secret` (segments `key`, `token`, `secret`, `password`); `:45` `args_summary` masks them in the log, and keeps the `key` argument of `settings.get`/`settings.set`.
- `ctl/commands/settable.rs:2` `SettableKind` (`Bool, String, Int, Enum, StringOrNull, StringList`), `:45` `SettableKey { path, kind, destructive, route }`, `:69` `SETTABLE`, `:107` `NOT_SETTABLE` (pairs of key and reason). `ctl/commands/settings.rs:50` `refuse_unlisted`, `:78` `set` (plain route writes through `ConfigHandle::update` on a JSON tree).
- `ctl/coverage.rs:9` `TAURI_COMMANDS`, `:417` `SHORTCUT_ACTIONS`; `Coverage::{Covered(&str), Pending(&str), NotAgentFacing(&str), Frozen}`. 94 Tauri rows say `Pending("FRI-690")` (including `search`, which FRI-689 takes); 10 shortcut rows do too (`toggle-ports`, `open-browser`, `open-obsidian-finder`, `open-linear`, `toggle-scratchpad`, `obsidian-quick-capture`, `obsidian-vault-search`, `open-settings`, `provider-status-claude`, `provider-status-openai`); FRI-688 moves the shortcut rows to `Covered("ui.action")` and re-tags the nine `cross_session_*` rows to FRI-690.
- `ctl/host.rs` `trait CtlHost` (`frontend_call`, `confirm`, `emit`, `record_activity`, ...) is shared by every sibling; this change does not extend it.
- `config.rs:122` `Config` (all leaves listed in design D8); `:264` `agent_control`; `ConfigHandle::update` emits `config:changed`. `commands/config_misc.rs:21` `BACKEND_OWNED_CONFIG_KEYS` (`agent_control, summary, cross_session, agent_spawned_worktrees, clickup_poll_interval_secs, linear_poll_interval_secs, linear_active_window_days`); `save_config` merges the frontend payload and drops those keys.
- Execution (re-verify after merge): FRI-688 spawns executors and never cancels them, answers `still_running` and `confirmation_expired`, and takes a per-command allowance; FRI-689 adds `blocking::run_read(Pool::Local | Pool::Network, f)` and `run_effect`, `PrecheckOutcome {force_destructive, details, pin}` with `target_changed`, `ctl:domain-changed {domain, session_id?, workspace_id?}` mapped by `src/lib/ctl/domainRefresh.ts`, and `ctl/confine.rs` (`resolve_confined(_with)`, `protected_roots(_from)`, `deny_protected`, `deny_home_dotfile`). `mcp/mod.rs:1008-1020` keeps awaiting after a cancel.
- Seams: `LinearClient` is a concrete struct with a constant `ENDPOINT`; `linear/closure.rs` and `writeback::verify_comment_landed` take `&LinearClient`. `platform_proc::PortOwner` has no start time; `platform_proc::start_time_of(pid)` exists. The schema validator reads one string `type` only (no nullable, no `maxLength`).
- Linear keys: `auth::store_key`/`clear_key` is the legacy single key (the poller uses it only with no active org, `active_key_for_cycle`); per-workspace keys use `store_key_for`. `sanitize_comment_text` inserts U+200B after `@word`. `linear_vault_write_body(workspace_id, project_dir, id, body, expected_hash)`; `VaultIssueView` has `project_dir` and `hash`.
- Scratchpad: `src/components/scratchpad/ScratchpadEditor.tsx:92` builds the CodeMirror view once from the initial text and autosaves after `AUTOSAVE_DEBOUNCE_MS` (300 ms); `src/stores/scratchpad.ts:296` only updates an atom on `scratchpad:tab-changed`, so an open editor never shows a disk change and overwrites it. `scratchpad_cleanup_tmps` (`scratchpad/mod.rs:376-391`) deletes `.scratch-*.md.tmp` files and runs at startup (`lib.rs:420`). `MAX_NOTE_BYTES` (1 MiB) hides larger notes. Other filesystem seams: `updater.rs:433-446` log path, `setup.rs:248-252` (`run_at` private), `updater.rs:262-270` downloads dir, `obsidian/config.rs:208-219` global override. Other listeners: `crossmsg:human-seen` (`stores/crossSession.ts:287`); Linear bind state is set by the frontend after `invoke` (`stores/linear.ts:766`).
- Obsidian: `ObsidianConfig` fields `vault_root, vault_name, session_log_path, quick_capture_path, moc_path, templates_path, backlinks_enabled, render_wikilinks, search_subdir, default_pinned_note_paths`; background writers append to `session_log_path` and `moc_path`; `normalize_file_channels` only expands `~`.
- `src/stores/terminalFindShortcut.test.ts:63` asserts `validateCombo` returns `toEqual({ ok: true })`.
- Frontend: `src/lib/ctl/handlers.ts` `ctlHandlers` map and `frontend-commands.json` (a Rust test keeps both equal to the registry's frontend rows); `runRequest.ts` `PASSTHROUGH_REASONS` (`not_open`, `unknown_theme`, `unknown_session`); `themeHandlers.ts`; `handlers.ts` saves with `invoke("save_config", {config: partial})`.

Domain code to extract cores from:

- Linear: `linear/mod.rs:106` `linear_set_key` (keyring via `spawn_blocking`, `bump_generation_and_wipe`, `restart`), `:127` `linear_clear_key`, `:146` `linear_validate_key`, `:160` `linear_sync_status`, `:167` `linear_sync_now`, `:180` `linear_select_teams`, `:205` `linear_list_workspaces`, `:216` `linear_add_workspace`, `:276` `linear_remove_workspace`, `:309` `linear_set_active_workspace`, `:354`-`:412` vault list/read/path/write, `:433` `linear_read_issues`, `:450` `linear_read_teams`, `:463`-`:505` bind/unbind/pin/unpin, `:537` compose, `:549` send-as-prompt (`pty::paste_and_submit_settled`), `:564` reinject, `:590` spawn worktree with issue, `:740` `linear_issue_detail`, `:1076` states, `:1091` `linear_set_issue_state` (validates team state, records a provisional registry entry before the API call, clears it on failure), `:1148` duplicate, `:1213` assignee (`None` unassigns), `:1262` cycles, `:1274` set cycle, `:1324`-`:1347` closed-out markers, `:1357` projects. `linear/closure.rs:222` `linear_request_comment_token` (blank refused, 10 000 cap, sanitized), `:247` `linear_request_closure_token` (validates state for team), `:294` `linear_execute_gated_write` (take token, state, comment, local close-out), `:452` `linear_verify_comment_landed`; `GatedTokenStore::issue` and `take` are private to the module. `linear/mirror.rs` has no lookup by identifier: `read_issues` returns `IssueView` rows with `identifier` (`:595`).
- Obsidian: `commands/obsidian.rs:9` get config, `:25` save config, `:50` enabled, `:66` open URI (human only), `:76` build URI, `:114` pre-bootstrap, `:194` `obsidian_create_project_note` (takes an arbitrary `target_path`, expands `~`), `:295` watch templates, `:316` quick capture (`QuickCaptureWriter::append`), `:383`/`:407` pin/unpin (`is_within_vault`), `:426`/`:437` pin lists, `:449` `resolve_vault_root_opt`, `:530` `read_note_guarded` (containment only, any extension), `:543` resolve note. `commands/config_misc.rs:127` `get_context_injection_tier`. `pty.rs:2609` `reinject_pinned_note`. `obsidian/pinned_notes.rs:13` `is_within_vault`.
- Scratchpad: `scratchpad/commands.rs:63`-`:192` (path, default path, set path, tabs, read, write, create, close, cleanup (not exposed), restore, geometry, reveal). `scratchpad_set_path` already has a `_with(handle, state, app, path)` core.
- Summaries: `mcp/summary/mod.rs:175`-`:233` (get, set, project disabled, key set/clear/has); `Config::update` is used directly, so the cores take a `ConfigHandle`. Key storage `mcp/summary/secret.rs:23` `store_api_key`, `:36` `load_api_key`, `:45` `has_api_key` (keyring; key absent from `SummaryConfig`).
- Agents and setup: `commands/workspaces_sessions.rs:94`-`:123` hook setup and status, `:1211` `list_available_agents`, `:1253` `refresh_agents`, `:1279` `resolve_default_agent`; `setup.rs:248` `run`, `:284` `hooks_status`.
- Updater and status: `updater.rs:98` `check_system_health`, `:156` release notes, `:196` `check_app_update`, `:301` `find_downloaded_update`, `:315` `download_app_update` (github host allow-list, filename validation), `:452` `collect_diagnostics`; `feeds.rs:226` `get_provider_status_detail`.
- Browser leftovers: `browser.rs:77` `browser_validate_url`, `:89` listening ports (`platform_proc.rs:277` / `:343`), `:237` `port_process_info`, `:258` `kill_port` (SIGTERM through `platform_proc::kill_pid`, or `docker stop`); `platform_proc.rs:429` `port_owner`.
- Cross-session: `mcp/messaging.rs:996`-`:1141` the nine Tauri commands; `:1064` `clear_conversations`; `:418` `send_to_session`, `:429` `send_to_session_with`; the comment above `cross_session_clear_conversations` says "Tauri command only: an agent must never delete another session's history".
- Misc: `commands/tasks_costs.rs:53` `get_cost(transcript_path)`; `commands/git.rs:236` `check_session_has_commits`.
- Keymap: `src/lib/keymap.ts:230` `validateCombo` returns `{ok, reason}` with the clash id only inside the message string; `:175` `LOCKED_SHORTCUT_IDS`; `src/components/settings/KeymapSection.tsx:137` is the only caller. Themes: `src/lib/themes.ts` `INTERFACE_FONTS`, `TERMINAL_FONTS`, `MARKDOWN_FONTS`, `forkBuiltinTheme`; the Appearance editor writes `custom_themes` in `SettingsPanel.tsx`. Notification history: `src/stores/notifications.ts` `notificationHistoryAtom` (in memory, max 100), `clearNotificationsAtom`.

## Execution order

1. Foundation edits shared by every domain: masked dialog text and the whole-text block, `Precheck::Integration`, `IntegrationPorts` and the behavior-preserving seam refactor (`LinearApi` and the other ports, existing tests unchanged), the empty `integrations` slice wired into the registry and `dispatch`, the `domainRefresh.ts` domains.
2. Settings completion (`settable.rs`, `settings.rs`, the `Config::default()` leaf test, secret mask on `settings.get`).
3. Pure, low-risk domains: session info, notification history, keymap, custom themes (frontend), agents, hooks, provider and updater, browser leftovers.
4. Scratchpad, summaries, Obsidian with the vault rules.
5. Cross-session.
6. Linear: reads, binding, field writes, comment and close-out, vault, send and spawn.
7. Ledger resolution and the closing test; docs.

## Per-section plan

### 1. Shared foundation

- Seam refactor (first, behavior-preserving): `ports.rs` defines `LinearApi`, `HttpFetch`, `ProcessPort`, `SecretStore`, `PtyPort`, `AppPort`; `closure.rs` and `writeback::verify_comment_landed` take `&dyn LinearApi`; every existing Linear test passes unchanged. No `ctl/effect.rs`: blocking work uses FRI-689's `run_read` pools and FRI-688's spawn-and-detach executor, with the per-command allowances of design D6.
- `ctl/redact.rs`: masking inside `confirm_args`, plus `mask_text(text, home)` for all diagnostics shapes; `settings.get`/`settings.list` mask secret-named leaves. `ConfirmPrompt.full_text` (escaped by `redact::visible_multiline`, not a `details` line) carries the three long inputs; 20 000-character cap returns `invalid_args`; `confirm_args` keeps `args_summary`'s `keep_key` exemption.
- `ctl/registry.rs`: `Precheck::Integration`; `CommandSpec` gets nothing else. The dialog reason uses FRI-691's `confirm_sentence` when present (re-verify; add it with the same name and type if it is absent). `help_json` stays flat.
- `ctl/commands/integrations/mod.rs`: `REGISTRY` (concatenation of per-domain `ROWS`), `dispatch(name, ctx, caller, args, authorized) -> Option<Result<Value, CtlError>>`, `precheck(name, ctx, args)`. `ctl/mod.rs:323` calls `dispatch` before the frontend fallback arm. `registry_tests.rs` becomes a subset check over names plus a list assertion for the 102 names of this change.
- `ctl/commands/integrations/ports.rs` (new): `IntegrationPorts` of the traits above as `Arc<dyn ...>`, `AppPorts::new(AppHandle)`, `FakePorts` under `cfg(test)`. `CtlRuntime` gets the field; `headless()` fills a `NoopPorts` that returns `frontend_unavailable`-style errors.

### 2. Settings completion

- `settable.rs`: add `IntOrNull`, `range`, `safe_values`, `validate`; add the keys of design D8; retype `keyboard_ownership`; update `NOT_SETTABLE` hints. `settings.rs`: enforce range and enum options before the write; run `validate`; `settings_set_is_destructive` (`registry.rs`) honors `safe_values`.
- Leaf test: flatten `Config::default()` to dot paths (objects recurse, maps and lists are leaves); each path or an ancestor must be in `SETTABLE` or `NOT_SETTABLE` (non-empty reason); each `SETTABLE` path must exist in the config JSON.
- Agent validator: `ports.app.agent_ids()` (registry ids); `unknown_agent`.

### 3. Frontend executors

- `src/lib/ctl/keymapHandlers.ts`: `keymap.list` from `resolvedShortcutsAtom` and `LOCKED_SHORTCUT_IDS`; `keymap.set` calls `validateCombo(keys, action, effective)`; on `ok` it saves `{keymap_overrides: next}` with `save_config`; `keymap.reset`, `keymap.reset-all`. `keymap.ts` `validateCombo` keeps `{ok:true}` on success and adds `kind` and `clashId` only on failure (`terminalFindShortcut.test.ts` stays green); the locked check and the default-removes-override rule live in the handler.
- `appearanceHandlers.ts`: `theme.custom-create/update/delete`; font ids map to stacks; `primary` regex; delete of the active theme saves `theme_mode` = base id in the same `save_config`.
- `notificationHandlers.ts`: `notification.history`, `notification.clear`.
- `handlers.ts` spreads the three maps; `frontend-commands.json` lists the nine names; `runRequest.ts` passthrough reasons extended.

### 4. Backend domains (rows, executors, cores)

Command table (rule: A = always, D = depends, N = never; R = read-only):

| Domain | Commands | Core (reused) | Rule |
|---|---|---|---|
| linear (35) | status, validate-key, teams, issues, issue, projects, states, cycles, closed-out, workspaces, vault-list, vault-read, verify-comment | `linear/mod.rs:160-:1357`, `closure.rs:452` | R, N |
| | sync, select-teams, set-active-workspace, bind, unbind, pin, unpin, reinject, set-state, mark-duplicate, set-assignee, set-cycle, mark-closed-out, unmark-closed-out, compose-prompt | same | N |
| | add-workspace, remove-workspace, comment, close-out, vault-write | `:216`, `:276`, `closure.rs:222-:294`, `:412` | A |
| | send-issue (SendTarget), spawn-worktree (escalation) | `:549`, `:590` + `session.create-worktree` core | D |
| | legacy `linear_set_key` and `linear_clear_key` | not commands (`NotAgentFacing`) | none |
| obsidian (14) | config-get, uri, pre-bootstrap, templates, pins, read-note, resolve-note, injection-tier | `obsidian.rs:9-:543` | R, N |
| | config-set (per-field rules, re-check in the executor, merge into the stored row) | `:25` | A |
| | create-project-note, quick-capture, pin, unpin, reinject-note | `:194`, `:316`, `:383`, `:407`, `pty.rs:2609` | N |
| scratchpad (9) | path, tabs, read, create, close, restore, geometry, set-geometry | `scratchpad/commands.rs` | N |
| | `scratchpad.editors` (internal frontend row, `public:false`, not counted) | `ScratchpadEditor` mount registry | N |
| | write | `:117` plus append mode | D (replace) |
| summary (5) | get, clear-api-key | `summary/mod.rs:175-:233` | N |
| | set-project-disabled (`disabled=false`) | `:200` | D |
| | set (backend not off, command or base URL set) | `:191` | D |
| | set-api-key | `:223` | A |
| agent (5) | list, rescan, resolve, overrides, override-set | `workspaces_sessions.rs:1211-:1279` | N |
| hooks (3) | status | `:100`, `:105` | N |
| | setup, setup-codex | `:94`, `:116` | A |
| updater and system (7) | updater.check, release-notes, downloaded, system.health, system.diagnostics, provider.status | `updater.rs`, `feeds.rs:226` | N |
| | updater.download | `:315` | A |
| browser (4) | validate-url, ports, port-info | `browser.rs:77-:237` | N |
| | kill-port | `:258` | A |
| crosssession (9) | threads, thread-messages, conversations, conversation-messages, mark-seen, unread-counts, live-sessions, send | `messaging.rs:996-:1141`, `:418` | N |
| | clear | `:1088` | A |
| session info (2) | cost, worktree-status | `tasks_costs.rs:53` by session, `git.rs:236` | N |
| keymap (4), theme custom (3), notification (2) | frontend | see section 3 | A for keymap.reset-all and theme.custom-delete, else N |

Total 35 + 14 + 9 + 5 + 5 + 3 + 7 + 4 + 9 + 2 + 4 + 3 + 2 = 102 (the "updater and system" row holds six reads plus `updater.download`).

Specific plans:

- Linear issue reference: new `mirror::resolve_issue_id(conn, ref)` (identifier case-insensitive or id; `unknown_issue`). Writes use the existing mirror and registry; `ports.linear` supplies the client, restart and sync-state publishing. Team-state name lookup: `read_team_states` then a case-insensitive name match (`unknown_state`). `linear.set-assignee me` reads `get_sync_state(...).viewer_id` and never falls back to unassign.
- `linear.comment` and `linear.close-out`: `session_id` defaults to the caller's session (`session_required`, `session_not_bound` before the dialog); the result returns `comment_sent` (sanitized) and `verify-comment` compares against the sanitized body. Make `GatedTokenStore::issue/take` `pub(super)` and add `closure::comment_core(deps, issue, text)` and `close_out_core(deps, session, issue, state, comment)` that call them; the Tauri commands wrap the same functions. The precheck rejects blank or oversized text, an unknown issue and a state that is not a team state.
- `linear.send-issue`: precheck `SendTarget` (FRI-688) plus the readiness rule of `session.send`; `linear.reinject` is always an unsubmitted paste (`pty::paste_to_session`).
- `linear.spawn-worktree`: compose the block, run the `session.create-worktree` core with that prompt (spawn guard, `check_create`), then bind the issue.
- Obsidian: `integrations/vault.rs` `resolve(vault_root, path, mode)` (design D7) used by every vault command, plus `ctl::confine::protected_roots` (FRI-689). `create-project-note` takes `{workspace_id, target_path}` only, requires a stored `vault_root` (`no_vault`), never writes config, and its target must resolve inside the vault; `quick-capture` uses `QuickCaptureWriter::append` with the configured path, which already appends. `obsidian.config-set` merges into the current `ObsidianConfig`, rejects unknown fields by an explicit check against the field list, and checks each path field by its type (design D7: folder fields use the folder rule, note fields use `vault::resolve` with `.md`, `search_subdir` is relative) before the dialog and again in the executor, reports `shadowed_by_override`, and refuses a dot-entry below `$HOME` as root or target.
- Summaries: `summary.get` composes `summary_get_settings` core; the key path is `SecretStore` through the Local pool; `summary.set` merges; `summary.set` rule predicate compares the args, not stored state.
- Updater: `AppPort` keeps `last_check_assets: Mutex<Vec<(name, url, size)>>` set by `updater.check`; `updater.download` resolves by name.
- Browser: `kill-port` precheck: port in `1..=65535`; owner pid not equal to `std::process::id()` and not in the caller's ancestor chain (`ctl/caller.rs` `ProcInfo`); `port_not_found` when `port_owner` and the docker lookup are both empty; the owner (pid and `start_time_of`, or container) is pinned with `PrecheckOutcome.pin` and re-resolved after Allow (`target_changed`). All `/proc` and `docker` calls go through `ProcessPort` on the Local pool.
- Paths port: `PathsPort` supplies the log file, Claude and Codex settings paths (new `setup::run_at(settings_path)` and a codex equivalent, behavior-preserving), the downloads folder, the Obsidian global override path (tests point it at nothing) and the scratchpad root, so no test touches the developer's real files.
- Result keys: one snake_case output DTO per camelCase view (no generic transform: map keys such as repo paths and ids are data and pass through).
- Cross-session: cores take `&Database` and a delivery handle; `mark-seen` accepts `thread_id` or `participants`; `send` requires `caller.session`, then calls `send_to_session(...)`; update the comment at `messaging.rs:1086` to say that no dedicated MCP tool clears and that the generic `ctl` tool asks first; `send` maps `cross_session_disabled`, `empty_message`, `self_send`, `inactive_target`, `thread_not_found`, `not_a_participant` and `hop_limit_reached` to `CtlError`; only a delivery and `duplicate_suppressed` are success results.
- Cost: look up the session's transcript path in the database; `unknown_session` otherwise.

### 5. Ledger and closing test

Resolution of the `Pending("FRI-690")` Tauri rows (after FRI-688 and FRI-689 land):

- `Covered`: all rows in the table above map to their command: `summary_*` and the three key rows to `summary.*` (`has_summary_api_key` to `summary.get`); `setup_*` to `hooks.*`; `get_cost`, `check_session_has_commits`; `get_provider_status_detail`; `list_available_agents`, `refresh_agents`, `resolve_default_agent`; the obsidian rows (`obsidian_enabled` to `obsidian.config-get`, `list_workspace_default_pins` to `obsidian.pins`, `obsidian_watch_templates` to `obsidian.templates`); the scratchpad rows (`scratchpad_get_path` and `scratchpad_default_path` to `scratchpad.path`); the linear rows (`linear_vault_note_path` to `linear.vault-read`, `linear_request_comment_token` to `linear.comment`, `linear_request_closure_token` and `linear_execute_gated_write` to `linear.close-out`, `linear_verify_comment_landed` to `linear.verify-comment`); the browser rows; `check_system_health`, `get_current_release_notes`, `check_app_update`, `download_app_update`, `find_downloaded_update`, `collect_diagnostics`; the nine `cross_session_*` rows.
- `NotAgentFacing`: `scratchpad_cleanup_tmps` ("startup housekeeping of orphan atomic-write temp files; running it live can delete an in-flight write"), `linear_fetch_image` ("image bytes for the webview, agents read the links in linear.issue"); `linear_set_key` and `linear_clear_key` ("legacy single-key path, superseded by workspaces; use linear.add-workspace and linear.remove-workspace").
- `Frozen`: none.
- `search`: FRI-689. Shortcut rows: re-check that each is `Covered("ui.action")`; resolve any leftover the same way.

`coverage_tests.rs`: add `ledger_has_no_pending_entries` (prints names) and `not_agent_facing_reasons_are_meaningful` (length at least 10). Rows keep one entry per handler (existing test).

### 6. Docs

`docs/architecture.md` (ctl integrations paragraph and the ports), `docs/shortcuts.md` (one note that `keymap.set` uses the editor validator; no binding changes).

## Per-phase risk

| Phase | Risk | Mitigation |
|---|---|---|
| 1 | `Precheck`, `registry()` and `dispatch` conflict with three siblings | Append-only edits, last in order; compile the union before starting |
| 1 | The seam refactor changes Linear behavior | Existing tests pass unchanged before any new command is added |
| 2 | New bounds reject a value a user had set in the file | Bounds apply to `settings.set` only; loading is unchanged |
| 2 | `keyboard_ownership` retyped breaks an existing test | Update the settings test in the same task; values are the two the editor writes |
| 3 | Frontend `save_config` races a Settings edit | Handlers send only changed keys; `config:changed` baseline logic of FRI-687 covers it (re-verify) |
| 3 | Font id map drifts from the editor lists | Handler imports the same constants; a test checks every id maps |
| 4 | Vault guard weaker than assumed (symlink, case, `..`) | Canonicalize before comparing; Red tests for each; protected-root check on the root |
| 4 | Keyring call blocks the loop (D-Bus) | `SecretStore` through the Local pool; test with a 3 s fake |
| 4 | `updater.download` writes before the dialog | Precheck only validates the asset; the write runs after Allow |
| 5 | ctl exposes all conversations | Logged; MCP scope test stays green |
| 6 | Token spent but result lost when the caller leaves | the spawned executor finishes the write; the outcome is logged |
| 6 | Linear mirror stale, state name not found | Error `unknown_state` lists the team's names in the hint |
| 6 | `send-issue` into a busy session | `not_ready` with nothing pasted; same rule as `session.send` |
| 7 | Closing test red because a sibling is unmerged | Order is fixed (this change last); the failure names the entries |
