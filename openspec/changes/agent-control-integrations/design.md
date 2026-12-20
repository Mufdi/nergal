## Context

FRI-687 gave agents `nergal ctl`, the switches, the confirmation dialog (leading with dangerous fields, cutting free text, Allow locked for 700 ms, a Deny cooldown, a global auto cap and a `peer` column), the activity log and the first commands. FRI-688 added the concurrent MCP shim with `still_running` and `confirmation_expired`, per-command execution allowances, `PrecheckOutcome` (`force_destructive`, `details`, `pin_session`, `pin_agent`, `pin`) and `DetailLine.block`. FRI-689 added `ctl/confine.rs`, `commands/blocking.rs` (Local and Network pools), the `ctl:domain-changed` event and the `commands/git_files` slice that this change copies. FRI-691 phase 1 (`browser-child-webview`) is planned and not built; it shares the ports list with this change. The facts below were re-verified against the built code on 2026-12-15 (HEAD `ce3eec63`); phase 1 symbols are marked "(phase 1 plan)". This change covers what is left: Linear, Obsidian, scratchpad, summaries, agents, hooks, updater, provider status, remaining browser panel commands, cross-session history, keymap, custom themes, notification history, and the settings that `settings.set` still refuses. It then closes the coverage ledger.

Constraints:

- The registry is data in `ctl/registry.rs`; `ctl::run_call` (`ctl/mod.rs:441`) runs schema validation, `commands::check_args`, `authorize::decide`, an optional precheck, the dialog, then `dispatch`. `registry::registry()` is a `LazyLock<Vec<CommandSpec>>` over per-change slices (`registry.rs:867`), and `ctl/mod.rs:757` routes `commands::git_files::dispatch(name, ctx, caller, args, pin, confirmed)` before the frontend fallback arm. This change follows that shape with `commands::integrations::rows()` and `commands::integrations::dispatch` with the same signature.
- The schema validator supports `type, enum, required, properties, additionalProperties, minimum, maximum, maxLength, items, description, default` (`ctl/schema.rs`; `maxLength` counts bytes). A character limit and a cross-field check cannot live in schemas; they live in `commands::check_args`, which runs before the dialog and in free mode.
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

`ctl/commands/integrations/` holds `linear.rs`, `obsidian.rs`, `scratchpad.rs`, `summary.rs`, `agents.rs`, `hooks.rs`, `updater.rs`, `crosssession.rs`, `browser.rs`, `session_info.rs`, and `frontend.rs` (the three frontend-executed groups, registry rows only). Each exports a `ROWS: [CommandSpec; N]`; `mod.rs` concatenates them into one `LazyLock<Vec<CommandSpec>>` behind `rows()` (a `static` slice cannot join arrays), chains it into `registry::ALL` after `git_files::REGISTRY`, and routes `dispatch` by the `domain.` prefix. `commands::check_args` gains an `integrations::check_args` arm next to `git_files::check_args`. The name `browser.rs` is this change's; FRI-691 phase 2 uses `ctl/commands/browser_access.rs` and the names `browser.access-set`, `browser.tab-open` and `browser.tab-close`, which do not collide with the four commands here.

- Alternative: add everything to `registry.rs` and the `match` in `ctl/mod.rs`. Rejected: 102 rows would collide with FRI-688 and FRI-689 on every rebase.
- Alternative: macro-generated command tables. Rejected: the rows differ too much (schema, rule, executor) and a macro hides them from review.

### D2. Cores take ports, not `tauri::State`

Most Tauri commands here need `State<SharedDb>` and an `AppHandle`. Each command is split into `*_core(deps, args)` and a thin Tauri wrapper, as FRI-687 did with `approve_worktree_core`. `ctl/commands/integrations/ports.rs` names the seams, one trait per side-effect family:

- `LinearApi`: `get_viewer`, `resolve_organization`, `issue_update`, `comment_create`, comment list and fetch, relation create. Today `LinearClient` is a concrete struct with a constant `ENDPOINT`, and `closure.rs` and `writeback::verify_comment_landed` take `&LinearClient`. A first, behavior-preserving refactor puts those call sites behind the trait; the existing Linear tests pass unchanged and prove it.
- `HttpFetch`: the update check, the download and provider status.
- `ProcessPort`: `port_owner`, `kill_pid`, `docker_stop`, `listening_ports`, ancestors of a pid.
- `SecretStore`: keyring get, set and delete.
- `PathsPort` (the log file, the Claude and Codex settings paths, the downloads folder, the Obsidian global override path, the scratchpad root), `PtyPort`, `AppPort` (emit, updater cache, scratchpad state, watcher rebuild, the Linear poller and sync state, the writeback registry and token store).

