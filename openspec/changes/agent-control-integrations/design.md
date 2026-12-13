## Context

FRI-687 gave agents `nergal ctl`, the switches, the confirmation dialog (now leading with dangerous fields, truncating free text, Allow locked for 700 ms, a Deny cooldown, a global auto cap and a `peer` column), the activity log and 14 commands. FRI-688 adds the concurrent MCP shim with `still_running` and `confirmation_expired`, per-command execution allowances and `PrecheckOutcome.details`. FRI-689 adds `resolve_confined`, `blocking::run_read` with Local and Network pools, `PrecheckOutcome.pin` and the `ctl:domain-changed` event. FRI-691 adds browser tools. All facts below about those changes are marked "re-verify after merge". This change covers what is left: Linear, Obsidian, scratchpad, summaries, agents, hooks, updater, provider status, remaining browser panel commands, cross-session history, keymap, custom themes, notification history, and the settings that `settings.set` still refuses. It then closes the coverage ledger.

Constraints:

- The registry is data in `ctl/registry.rs`; `ctl::execute` runs schema validation, `authorize::decide`, an optional precheck, the dialog, then `dispatch` (re-verify after merge). FRI-689 turns the registry into a `LazyLock<Vec<CommandSpec>>` over per-change slices, each with a `dispatch(name, ctx, caller, args, authorized)` hook. This change follows that shape with `commands::integrations::REGISTRY` and `dispatch`.
- The schema validator supports only `type, enum, required, properties, additionalProperties, minimum, maximum, items, description, default`. Length limits and cross-field checks cannot live in schemas.
- MCP: this change adds no MCP tool. Every command is reachable through the one generic `ctl` tool of FRI-688. That tool is annotated `destructiveHint:false, openWorldHint:false` because Codex refuses other hints under `--ask-for-approval never`; the destructive gate is the ctl dialog, not the tool hint. Codex's sandbox blocks the Unix socket for `nergal ctl`, so Codex reaches these commands through the MCP tool only. Any future MCP-facing surface of FRI-690 follows the same annotations.
- Config is read from disk on each call. Writes go through `ConfigHandle::update`, which emits `config:changed` (FRI-687).
- Product rules: UI copy English, comments WHY-only, no `unwrap`/`expect` outside tests, ClickUp frozen.

## Goals / Non-Goals

Goals: 102 commands with a destructive rule each; every non-frozen config leaf classified; secrets never shown; started effects finish; `Pending` ledger empty and tested.