`CtlRuntime` gains one field `ports: Arc<IntegrationPorts>` and a `with_ports(...)` builder like `with_pools` and `with_confinement`; production fills it from `AppHandle` in `lib.rs:1032` where the runtime is built, tests use `FakePorts` that records calls and returns scripted answers. `AppPort` also exposes `app_port() -> Option<u16>` (the dev server port of the app, `None` in a release build) for the browser commands. No Red test touches a real network, keyring or `/proc`. Tests reuse the `Gf` fixture of `commands/git_files_support.rs` (`FakeHost`, `with_pools`, `prompts`, `details`, `domain_events`) with `with_ports(FakePorts)`.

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

`Precheck::Integration(&'static str)` (new variant carrying the command name, so the enum stays `Copy` and `precheck::run(ctx, caller, check, args)` keeps its signature) calls `integrations::precheck(name, ctx, caller, args)` before the dialog. It resolves what a doomed call would fail on without network: the issue exists in the mirror, the state name resolves, the comment is not blank, the vault path is allowed, the asset was listed by `updater.check`, the port is not protected, the agent id is registered. It returns `CtlError` or a `PrecheckOutcome` (fields `force_destructive: Option<&'static str>`, `details`, `pin_session`, `pin_agent`, `pin`), and may force a call destructive (used for `linear.send-issue` into a bypassed session: it calls `session_ops::plan_send` and `delivery.not_ready_reason` like `Precheck::SendTarget` and the `reason_for` / `target_escalates` helpers of `precheck.rs`, made `pub(crate)`). Length limits (20 000 characters) live in `integrations::check_args`, which runs before `authorize::decide`, so they also hold in free mode. A user never clicks Allow for a call that was going to fail.

- Alternative: validate in the executor. Rejected: the dialog would already have asked.
- Alternative: a `Precheck` variant per command. Rejected: the enum would grow by 30; one variant with the name keeps `registry.rs` and `precheck.rs` edits to one line each.
- Alternative: pass `spec.name` as a new parameter of `precheck::run`. Rejected: the other precheck arms ignore it, and the variant with the name is a one-line edit in `registry.rs`.

### D5. Secrets: mask in the dialog, the log, the output; show long text whole

`redact::confirm_args(args)` (`ctl/redact.rs:293`, called at `ctl/mod.rs:546`) builds the dialog text and cuts free text at 200 characters and bodies at 1500. It takes no command name and does not mask secrets, and eleven locked tests call it with one argument and expect `{"key": "claude_binary", "value": ...}` to stay readable. The masking is therefore a pre-transform, `redact::mask_for_dialog(command, args) -> Value`, applied by a new `confirm_args_for(command, args)` that `run_call` calls; `confirm_args(args)` stays the unmasked formatter and keeps its signature. The transform uses the `looks_secret` rule (made `pub(crate)`) and `args_summary`'s `keep_key` exemption: the `key` argument of `settings.get`/`settings.set` names a setting and stays visible (`looks_secret` would otherwise show `key: ***` and make a `claude_binary` confirmation meaningless), and `value` of `settings.set` is masked only when the named setting looks secret. There is one masking rule and one formatter; `args_summary` (the log) keeps its own copy of the rule, and a test asserts the two agree on a table of names. `settings.get` and `settings.list` mask any leaf whose name looks secret. The API keys live in the keyring and never in `Config`; a test over `Config::default()` keeps it that way. `linear.validate-key` returns the viewer id and name only: the email would reach a model provider.

A comment, a vault body and a scratchpad replace must be read whole before the user clicks Allow, so those three inputs (a comment, a vault body, a scratchpad replace; the close-out comment is the comment) travel in a block line. Decision (revised after FRI-688): FRI-688 already ships the mechanism, `DetailLine { label, value, block }` in `ctl/host.rs:23-33`, rendered by `confirmBody` in `src/lib/ctl/bridge.ts:30` as a scrollable `pre-wrap break-all` block, and built by `commands::common::full_text_detail`, which writes the text uncut. So `ConfirmPrompt` gets no new field and the frontend gets no change. `full_text_detail` uses `redact::strict`, which spells every non-ASCII character and every line break as an escape (right for code that runs, unreadable for a markdown comment with accents). This change adds `redact::visible_multiline`, a variant of `redact::visible` (`is_unsafe_char` treats `\n` and `\t` as control characters, so plain `visible` would turn a markdown comment into one run of `\u{a}`) that keeps `\n` and `\t` and escapes bidi, zero-width and every other control character, so the dialog cannot show text different from what is posted, and `common::multiline_detail(label, text)` that returns a `block: true` line with that output, uncut. The precheck of each of the three commands returns that line in `details`. In `args_pretty` the same argument appears only as a placeholder with its length (done by `mask_for_dialog`), not a second cut copy. A text over 20 000 characters returns `invalid_args` from `integrations::check_args` before the dialog, in free mode too, because the cap protects the event and the activity store as well. Fields that execute code keep FRI-687's strict rendering and its 300-character refusal (`EXECUTING_TEXT_MAX`).

Results use snake_case keys although the Tauri views are `rename_all = "camelCase"` (`IssueView`, `TeamView`, `WorkflowStateView`, `LabelView`, `WorkspaceRow`, the vault views). The mapping is per-command output types: a DTO with `#[serde(rename_all = "snake_case")]` for each camelCase view, built with `From`. A generic key transform is rejected because map keys are data: `agent.overrides` is keyed by canonical repo path (`/work/MyApp` would become `/work/my_app`) and `crosssession.unread-counts` by id; maps pass through untouched. The test asserts struct field names only and that a map key with capitals survives.

`system.diagnostics` reuses the Settings bundle, then runs `redact::mask_text`: the home directory becomes `~`, and secrets are masked in the shapes `name=value`, `name: value`, JSON `"name":"value"`, `Authorization: Bearer ...`, and bare `lin_api_`, `sk-`, `ghp_` and `github_pat_` tokens. A test covers each shape.

- Alternative: a new `pretty_args` formatter. Rejected: two formatters would drift and the existing one is the single place the cuts live.
- Alternative: trust that no secret reaches the dialog because the UI never types one. Rejected: ctl is the new path that does.
- Alternative: drop the log tail from diagnostics. Rejected: it is the useful part for a bug report.

### D6. Execution budget and pools come from FRI-688 and FRI-689

This change adds no executor. Every command declares an allowance through `registry::with_timeout(spec, secs)` (20 s local, 30 s single network call, 60 s for `linear.close-out` and `linear.spawn-worktree`, 30 s for `updater.download`; the git and files rows use the same 20, 30, 45 and 60) that `registry::execution_allowance` (`registry.rs:849`) reads and that `run_call` honors with a spawned task: with a budget (MCP) the effect is spawned and never cancelled, `still_running` is answered when the call outlives the budget (`ctl/mod.rs:645-650`), and `confirmation_expired` when the dialog wait ran out (`registry::confirm_wait`: `min(90 s, budget - allowance - 5 s)`). A command that creates a session keeps the 60 s of `CREATING_COMMANDS`, so `linear.spawn-worktree` uses `with_timeout(.., 60)` and not that list. Blocking reads run on `blocking::run_read(&ctx.ctl.pools, Pool::Local | Pool::Network, cwd, work)` (`commands/blocking.rs:81`, 60 s `read_limit`, `command_timeout` when it elapses while the work keeps running), effects that must finish on `blocking::run_effect(cwd, work)` (`:99`, a plain thread, no pool and no limit), and prechecks go through `run_read` too, so a slow keyring or `/proc` scan never blocks the loop. Keyring, `/proc` and `docker` calls use `run_read`; Linear writes, the update download and `hooks.setup` use `run_effect` so a started write finishes even when the caller leaves. Test-side, any async helper uses `tokio::spawn` on the current runtime (not `tauri::async_runtime`, which escapes `start_paused`). The scenario of a caller that leaves is tested end to end through `execute_with_peer` with a cancelled token, since the MCP path keeps awaiting after a cancel.

- Alternative: a local `ctl/effect.rs` as first planned. Rejected: it duplicates 688 and 689 and would split the pools.
- Alternative: race the executor against the caller's close watch. Rejected: that abandons an effect that started. Cancellation applies only while the dialog is open.

### D7. Vault access rules