Non-goals: new MCP tools; skills or docs for agents beyond the registry (FRI-688's skill points at `help --json`); ClickUp, Windows, macOS, OpenCode and Pi; changing the Linear MCP read tools; the browser page-control tools (FRI-691 owns them, this change only adds `browser.validate-url`, `browser.ports`, `browser.port-info` and `browser.kill-port`).

## Architecture

```mermaid
flowchart LR
  CLI["nergal ctl / MCP ctl tool"] --> EX["ctl::execute"]
  EX --> V["schema + decide"]
  V --> P["Precheck::Integration<br/>cheap validation, no network"]
  P -- "destructive, free mode off" --> D["confirmation dialog<br/>(masked args)"]
  P --> DS["integrations::dispatch"]
  D --> DS
  DS -- "backend executor" --> CORE["extracted core<br/>(no tauri::State)"]
  DS -- "frontend executor" --> BR["ctl bridge -> handlers.ts"]
  CORE --> EF["blocking::run_read / run_effect<br/>Local and Network pools, finishes"]
  EF --> NET["keyring / network / subprocess / vault fs"]
```

```mermaid
sequenceDiagram
  participant A as agent
  participant C as ctl::execute
  participant U as dialog
  participant L as Linear core
  A->>C: linear.comment issue text
  C->>C: precheck: issue in mirror, text 1..10000
  alt free mode off
    C->>U: Allow / Deny (issue + full text)
    U-->>C: Allow
  end
  C->>L: issue token, spend token (same call)
  L-->>C: comment outcome (posted | uncertain | failed)
  C-->>A: result, no token
```

## Decisions

### D1. Per-domain files behind one slice

`ctl/commands/integrations/` holds `linear.rs`, `obsidian.rs`, `scratchpad.rs`, `summary.rs`, `agents.rs`, `hooks.rs`, `updater.rs`, `crosssession.rs`, `browser.rs`, `session_info.rs`, and `frontend.rs` (the three frontend-executed groups, registry rows only). Each exports a `ROWS: [CommandSpec; N]`; `mod.rs` concatenates them into `REGISTRY` and routes `dispatch` by the `domain.` prefix.

- Alternative: add everything to `registry.rs` and the `match` in `ctl/mod.rs`. Rejected: 102 rows would collide with FRI-688 and FRI-689 on every rebase.
- Alternative: macro-generated command tables. Rejected: the rows differ too much (schema, rule, executor) and a macro hides them from review.

### D2. Cores take ports, not `tauri::State`

Most Tauri commands here need `State<SharedDb>` and an `AppHandle`. Each command is split into `*_core(deps, args)` and a thin Tauri wrapper, as FRI-687 did with `approve_worktree_core`. `ctl/commands/integrations/ports.rs` names the seams, one trait per side-effect family:

- `LinearApi`: `get_viewer`, `resolve_organization`, `issue_update`, `comment_create`, comment list and fetch, relation create. Today `LinearClient` is a concrete struct with a constant `ENDPOINT`, and `closure.rs` and `writeback::verify_comment_landed` take `&LinearClient`. A first, behavior-preserving refactor puts those call sites behind the trait; the existing Linear tests pass unchanged and prove it.
- `HttpFetch`: the update check, the download and provider status.
- `ProcessPort`: `port_owner`, `kill_pid`, `docker_stop`, `listening_ports`, ancestors of a pid.
- `SecretStore`: keyring get, set and delete.
- `PathsPort` (the log file, the Claude and Codex settings paths, the downloads folder, the Obsidian global override path, the scratchpad root), `PtyPort`, `AppPort` (emit, updater cache, scratchpad state, watcher rebuild, the Linear poller and sync state, the writeback registry and token store).

`CtlRuntime` gains one field `ports: Arc<IntegrationPorts>`; production fills it from `AppHandle`, tests use `FakePorts` that records calls and returns scripted answers. No Red test touches a real network, keyring or `/proc`.

- Alternative: reach the `AppHandle` from `CtlHost` and call `app.state::<T>()` in executors. Rejected: tests then need a Tauri app; FRI-687 chose a fake host for that reason.
- Alternative: one fat trait added to `CtlHost`. Rejected: three sibling changes also extend it.
- Alternative: test Linear writes against a local HTTP server. Rejected: `ENDPOINT` is a constant and the seam is cheaper than a fake server per test.

### D3. Linear comment and close-out spend the token internally

The three token commands stay GUI-only. `linear.comment` and `linear.close-out` call the same functions the Tauri commands call: validate and sanitize, `store.issue(...)`, then the execute body with the returned token. The token string never leaves the core. Rule `always`: with free mode off the dialog replaces the human step (user decision 2026-12-13), with free mode on it runs. The write order stays state, comment, local close-out. The result carries the per-half outcomes in the serialized shape of the core (`CommentOutcome` and `StateOutcome` use `#[serde(tag = "status")]`, so `{"status":"posted","id":...}`) and `posted_at`, the exact `now_secs` the core took after the dialog. `verify_comment_landed` matches the comment time within 5 seconds (`COMMENT_TIMESTAMP_TOLERANCE_SECS`), so an agent that guessed the time would get `landed:false` and post a duplicate; `uncertain` outcomes point at `linear.verify-comment` with that `posted_at`.

`linear.set-state`, `linear.set-assignee`, `linear.set-cycle`, `linear.mark-duplicate` and the closed-out markers are not token-gated today ("reversible, un-token-gated" in `linear/mod.rs`), so they stay `never`. Treating them as destructive would add dialogs the human flow does not have.

- Alternative: expose `linear.request-token` and `linear.execute-write` and let the agent pass tokens. Rejected: the token is a human-confirmation artifact; an agent holding it proves nothing.
- Alternative: keep the token flow and add a second dialog. Rejected by the user: one click, not two.
- Alternative: make every Linear write destructive. Rejected: noisy and unlike the UI.

### D4. One precheck variant for cheap validation

`Precheck::Integration` (new variant) calls `integrations::precheck(name, ctx, args)` before the dialog. It resolves what a doomed call would fail on without network: the issue exists in the mirror, the state name resolves, the comment length and blankness, the vault path is allowed, the tab exists, the asset was listed by `updater.check`, the port is not protected, the agent id is registered. It returns `CtlError` or `Ok`, and may force a call destructive through FRI-688's `PrecheckOutcome` (used for `linear.send-issue` into a bypassed session through the `SendTarget` logic). A user never clicks Allow for a call that was going to fail.

- Alternative: validate in the executor. Rejected: the dialog would already have asked.
- Alternative: a `Precheck` variant per command. Rejected: the enum would grow by 30.

### D5. Secrets: mask in the dialog, the log, the output; show long text whole

`redact::confirm_args` (`ctl/mod.rs`, `redact.rs`; re-verify after merge) builds the dialog text and cuts free text at 200 characters and bodies at 1500. It does not mask secrets. The masking goes inside `confirm_args` with the `looks_secret` rule, so every command is covered by one function and there is no second formatter. It reuses `args_summary`'s `keep_key` exemption: the `key` argument of `settings.get`/`settings.set` names a setting and stays visible (`looks_secret` would otherwise show `key: ***` and make a `claude_binary` confirmation meaningless), and `value` of `settings.set` is masked only when the named setting looks secret. `settings.get` and `settings.list` mask any leaf whose name looks secret. The API keys live in the keyring and never in `Config`; a test over `Config::default()` keeps it that way. `linear.validate-key` returns the viewer id and name only: the email would reach a model provider.

A comment, a vault body and a scratchpad replace must be read whole before the user clicks Allow, so those three inputs (a comment, a vault body, a scratchpad replace; the close-out comment is the comment) travel in a dedicated block. Decision: `ConfirmPrompt` gains `full_text: Option<String>`, not a FRI-688 `details` line (those are escaped and cut by contract). The text goes through `redact::visible_multiline`, a variant of `redact::visible` (`is_unsafe_char` treats `\n` and `\t` as control characters, so plain `visible` would turn a markdown comment into one run of `\u{a}`) that keeps `\n` and `\t` and escapes bidi, zero-width and every other control character, so the dialog cannot show text different from what is posted. In `args_pretty` the same argument appears only as a placeholder with its length, not a second cut copy. `confirmBody` in `src/lib/ctl/bridge.ts` renders it in a scrollable `pre-wrap break-all` block after the other fields, with a test in `bridgeConfirmBody.test.ts`. A text over 20 000 characters returns `invalid_args` before the dialog, in free mode too, because the cap protects the event and the activity store as well. Fields that execute code keep FRI-687's strict rendering and its 300-character refusal (`EXECUTING_TEXT_MAX`).

Results use snake_case keys although the Tauri views are `rename_all = "camelCase"` (`IssueView`, `TeamView`, `WorkflowStateView`, `LabelView`, `WorkspaceRow`, the vault views). The mapping is per-command output types: a DTO with `#[serde(rename_all = "snake_case")]` for each camelCase view, built with `From`. A generic key transform is rejected because map keys are data: `agent.overrides` is keyed by canonical repo path (`/work/MyApp` would become `/work/my_app`) and `crosssession.unread-counts` by id; maps pass through untouched. The test asserts struct field names only and that a map key with capitals survives.

`system.diagnostics` reuses the Settings bundle, then runs `redact::mask_text`: the home directory becomes `~`, and secrets are masked in the shapes `name=value`, `name: value`, JSON `"name":"value"`, `Authorization: Bearer ...`, and bare `lin_api_`, `sk-`, `ghp_` and `github_pat_` tokens. A test covers each shape.

- Alternative: a new `pretty_args` formatter. Rejected: two formatters would drift and the existing one is the single place the cuts live.
- Alternative: trust that no secret reaches the dialog because the UI never types one. Rejected: ctl is the new path that does.
- Alternative: drop the log tail from diagnostics. Rejected: it is the useful part for a bug report.

### D6. Execution budget and pools come from FRI-688 and FRI-689

This change adds no executor. Every command declares an allowance (20 s local, 30 s single network call, 60 s for `linear.close-out` and `linear.spawn-worktree`, 30 s for `updater.download`) that FRI-688's spawn-and-detach executor honors: the effect is spawned and never cancelled, `still_running` is answered when the allowance outlives the MCP budget, and `confirmation_expired` when the dialog wait ran out (`min(90 s, budget - allowance - 5 s)`). Blocking work runs on FRI-689's `blocking::run_read(Pool::Local | Pool::Network, f)` and `run_effect`, and prechecks go through `run_read` too, so a slow keyring or `/proc` scan never blocks the loop. Test-side, any async helper uses `tokio::spawn` on the current runtime (not `tauri::async_runtime`, which escapes `start_paused`). The scenario of a caller that leaves is tested end to end through `execute_with_peer` with a cancelled token, since the MCP path keeps awaiting after a cancel.

- Alternative: a local `ctl/effect.rs` as first planned. Rejected: it duplicates 688 and 689 and would split the pools.
- Alternative: race the executor against the caller's close watch. Rejected: that abandons an effect that started. Cancellation applies only while the dialog is open.

### D7. Vault access rules

Vault paths come from the agent. `integrations::vault::resolve(vault_root, path, mode)` builds on `confine::resolve_confined_with` (FRI-689; re-verify after merge) and adds the `.md` extension, no `.obsidian` or `.git` component and no symlink escape. It refuses a canonical target inside a protected root, a vault root inside a protected root, and a vault root that contains a protected root (a root of `$HOME` or `/` is refused for every ctl vault command). The protected roots are `confine::protected_roots()`. Because this change builds last, it calls them; if the sibling has not landed, the first task creates `confine.rs` with the same signature and FRI-689 rebases. The Tauri commands keep their weaker `read_note_guarded` (the user's own panel).

`obsidian.config-set` is `always` and a partial merge into the stored row (the global override file is not part of the base). Each field is checked by its type: `vault_root` (folder root), `session_log_path` and `quick_capture_path` (note files, `.md`), `moc_path` and `templates_path` (folders, no `.md` rule), `search_subdir` (vault-relative, no `..`), `default_pinned_note_paths` (note paths, `.md`), nothing for `vault_name` and the booleans. Only fields in the call are checked, plus all stored path fields when `vault_root` changes; a stored value outside the vault that the call does not touch is left alone. The check runs in the precheck and again in the executor against the freshly read row, because the user can change `vault_root` while the dialog is open. The vault rules also refuse project-local agent config below the root (FRI-689) and any canonical root or target whose first component below `$HOME` is a dot-entry: FRI-689's home dot-entry rule alone leaves a root such as `~/.agents` allowed, and `create-project-note` and `quick-capture` (`never`) plus the session-log writer could then place Markdown into an agent skill folder. Background writers append to `session_log_path` and `moc_path` on every session end, so a path there is a write primitive. A failing field is `path_denied` naming the field, before the dialog; the dialog details list the path fields. The root used for the checks is the stored `vault_root` (else `no_vault`). The global override file wins at resolve time, so the result lists `shadowed_by_override` for saved fields that the override also sets. `obsidian.quick-capture` and `obsidian.create-project-note` stay `never` because they only create or append inside the vault and never overwrite a note. The Tauri `obsidian_create_project_note` also copies a sibling workspace's `vault_root` into a workspace without a config row and, with `suggested_layout`, overwrites `session_log_path` and `moc_path` (`commands/obsidian.rs:213-270`). The ctl command therefore drops `suggested_layout` and the copy, returns `no_vault` without a stored `vault_root`, and a test proves the stored config is unchanged.

The `issue` of the vault commands is a vault note identifier validated by `vault_notes`; they never consult the mirror (a vault note exists because the mirror no longer lists the issue). `linear.vault-write` is guarded like a compare-and-swap: `vault-list` returns `project_dir` and `hash`, `vault-read` takes `{workspace_id, project_dir, issue}` and returns `hash`, and `vault-write` takes `expected_hash` and returns `note_changed` on a mismatch. `project_dir` is validated as one path segment inside the vault.

- Alternative: reuse `read_note_guarded` for agents. Rejected: it checks containment only and trusts the configured root.
- Alternative: make every vault write destructive. Rejected: append-only capture is the feature.

### D8. Settings allowlist completion

`SettableKey` gains `range: Option<(i64, i64)>`, `safe_values: &'static [&'static str]` and `validate: Option<fn(&ValidateCtx, &Value) -> Result<(), CtlError>>`; `SettableKind` gains `IntOrNull`. New settable keys: `linear_poll_interval_secs` (null or 10..=86400), `linear_active_window_days` (null or 0..=3650), `linear_hidden_states`, `linear_collapsed_groups` (string lists), `summary.backend` (enum `off|agent_cli|api_key`, safe value `off`), `summary.api_model`, `summary.history_window_days` (0..=365), `cross_session.max_hops` (1..=20), `cross_session.deadline_secs` (60..=604800), `agent_spawned_worktrees.max_pending_per_session` (1..=50), `agent_spawned_worktrees.request_timeout_secs` (60..=86400). `keyboard_ownership` becomes the enum `nergal|agent`. `default_agent` gets a validator. `agent_spawned_worktrees.soft_worktree_cap` takes 0..=200 (0, the default, means the default hard cap of eight for agent-spawned worktrees, `ctl/spawn_guard.rs`) and `agent_spawned_worktrees.request_timeout_secs` takes 60..=86400 because the use-time clamp already caps it at 60 s. The `default_agent` validator needs the registered agent ids, which a `fn(&Value)` cannot reach, so the validator takes a context argument. A nullable key leaves `value` untyped in the schema (the validator reads one string `type` only) and the executor checks it. The four limit keys and `agent_spawned_worktrees.soft_worktree_cap` are destructive because raising them widens what agents can spawn or how long loops run. The bounds are this plan's choice; the poller floor of 10 s is existing behavior.

`NOT_SETTABLE` keeps `agent_control`, `theme_mode`, `custom_themes`, `keymap_overrides`, `agent_overrides`, `summary.disabled_projects` and the ClickUp keys, each with a hint naming its command. The completeness test flattens `Config::default()` and requires every leaf (or an ancestor) to be in one list, and every not-settable entry to have a reason.

- Alternative: make every leaf settable and drop `NOT_SETTABLE`. Rejected: whole-object writes of `summary` and `agent_control` bypass the switch rules.
- Alternative: leave the tuning keys to Settings. Rejected: "absolutely all".

### D9. Keymap, custom themes and notification history run in the frontend

These are Jotai or `configAtom` state with rules that live in TypeScript (`validateCombo`, curated fonts, the toast history). They get frontend executors like `theme.set`, saving only the keys they change through `save_config`. `keymap.set` compares through `comboSignature` (a signature such as `c:KeyG`, never stored) and writes the canonical keys string from a new `canonicalKeys(keys)` helper in `keymap.ts` (parse, re-emit in the modifier order and key token of `eventToKeys`, chords included), so `alt+ctrl+g` equals `ctrl+alt+g` and equal-to-default removes the override even for a non-canonical string (the editor compares canonical strings from `eventToKeys`, an agent can type anything). `validateCombo` keeps returning `{ok:true}` for a valid combo (`stores/terminalFindShortcut.test.ts` asserts `toEqual({ ok: true })`) and adds `kind` and `clashId` only on a failure. The locked check stays in the handler (`LOCKED_SHORTCUT_IDS`), and a binding equal to the default deletes the override, as `KeymapSection.tsx` does. The editor and its tests do not change. `runRequest.ts` passes through `keymap_collision`, `keymap_reserved`, `keymap_locked`, `keymap_invalid`, `unknown_shortcut`, `unknown_font` and `unknown_theme`. The collision message embeds the other action's id because `CtlError` carries no extra fields.

- Alternative: port the validator to Rust. Rejected: two copies of the reserved list and the chord rules would drift.
- Alternative: keep `keymap_overrides` out of ctl. Rejected: the split names it and the spec of FRI-687 promised the redirect.

### D10. Custom themes take font ids, not stacks

`theme.custom-create` accepts font option ids from `INTERFACE_FONTS`, `TERMINAL_FONTS` and `MARKDOWN_FONTS` and maps them to stacks in the handler. A raw stack is a CSS injection path (it lands in a style variable). `primary` must match `#rrggbb`. `theme.custom-delete` is `always` because a custom theme cannot be recreated from its id.

### D11. Cross-session: full history through ctl, scoped through MCP

The history panel reads all threads, so the ctl reads return all threads. That is more than `list_threads`, which is scoped to the caller. The user asked for all of Nergal; the data is the user's own and the reads are logged. `crosssession.clear` is `always`. The existing code comment on `cross_session_clear_conversations` says an agent must never delete history; that stays true for the dedicated MCP tools only, and the task updates the comment to say the generic `ctl` tool can clear after the ctl dialog. `crosssession.mark-seen` emits `crossmsg:human-seen` through `AppPort` so the badge updates. `crosssession.send` calls the `send_to_session` core as the caller's session, so the switch, hop cap and dedup stay. `send_to_session_with` returns domain outcomes as `Ok({"status":...})`: `cross_session_disabled`, `empty_message`, `self_send`, `inactive_target`, `thread_not_found`, `not_a_participant` and `hop_limit_reached` become a `CtlError` with that reason and hint; only a delivery and `duplicate_suppressed` are success results. The MCP wording is limited to the dedicated tools (`list_threads`, `read_messages`); the generic `ctl` tool is a ctl path with the ctl dialog, and the comment above `cross_session_clear_conversations` is updated to say so, not that no MCP tool can clear.

- Alternative: scope ctl reads to the caller. Rejected: then `crosssession.conversations` would differ from the panel the user sees.
- Alternative: no `crosssession.send`. Rejected: the split lists "enviar mensaje".

### D12. Updater: asset names, not URLs

`updater.download` takes an asset name that the last `updater.check` returned. The backend keeps that listing in memory and resolves the URL itself, and the existing github host allow-list still applies. The download is `always` and carries a 30 s allowance, not the 120 s of its own HTTP timeout: FRI-688 D10 waits for the dialog `min(90 s, budget - allowance - 5 s)`, and with Codex's 120 s budget a 120 s allowance leaves no wait at all, so the call would always expire. With 30 s the dialog opens and the answer after Allow is `still_running` while the download finishes in the background. The download is `always` because it fetches an installer to disk; installing stays human-only. `get_install_source`, `reveal_in_downloads` and `open_log_file` stay `not_agent_facing`.

- Alternative: accept a URL with the existing allow-list. Rejected: it widens the surface for no gain.
- Alternative: `never`. Rejected: a downloaded installer is what a prompt-injected agent would stage.

### D13. `session.cost` reads by session

`get_cost` takes a transcript path from the webview. The ctl command takes a session id and reads the path from the database, so an agent cannot ask Nergal to parse an arbitrary file.

### D14. The ledger closes, in a fixed order

The closing test needs FRI-688, FRI-689 and FRI-691 rows resolved, so this change builds last on the integrated branch. `linear_set_key` and `linear_clear_key` become `not_agent_facing` (legacy single-key path, superseded by workspaces: the poller reads it only when no workspace is active, so clearing it is not what an agent means). Resolution of the 94 Tauri rows tagged FRI-690 and the 9 `cross_session_*` rows re-tagged by FRI-688:

- `search` moves to FRI-689 (its design D11). `get_cost` and `check_session_has_commits` become `session.cost` and `session.worktree-status`.
- `covered`: every row that a command above implements (table in `implementation.md`).
- `not_agent_facing`: `linear_set_key`, `linear_clear_key`, `linear_fetch_image` (returns image bytes for the webview; images are links in `linear.issue` text), `obsidian_open_uri`-style human-only rows already present, and the FRI-691 rows it adds.
- `frozen`: none new.
- Shortcut rows still tagged FRI-690 after FRI-688 should be `covered("ui.action")` already; a task re-checks and resolves any leftover.

`ledger_has_no_pending_entries` lists the names that remain.

### D15. Mutations refresh the open UI

The Tauri commands rely on the frontend updating itself after `invoke` (for example `stores/linear.ts` for bind state), so a backend-only ctl call would leave the panel stale. Every successful Linear mutation (not only bind and close-out: `set-state`, `set-assignee`, `set-cycle`, `mark-duplicate`, `comment`, workspace add, remove and set-active, `select-teams`) emits the `linear` domain, because those Tauri commands emit nothing and the panel relies on a frontend overlay the ctl path does not set; the domain also triggers `linear:changed` (`stores/linear.ts:961`) so the panel does not wait for the poll (45 s by default, up to 86 400 s). Each mutation emits FRI-689's `ctl:domain-changed {domain}` and `src/lib/ctl/domainRefresh.ts` gains the domains `linear`, `vault-pins` and `scratchpad`. `crosssession.mark-seen` emits `crossmsg:human-seen` (listened in `stores/crossSession.ts`). A failed command emits nothing.

`ScratchpadEditor.tsx` builds its CodeMirror view once from the initial content and autosaves its buffer after 300 ms, and the `scratchpad:tab-changed` listener only updates an atom. Nothing pushes a disk change into an open view, so a ctl write to a note that has a mounted editor would be overwritten by the next autosave. The simple, correct rule: `scratchpad.write` asks the internal frontend row `scratchpad.editors` (the tab ids with a mounted editor) and returns `note_open` for a mounted tab and `note_dirty` for a tab with unsaved edits. Scratchpad tabs are not FRI-688 tabs (`tab.close` acts on main-panel document tabs), and only the active tab of an open scratchpad panel is mounted, so the hint says to switch tab or close the panel and never suggests closing a tab. Only `frontend_unavailable` lets the check pass; `frontend_timeout` refuses, because the window is alive. The one behavior that makes the write land: a ctl write does NOT record `own_writes` (`scratchpad/commands.rs:124` does for the Tauri command, and `watcher.rs:132` then suppresses the event), so the watcher emits `scratchpad:tab-changed` and the listener (`stores/scratchpad.ts:296-310`) refreshes the clean cached buffer even when the panel is unmounted; `loadTabContentIfNeeded` returns early on a cached buffer, so without the refresh a reopened editor would mount stale text and autosave it over the agent's write. A tab opened between the check and the write mounts after the watcher refresh. `scratchpad.cleanup` is not exposed: `scratchpad_cleanup_tmps` deletes `.scratch-*.md.tmp` files, runs at startup, and at any time could delete the temporary file of a write in flight; closed tabs live in `.trash/` and `purge.rs` handles them.

### D16. `browser.kill-port` re-checks its target

The precheck resolves the owner (pid and `platform_proc::start_time_of(pid)`, or the container) and returns it as `PrecheckOutcome.pin`, with the label, project, pid or container and port as `details`. After Allow the executor resolves again and returns `target_changed`, signalling nothing, when the pid or start time differs or the owner became protected (Nergal's own process or the caller's tree). `kill_port` also runs `docker stop`, so the container id is part of the pin.

## Risks / Trade-offs

- [102 public commands inflate `help --json`] -> The listing is read once per session. Open question: a `domain` filter on `help`.
- [`linear.comment` posts as the user] -> The dialog shows the full text; the log keeps 80 characters; the confirmation `why` says it posts under the user's account.
- [Free mode removes every dialog, so an agent can comment, clear history, kill ports, install hooks] -> Stated trade-off of free mode; the log and toast remain.
- [Cross-session reads expose all sessions' messages to any agent with agent control] -> Logged; scoped MCP tools unchanged.
- [Hook install rewrites another program's settings] -> `always`; reuses the existing idempotent setup.
- [`kill_port` can stop a Docker container] -> `always`; refuses the app's own port and the caller's process tree.
- [Config bounds are my choice] -> Data in one table, asserted by tests; adjust in review.
- [Shared files (`registry.rs`, `coverage.rs`, `redact.rs`, `ctl/mod.rs`) conflict with three siblings] -> Append-only edits, built last, named in `implementation.md`.
- [A key stored through `linear.add-workspace` is validated over the network] -> Runs on the Network pool; failure leaves no half workspace (the Tauri command already orders validate, store, record).

## Migration Plan

No data migration and no new table. Rollback is `git revert`: the Tauri commands are unchanged, so the UI keeps working.

## Open Questions

1. Should `help` take a `domain` filter to keep the listing small?
2. Should `updater.download` be `never`? The plan says `always`.
3. Should `linear.mark-duplicate` ask? The plan says no (same class as `set-state`).
4. Are the new config bounds acceptable?
5. Should `LinearApi` also cover the read-side mirror calls, or only the writes of this change?