Vault paths come from the agent. `integrations::vault::resolve(vault_root, path, mode)` builds on `confine::resolve_confined_with(roots, dirs, root, rel, mode, exempt_base)` (`ctl/confine.rs:89`, built by FRI-689 on `fs_guard::resolve_within_base`, which canonicalizes and so resolves symlinks) and adds the `.md` extension, no `.obsidian` or `.git` component and no symlink escape. It refuses a canonical target inside a protected root, a vault root inside a protected root, and a vault root that contains a protected root (a root of `$HOME` or `/` is refused for every ctl vault command). The protected roots come from `confine::protected_roots_from(&ctx.ctl.confinement)` (`:39`), so tests inject the directories through `ConfinementDirs` as `Gf` does. `confine.rs` has no `deny_protected` or `deny_home_dotfile` helper: the protected-root loop and the home dot-entry rule are inline in `resolve_confined_with`, and the home rule applies only to `Mode::Write` and only when the root contains `$HOME`, so the vault module adds its own root-level checks (the root and every target are tested against the protected roots, and no `exempt_base` waiver is passed). Writes use `fs_guard::write_no_follow` (`fs_guard.rs:97`) after the resolve, not a second join of the raw input. The Tauri commands keep their weaker `read_note_guarded` (`commands/obsidian.rs:468`, the user's own panel).

`obsidian.config-set` is `always` and a partial merge into the stored row (the global override file is not part of the base). Each field is checked by its type: `vault_root` (folder root), `session_log_path` and `quick_capture_path` (note files, `.md`), `moc_path` and `templates_path` (folders, no `.md` rule), `search_subdir` (vault-relative, no `..`), `default_pinned_note_paths` (note paths, `.md`), nothing for `vault_name` and the booleans. Only fields in the call are checked, plus all stored path fields when `vault_root` changes; a stored value outside the vault that the call does not touch is left alone. The check runs in the precheck and again in the executor against the freshly read row, because the user can change `vault_root` while the dialog is open. The vault rules also refuse project-local agent config below the root (FRI-689) and any canonical root or target whose first component below `$HOME` is a dot-entry: FRI-689's home dot-entry rule alone leaves a root such as `~/.agents` allowed, and `create-project-note` and `quick-capture` (`never`) plus the session-log writer could then place Markdown into an agent skill folder. Background writers append to `session_log_path` and `moc_path` on every session end, so a path there is a write primitive. A failing field is `path_denied` naming the field, before the dialog; the dialog details list the path fields. The root used for the checks is the stored `vault_root` (else `no_vault`). The global override file wins at resolve time, so the result lists `shadowed_by_override` for saved fields that the override also sets. `obsidian.quick-capture` and `obsidian.create-project-note` stay `never` because they only create or append inside the vault and never overwrite a note. The Tauri `obsidian_create_project_note` also copies a sibling workspace's `vault_root` into a workspace without a config row and, with `suggested_layout`, overwrites `session_log_path` and `moc_path` (`commands/obsidian.rs:213-270`). The ctl command therefore drops `suggested_layout` and the copy, returns `no_vault` without a stored `vault_root`, and a test proves the stored config is unchanged.

The `issue` of the vault commands is a vault note identifier validated by `vault_notes`; they never consult the mirror (a vault note exists because the mirror no longer lists the issue). `linear.vault-write` is guarded like a compare-and-swap: `vault-list` returns `project_dir` and `hash`, `vault-read` takes `{workspace_id, project_dir, issue}` and returns `hash`, and `vault-write` takes `expected_hash` and returns `note_changed` on a mismatch. `project_dir` is validated as one path segment inside the vault.

- Alternative: reuse `read_note_guarded` for agents. Rejected: it checks containment only and trusts the configured root.
- Alternative: make every vault write destructive. Rejected: append-only capture is the feature.

### D8. Settings allowlist completion

`SettableKey` (`settable.rs:45`: `path, kind, destructive, route`) gains `range: Option<(i64, i64)>` and `safe_values: &'static [&'static str]`; `SettableKind` (`:2`) gains `IntOrNull`. There is no validator hook: the one validator the first plan wanted, for `default_agent`, already exists as `check_default_agent` (`ctl/mod.rs:680`, called from the `settings.set` arm at `:725`) and returns `invalid_args` (pinned by `security_round3_tests.rs`), so this change keeps it and its reason. New settable keys: `linear_poll_interval_secs` (null or 10..=86400), `linear_active_window_days` (null or 0..=3650), `linear_hidden_states`, `linear_collapsed_groups` (string lists), `summary.backend` (enum `off|agent_cli|api_key`, safe value `off`), `summary.api_model`, `summary.history_window_days` (0..=365), `cross_session.max_hops` (1..=20), `cross_session.deadline_secs` (60..=604800), `agent_spawned_worktrees.max_pending_per_session` (1..=50), `agent_spawned_worktrees.request_timeout_secs` (60..=86400). `keyboard_ownership` (a `String` in `config.rs:229`, typed `"nergal" | "agent"` in `src/lib/types.ts:72`) becomes the enum `nergal|agent`. `agent_spawned_worktrees.soft_worktree_cap` (already settable, no bound) takes 0..=200 (0, the default, means the default hard cap of eight for agent-spawned worktrees, `DEFAULT_AGENT_WORKTREE_CAP` in `ctl/spawn_guard.rs:5`). A nullable key leaves `value` untyped in the schema (the validator reads one string `type` only) and the executor checks it. The four limit keys and `agent_spawned_worktrees.soft_worktree_cap` are destructive because raising them widens what agents can spawn or how long loops run. The bounds are this plan's choice; the poller floor of 10 s is existing behavior.

`NOT_SETTABLE` (`settable.rs:107`) keeps `agent_control`, `theme_mode`, `custom_themes`, `keymap_overrides`, `agent_overrides`, `summary.disabled_projects` and the ClickUp keys, each with a hint naming its command (`use keymap.set`, `use agent.override-set`, `use summary.set-project-disabled`, `use theme.custom-create, theme.custom-update or theme.custom-delete`); the tuning keys it lists today move to `SETTABLE`. The completeness test `every_default_config_leaf_is_classified` already exists (`commands/settings_tests.rs:178`) and stays; this change adds two assertions beside it: every `NOT_SETTABLE` entry has a non-empty reason, and every `SETTABLE` path exists in the serialized default config. `cross_session.enabled`, `agent_spawned_worktrees.enabled` and `mcp_server_enabled` are already settable (`settable.rs:95-97`), so the ledger row `cross_session_set_enabled` is `Covered("settings.set")`.

- Alternative: make every leaf settable and drop `NOT_SETTABLE`. Rejected: whole-object writes of `summary` and `agent_control` bypass the switch rules.
- Alternative: leave the tuning keys to Settings. Rejected: "absolutely all".

### D9. Keymap, custom themes and notification history run in the frontend

These are Jotai or `configAtom` state with rules that live in TypeScript (`validateCombo`, curated fonts, the toast history). They get frontend executors like `theme.set`, saving only the keys they change through `save_config`. `keymap.set` compares through `comboSignature` (a signature such as `c:KeyG`, never stored) and writes the canonical keys string from a new `canonicalKeys(keys)` helper in `keymap.ts` (parse, re-emit in the modifier order and key token of `eventToKeys`, chords included), so `alt+ctrl+g` equals `ctrl+alt+g` and equal-to-default removes the override even for a non-canonical string (the editor compares canonical strings from `eventToKeys`, an agent can type anything). `validateCombo` keeps returning `{ok:true}` for a valid combo (`stores/terminalFindShortcut.test.ts` asserts `toEqual({ ok: true })`) and adds `kind` and `clashId` only on a failure. The locked check stays in the handler (`LOCKED_SHORTCUT_IDS`), and a binding equal to the default deletes the override, as `KeymapSection.tsx` does. The editor and its tests do not change. The reasons `keymap_collision`, `keymap_reserved`, `keymap_locked`, `keymap_invalid`, `unknown_shortcut` and `unknown_font` join `src/lib/ctl/frontend-reasons.json` (the one list that both `runRequest.ts` and `ctl/bridge.rs:40` read; `unknown_theme` is already there), handlers raise them with `refuse(reason, message)` from `src/lib/ctl/refuse.ts`, and `frontendReasons.test.ts` fails when a handler refuses with a reason that is not in the list. The collision message embeds the other action's id because `CtlError` carries no extra fields.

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

The closing test needs FRI-688, FRI-689 and FRI-691 rows resolved, so this change builds last on the integrated branch. `linear_set_key` and `linear_clear_key` become `not_agent_facing` (legacy single-key path, superseded by workspaces: the poller reads it only when no workspace is active, so clearing it is not what an agent means). Resolution of the 103 Tauri rows that carry `Pending("FRI-690")` at HEAD `ce3eec63` (`ctl/coverage.rs`; no shortcut row is pending any more, FRI-688 resolved the ten as `Covered("ui.action")`, and FRI-689 took `search`). The 103 are the 93 Tauri rows the first plan counted after `search` left, and the ten `cross_session_*` rows FRI-688 re-tagged (the first plan counted nine: commit `03a98443` also flipped `cross_session_set_enabled` from `Covered("settings.set")` to `Pending("FRI-690")`):

- `get_cost` and `check_session_has_commits` become `session.cost` and `session.worktree-status`. `cross_session_set_enabled` returns to `Covered("settings.set")`, its state at plan time (`cross_session.enabled` is on the allowlist with its side-effect route). `list_pinned_notes` and `list_workspace_default_pins` are both `Covered("obsidian.pins")`, one command that takes `session_id` or `workspace_id`. `cross_session_mark_seen` and `cross_session_mark_conversation_seen` are both `Covered("crosssession.mark-seen")`.
- `covered`: every row that a command above implements (table in `implementation.md`).
- `not_agent_facing`: `linear_set_key`, `linear_clear_key`, `linear_fetch_image` (returns image bytes for the webview; images are links in `linear.issue` text), `scratchpad_cleanup_tmps`. The existing human-only rows (`obsidian_open_uri`, `browser_register_shortcuts`) stay. FRI-691 phase 1 adds its own 13 `NotAgentFacing` rows and no `Pending` row.
- `frozen`: none new.

The existing locked test `coverage_sessions_tests::the_cross_session_commands_move_to_fri_690` asserts every `cross_session_*` row is `Pending("FRI-690")`; it cannot hold once the rows resolve, so the Red step rewrites it as `the_cross_session_commands_are_resolved` (rows are `Covered`) and records the ruling in the handoff evidence, as FRI-689 did for its own coverage tests.

`ledger_has_no_pending_entries` lists the names that remain.

### D15. Mutations refresh the open UI

The Tauri commands rely on the frontend updating itself after `invoke` (for example `stores/linear.ts` for bind state), so a backend-only ctl call would leave the panel stale. Every successful Linear mutation (not only bind and close-out: `set-state`, `set-assignee`, `set-cycle`, `mark-duplicate`, `comment`, workspace add, remove and set-active, `select-teams`) emits the `linear` domain, because those Tauri commands emit nothing and the panel relies on a frontend overlay the ctl path does not set; the domain also triggers `linear:changed` (`stores/linear.ts:961`) so the panel does not wait for the poll (45 s by default, up to 86 400 s). Each mutation emits FRI-689's `ctl:domain-changed {domain}` through `git_files::emit_domain(host, domain, session_id, workspace_id, extra)` (`commands/git_files/mod.rs:147`), and the frontend side is two files: `src/lib/ctl/domainRefresh.ts` (`RefreshDomain`, `RefreshAction`, the pure `refreshPlan(event)`) gains the domains `linear`, `vault-pins` and `scratchpad` with their actions, and `src/lib/ctl/domainRefreshRunner.ts` (`run(store, action)`, applied by `bridge.ts:53`) gains the matching cases. The runner for `linear` re-reads the mirror through the existing `linear:changed` path instead of a second fetch. `crosssession.mark-seen` emits `crossmsg:human-seen` (listened in `stores/crossSession.ts`). A failed command emits nothing.

`ScratchpadEditor.tsx` builds its CodeMirror view once from the initial content and autosaves its buffer after 300 ms, and the `scratchpad:tab-changed` listener only updates an atom. Nothing pushes a disk change into an open view, so a ctl write to a note that has a mounted editor would be overwritten by the next autosave. The simple, correct rule: `scratchpad.write` asks the internal frontend row `scratchpad.editors` (the tab ids with a mounted editor) and returns `note_open` for a mounted tab and `note_dirty` for a tab with unsaved edits. Scratchpad tabs are not FRI-688 tabs (`tab.close` acts on main-panel document tabs), and only the active tab of an open scratchpad panel is mounted, so the hint says to switch tab or close the panel and never suggests closing a tab. Only `frontend_unavailable` lets the check pass; `frontend_timeout` refuses, because the window is alive. The one behavior that makes the write land: a ctl write does NOT record `own_writes` (`scratchpad/commands.rs:124` does for the Tauri command, and `watcher.rs:132` then suppresses the event), so the watcher emits `scratchpad:tab-changed` and the listener (`stores/scratchpad.ts:296-310`) refreshes the clean cached buffer even when the panel is unmounted; `loadTabContentIfNeeded` returns early on a cached buffer, so without the refresh a reopened editor would mount stale text and autosave it over the agent's write. A tab opened between the check and the write mounts after the watcher refresh. `scratchpad.cleanup` is not exposed: `scratchpad_cleanup_tmps` deletes `.scratch-*.md.tmp` files, runs at startup, and at any time could delete the temporary file of a write in flight; closed tabs live in `.trash/` and `purge.rs` handles them.

### D16. `browser.kill-port` re-checks its target

The precheck first refuses the app's own dev server port (phase 1 plan: `browser_webview_app_port`, the `devUrl` port in a dev build, `None` in a release build; reached through `AppPort::app_port()`), because in `pnpm tauri dev` that port is owned by the vite process, which is not the Nergal process and not in the caller's tree, and killing it would blank the app the user is looking at. It then resolves the owner (pid and `platform_proc::start_time_of(pid)` at `platform_proc.rs:646`, or the container) and returns it as `PrecheckOutcome.pin`, with the label, project, pid or container and port as `details`. After Allow the executor resolves again and returns `target_changed`, signalling nothing, when the pid or start time differs or the owner became protected (Nergal's own process or the caller's tree). `kill_port` also runs `docker stop`, so the container id is part of the pin.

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

## Revision 1: Re-validation after FRI-687, FRI-688 and FRI-689 (2026-12-15)

The plan was written at `b6d83ff0` against the designs of the siblings. FRI-687, FRI-688 and FRI-689 are now built (HEAD `ce3eec63`), FRI-691 phase 1 is planned and not built. The intent is unchanged. What changed:

- **R1. The whole-text dialog block exists.** FRI-688 built `DetailLine.block` (`ctl/host.rs:23-33`), its rendering (`src/lib/ctl/bridge.ts:30`) and `common::full_text_detail`. D5 drops `ConfirmPrompt.full_text`, the `bridge.ts` edit and `bridgeConfirmBody.test.ts`. What stays new is `redact::visible_multiline` and `common::multiline_detail`, because `full_text_detail` escapes line breaks and every non-ASCII character (`redact::strict`).
- **R2. Masking is a pre-transform, not an edit of `confirm_args`.** `confirm_args(args)` takes no command and eleven locked tests call it. D5 adds `redact::mask_for_dialog` and `confirm_args_for(command, args)`; `looks_secret` becomes `pub(crate)`.
- **R3. One precheck variant with the command name.** `Precheck` is `Copy`, `PrecheckOutcome` has five fields (`force_destructive`, `details`, `pin_session`, `pin_agent`, `pin`), and the dispatch hook is `dispatch(name, ctx, caller, args, pin, confirmed)`. D4 and D1 use `Precheck::Integration(&'static str)`, `commands::check_args` for the 20 000-character cap, and `registry::ALL` chaining `integrations::rows()`.
- **R4. No settings validator hook.** `default_agent` is already checked by `check_default_agent` (`ctl/mod.rs:680`) and answers `invalid_args`, pinned by a locked test. D8 keeps that reason and drops `ValidateCtx`, the `unknown_agent` reason for `settings.set` and the `validate` field. `agent.override-set` still returns `unknown_agent` for its own argument. The leaf-classification test already exists (`settings_tests.rs:178`).
- **R5. Confinement is built.** `ctl/confine.rs` exists with `resolve_confined_with`, `protected_roots_from` and `ConfinementDirs`; D7 no longer has a "create it if absent" branch, and names the helpers that the first plan invented (`deny_protected`, `deny_home_dotfile`) as not existing. Vault writes use `fs_guard::write_no_follow`.
- **R6. The schema validator has `maxLength` (bytes).** It does not replace the character caps of D5, which stay in `check_args`.
- **R7. The ledger is 103 rows, not 102.** The first plan missed `cross_session_set_enabled`, which FRI-688 re-tagged by prefix (D14). No shortcut row is pending. Two locked tests need a ruling: `coverage_sessions_tests::the_cross_session_commands_move_to_fri_690` (rewritten) and `handlers.test.ts` `EXPECTED` (ten names added, additive, as FRI-689 did). `settings_tests.rs` only asserts `not_settable` for the redirected keys, not their hints, so the new hints change no locked assertion.
- **R8. `linear.send-issue` goes through the `session.send` core.** FRI-688 moved prompt delivery to `session_ops::send` (`wake_with_hold`, `draft_clean`, the in-flight mark, `not_ready`, the delete-grace refusal). The Tauri command still uses `pty::paste_and_submit_settled` for the panel. The ctl command composes the block and calls `session_ops::send`, so it inherits every rule that FRI-688 reviewed; `linear.reinject` stays an unsubmitted paste (`pty::paste_to_session`, `pty.rs:3101`).
- **R9. Frontend reason list and refresh runner.** The pass-through reasons are in `src/lib/ctl/frontend-reasons.json` (read by `runRequest.ts` and by `ctl/bridge.rs`), and the refresh is split into `domainRefresh.ts` (pure plan) and `domainRefreshRunner.ts` (effects). D9 and D15 name them. The claim that a Rust test keeps `frontend-commands.json` equal to the registry's frontend rows was wrong (only `handlers.test.ts` checks the file against the handlers); the plan adds that Rust test.
- **R10. Browser ports share phase 1's dev-port filter.** Phase 1 (`browser-child-webview`, Revision 1) hides the `devUrl` port from the ports chips through `browser_webview_app_port` and leaves the decision for `browser.ports` and `browser.port-info` to this change. Decision: both hide the same port (dev builds only), through `AppPort::app_port()`, so the agent's list matches the panel; `browser.port-info` on that port answers `port_not_found`; and `browser.kill-port` refuses it with `port_protected` because in a dev build vite, not Nergal, owns it. The helper is a phase 1 plan symbol: the first task of that group re-reads the built `browser_webview` module and, if the helper is absent, adds the same one-line `devUrl` lookup in `AppPort` and lets phase 1 reuse it.
- **R11. The agent skill and the MCP `ctl` description name the new domains.** `resources/agent-skill/nergal/SKILL.md` (frontmatter `description`) and the tool description at `mcp/mod.rs:615` list sessions, workspaces, layout and settings only; an agent that never reads `help` would not try Linear, Obsidian or the scratchpad. Both get one clause; the tool list stays at 35.
- **R12. Sizing.** The change is XL (102 commands, three specs plus the ledger, backend, frontend and a security-sensitive Linear change). The three sub-issues of `tasks.md` (core and small domains; scratchpad, summaries, Obsidian and cross-session; Linear and ledger closure) are each L or smaller. The closing ledger test is the last task of the third.

Decisions made in this revision that the user did not settle (reversible, flagged in the B0 report): R4 (keep `invalid_args`), R8 (`session.send` core for `linear.send-issue`), R10 (hide and protect the dev port), R11 (skill and tool description text), the `obsidian.pins` merge of two Tauri rows, and `cross_session_set_enabled` covered by `settings.set`.


## Revision 2: Review round 1 of FRI-700 (2026-12-16)

The two reviews of the core slice changed these decisions; each is reversible.

- `keymap.set` is `Depends`, not `Never`. Rebinding an action that has a rule other than `Never` in the `ui.action` table (`ui_actions::guarded_by_rule`) asks once with free mode off, because an agent could otherwise move `push-session`, `complete-merge` or `clear-completed-tasks` onto keys the user presses by habit, which turns a command that asks into one that does not. Alternative: keep it `Never` and rely on the user noticing the new binding in Settings. Rejected: the user decided (2026-12-16) that a rebind of a guarded action costs one click. Rebinding a harmless action stays dialog-free. The dialog payload already shows `action` and `keys` through `confirm_args_for`.
- `settings.set` validates type, range and enum in a precheck (`settings::validate`, wired as `Precheck::Integration("settings.set")`) so an invalid value shows no dialog and does not spend the destructive cooldown. The executor validates again because the config can change during the dialog.
- `updater.download` pins `{name, url, size}` of the asset the dialog showed and compares it in the executor, as `browser.kill-port` does with its owner; a concurrent `updater.check` yields `target_changed`.
- `system.diagnostics` reads only the last 262144 bytes of the log (`updater::read_log_tail_capped`), dropping the line the cap may have cut.
- `redact::is_unsafe_char` covers the Unicode `Cf` category and the default-ignorable code points through an explicit range table (no new dependency), and `mask_text` builds its patterns from one name pattern so quoted, escaped, separator-less and multi-word forms share it.
- Open: the keymap and custom-theme frontend handlers still build their write from the Settings draft (`configAtom`) instead of the on-disk baseline (`configBaselineAtom`). The fix is a baseline read plus the same key change applied to the draft, but the locked tests `keymapHandlers.test.ts` and `appearanceHandlers.test.ts` seed only `configAtom`, so the fix waits for their helpers to seed the baseline too.

## Revision 3: `app.restart` (walk finding, 2026-12-17)

The Claude checklist on the installed deb showed that no ctl command closes or restarts Nergal, and the user expects an agent to be able to (decision 2026-12-17: add it to this batch). Restarting from a shell (`pkill` and a new process) would end every live PTY session without any dialog, so the command goes through the registry with rule `always`: the user sees how many live sessions end, and free mode skips the dialog like every other `always` command (`session.delete` is the precedent). It reuses the updater's restart path: `@tauri-apps/plugin-process` `relaunch()` calls `AppHandle::request_restart`, which raises `ExitRequested` and `Exit` before the new process starts, so the startup cleanup of the log lock (`lib.rs` `retry_log_redirect_in_background`) already handles the overlap. The executor returns first and a thread calls `request_restart` 1 second later, because `Record::write` stores the activity row right after the executor returns and the result still has to reach the socket. The port method lives on `AppPort` so the fake counts requests and the headless `NoopPorts` refuses.

## Revision 4: A restart runs the window-close cleanup (verify finding, 2026-12-19)

The verify of Revision 3 (finding VER8-1, nit VER8-2) found that `app.restart` skipped the cleanup a window close runs. `AppHandle::request_restart` emits `RunEvent::ExitRequested` and `RunEvent::Exit`, never `WindowEvent::CloseRequested`, and the builder had no run-event callback. So a restart left the docker compose stacks running, skipped `pty.shutdown_all()` (BUG-06) and the Obsidian close markers, and lost a session delete still inside its Undo window (BUG-28). The updater's "Relaunch" button has the same gap: `tauri-plugin-process` restarts through the same `request_restart`.

Decisions:
1. **Cleanup on the exit request.** The body of the window-close handler moves to one `shutdown_cleanup(app)`, guarded so it runs once per process. The window-close handler and a new `RunEvent::ExitRequested` callback both call it, so `app.restart`, the updater relaunch and a plain close share it.
   - Alternative: call the cleanup inside `request_restart` of the ctl port. Rejected: the updater relaunch would still skip it.
2. **Frontend save before the restart.** `app.restart` emits `app:before-restart`; the frontend runs the same save as its close handler (pending deletes and layout, capped at 5 seconds) and then calls `restart_ready`. The restart thread waits for that report, at least 1 second and at most 6 seconds. Only the backend thread requests the restart, so a late report cannot start a second one.
   - Alternative: let the frontend call `relaunch()` itself after saving, with a backend watchdog. Rejected: the report and the watchdog could both request a restart.
   - Alternative: keep the fixed 1 second delay. Rejected: a delete that needs more than 1 second would be lost.
3. **Relaunch button.** `handleRelaunch` awaits the same save helper before `relaunch()`.

This also settles VER8-2: the restart now waits at least 1 second and for the frontend report, so the activity row (written when the executor returns) is stored first.

```mermaid
sequenceDiagram
  participant A as agent
  participant B as backend
  participant F as frontend
  A->>B: app.restart (allowed)
  B-->>A: ok {restarting: true}
  B->>F: app:before-restart
  F->>F: save pending deletes and layout (max 5 s)
  F->>B: restart_ready
  B->>B: wait until 1 s passed (max 6 s)
  B->>B: request_restart
  B->>B: ExitRequested: shutdown_cleanup (once)
```

