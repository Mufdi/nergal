## Context

FRI-687 gave agents `nergal ctl`, the switches, the confirmation dialog, the activity log and 14 commands (facts below marked "re-verify after merge" because a review fixer is still editing `src-tauri/src/ctl/`). FRI-688, FRI-689 and FRI-691 add sessions and layout, git and files, and browser tools. This change covers what is left: Linear, Obsidian, scratchpad, summaries, agents, hooks, updater, provider status, remaining browser panel commands, cross-session history, keymap, custom themes, notification history, and the settings that `settings.set` still refuses. It then closes the coverage ledger.

Constraints:

- The registry is data in `ctl/registry.rs`; `ctl::execute` runs schema validation, `authorize::decide`, an optional precheck, the dialog, then `dispatch` (re-verify after merge). FRI-689 turns the registry into a `LazyLock<Vec<CommandSpec>>` over per-change slices, each with a `dispatch(name, ctx, caller, args, authorized)` hook. This change follows that shape with `commands::integrations::REGISTRY` and `dispatch`.
- The schema validator supports only `type, enum, required, properties, additionalProperties, minimum, maximum, items, description, default`. Length limits and cross-field checks cannot live in schemas.
- MCP: this change adds no MCP tool. Every command is reachable through the one generic `ctl` tool of FRI-688. That tool is annotated `destructiveHint:false, openWorldHint:false` because Codex refuses other hints under `--ask-for-approval never`; the destructive gate is the ctl dialog, not the tool hint. Codex's sandbox blocks the Unix socket for `nergal ctl`, so Codex reaches these commands through the MCP tool only. Any future MCP-facing surface of FRI-690 follows the same annotations.
- Config is read from disk on each call. Writes go through `ConfigHandle::update`, which emits `config:changed` (FRI-687).
- Product rules: UI copy English, comments WHY-only, no `unwrap`/`expect` outside tests, ClickUp frozen.

## Goals / Non-Goals

Goals: 105 commands with a destructive rule each; every non-frozen config leaf classified; secrets never shown; started effects finish; `Pending` ledger empty and tested.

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
  CORE --> EF["ctl::effect::run<br/>dedicated worker, finishes"]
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

- Alternative: add everything to `registry.rs` and the `match` in `ctl/mod.rs`. Rejected: 105 rows would collide with FRI-688 and FRI-689 on every rebase.
- Alternative: macro-generated command tables. Rejected: the rows differ too much (schema, rule, executor) and a macro hides them from review.

### D2. Cores take ports, not `tauri::State`

Most Tauri commands here need `State<SharedDb>` and an `AppHandle`. Each command is split into `*_core(deps, args)` and a thin Tauri wrapper, as FRI-687 did with `approve_worktree_core`. `deps` is `ctx.db` plus a small port trait per side-effect family: `LinearPort` (build client from the stored key, restart the poller, publish sync state, token store, writeback registry), `PtyPort` (paste, paste-and-submit, readiness), `AppPort` (emit, updater cache, scratchpad state, watcher rebuild). `CtlRuntime` gains one field `ports: Arc<IntegrationPorts>`; production fills it from `AppHandle`, tests use `FakePorts` that records calls and returns scripted API answers. No Red test touches a real network, keyring or `/proc`.

- Alternative: reach the `AppHandle` from `CtlHost` and call `app.state::<T>()` in executors. Rejected: tests then need a Tauri app; FRI-687 chose a fake host for that reason.
- Alternative: one fat trait added to `CtlHost`. Rejected: three sibling changes also extend it.

### D3. Linear comment and close-out spend the token internally

The three token commands stay GUI-only. `linear.comment` and `linear.close-out` call the same functions the Tauri commands call: validate and sanitize, `store.issue(...)`, then the execute body with the returned token. The token string never leaves the core. Rule `always`: with free mode off the dialog replaces the human step (user decision 2026-12-13), with free mode on it runs. The write order stays state, comment, local close-out. The result carries the per-half outcomes; `uncertain` comment outcomes point at `linear.verify-comment`.

`linear.set-state`, `linear.set-assignee`, `linear.set-cycle`, `linear.mark-duplicate` and the closed-out markers are not token-gated today ("reversible, un-token-gated" in `linear/mod.rs`), so they stay `never`. Treating them as destructive would add dialogs the human flow does not have.

- Alternative: expose `linear.request-token` and `linear.execute-write` and let the agent pass tokens. Rejected: the token is a human-confirmation artifact; an agent holding it proves nothing.
- Alternative: keep the token flow and add a second dialog. Rejected by the user: one click, not two.
- Alternative: make every Linear write destructive. Rejected: noisy and unlike the UI.

### D4. One precheck variant for cheap validation

`Precheck::Integration` (new variant) calls `integrations::precheck(name, ctx, args)` before the dialog. It resolves what a doomed call would fail on without network: the issue exists in the mirror, the state name resolves, the comment length and blankness, the vault path is allowed, the tab exists, the asset was listed by `updater.check`, the port is not protected, the agent id is registered. It returns `CtlError` or `Ok`, and may force a call destructive through FRI-688's `PrecheckOutcome` (used for `linear.send-issue` into a bypassed session through the `SendTarget` logic). A user never clicks Allow for a call that was going to fail.

- Alternative: validate in the executor. Rejected: the dialog would already have asked.
- Alternative: a `Precheck` variant per command. Rejected: the enum would grow by 30.

### D5. Secrets: mask in the dialog, the log, the output

FRI-687 masks `args_summary` for the activity log but builds the dialog text with `to_string_pretty(args)` unmasked (re-verify after merge). This change adds `redact::pretty_args(command, args)`, shared by the dialog, and applies the same `looks_secret` rule. Argument names are `api_key` everywhere a key is passed, so the segment rule masks them. `settings.get` and `settings.list` mask any leaf whose name looks secret. The API keys live in the keyring and never in `Config`; a test over `Config::default()` keeps it that way. `linear.validate-key` returns the viewer id and name only: the email would reach a model provider.

`system.diagnostics` reuses the Settings bundle, then runs `redact::mask_text`: the home directory becomes `~`, and `name=value` pairs with a secret-looking name become `name=***`.

- Alternative: trust that no secret reaches the dialog because the UI never types one. Rejected: ctl is the new path that does.
- Alternative: drop the log tail from diagnostics. Rejected: it is the useful part for a bug report.

### D6. Started effects finish: `ctl/effect.rs`

`effect::run(f) -> Result<T, CtlError>` runs a blocking closure on a dedicated thread (the pattern of `run_blocking_effect` in `mcp/mod.rs`, which cannot be reused as is because it returns a JSON-RPC response) and awaits a oneshot. `effect::run_async(fut)` spawns on the Tauri runtime and awaits its handle. Neither is cancelled when the awaiting task is dropped, so a caller that leaves cannot abandon a half-written keyring entry or a posted-but-unrecorded comment. Network calls carry their own client timeouts (15 s for the update check, 10 s for provider status, 120 s for the download, the Linear client's own). Keyring calls (D-Bus) always go through `effect::run`.

- Alternative: `spawn_blocking`. Rejected for the keyring and the download: they can run long and must not hold a blocking-pool slot; the same reason `run_blocking_effect` is a thread.
- Alternative: race the executor against the caller's close watch. Rejected: that is exactly the abandonment the rule forbids once the effect started. Cancellation applies only while the dialog is open.

### D7. Vault access rules

Vault paths come from the agent. `integrations::vault::resolve(vault_root, path, mode)` canonicalizes both, requires containment, extension `.md`, no `.obsidian` or `.git` component, no symlink escape, and that the canonical vault root is not inside a protected root. The protected-root list is FRI-689's `ctl/confine.rs::protected_roots()`. Because this change builds last, it calls that function; if the sibling has not landed, the first task creates `confine.rs` with the same signature and FRI-689 rebases. The Tauri commands keep their weaker `read_note_guarded` (the user's own panel).

`obsidian.config-set` is `always` because moving `vault_root` moves every other vault command's sandbox. `obsidian.create-project-note` and `obsidian.quick-capture` stay `never` because they only create or append inside the vault and never overwrite; a test proves the non-overwrite.

- Alternative: reuse `read_note_guarded` for agents. Rejected: it reads any file under the root, including plugin data, and trusts the configured root.
- Alternative: make every vault write destructive. Rejected: append-only capture is the feature.

### D8. Settings allowlist completion

`SettableKey` gains `range: Option<(i64, i64)>`, `safe_values: &'static [&'static str]` and `validate: Option<fn(&Value) -> Result<(), CtlError>>`; `SettableKind` gains `IntOrNull`. New settable keys: `linear_poll_interval_secs` (null or 10..=86400), `linear_active_window_days` (null or 0..=3650), `linear_hidden_states`, `linear_collapsed_groups` (string lists), `summary.backend` (enum `off|agent_cli|api_key`, safe value `off`), `summary.api_model`, `summary.history_window_days` (0..=365), `cross_session.max_hops` (1..=20), `cross_session.deadline_secs` (60..=604800), `agent_spawned_worktrees.max_pending_per_session` (1..=50), `agent_spawned_worktrees.request_timeout_secs` (10..=86400). `keyboard_ownership` becomes the enum `nergal|agent`. `default_agent` gets a validator. The four limit keys and `soft_worktree_cap` (range 1..=200) are destructive because raising them widens what agents can spawn or how long loops run. The bounds are this plan's choice; the poller floor of 10 s is existing behavior.

`NOT_SETTABLE` keeps `agent_control`, `theme_mode`, `custom_themes`, `keymap_overrides`, `agent_overrides`, `summary.disabled_projects` and the ClickUp keys, each with a hint naming its command. The completeness test flattens `Config::default()` and requires every leaf (or an ancestor) to be in one list, and every not-settable entry to have a reason.

- Alternative: make every leaf settable and drop `NOT_SETTABLE`. Rejected: whole-object writes of `summary` and `agent_control` bypass the switch rules.
- Alternative: leave the tuning keys to Settings. Rejected: "absolutely all".

### D9. Keymap, custom themes and notification history run in the frontend

These are Jotai or `configAtom` state with rules that live in TypeScript (`validateCombo`, curated fonts, the toast history). They get frontend executors like `theme.set`, saving only the keys they change through `save_config`. `validateCombo` returns `{ok, kind, reason, clashId?}` instead of only a reason; `KeymapSection.tsx` reads `reason` as before, so the editor does not change. `runRequest.ts` passes through `keymap_collision`, `keymap_reserved`, `keymap_locked`, `keymap_invalid`, `unknown_shortcut`, `unknown_font` and `unknown_theme`. The collision message embeds the other action's id because `CtlError` carries no extra fields.

- Alternative: port the validator to Rust. Rejected: two copies of the reserved list and the chord rules would drift.
- Alternative: keep `keymap_overrides` out of ctl. Rejected: the split names it and the spec of FRI-687 promised the redirect.

### D10. Custom themes take font ids, not stacks

`theme.custom-create` accepts font option ids from `INTERFACE_FONTS`, `TERMINAL_FONTS` and `MARKDOWN_FONTS` and maps them to stacks in the handler. A raw stack is a CSS injection path (it lands in a style variable). `primary` must match `#rrggbb`. `theme.custom-delete` is `always` because a custom theme cannot be recreated from its id.

### D11. Cross-session: full history through ctl, scoped through MCP

The history panel reads all threads, so the ctl reads return all threads. That is more than `list_threads`, which is scoped to the caller. The user asked for all of Nergal; the data is the user's own and the reads are logged. `crosssession.clear` is `always`. The existing code comment on `cross_session_clear_conversations` says an agent must never delete history; it stays true for MCP tools, and the task updates the comment to say ctl asks first. `crosssession.send` calls the `send_to_session` core as the caller's session, so the switch, hop cap and dedup stay.

- Alternative: scope ctl reads to the caller. Rejected: then `crosssession.conversations` would differ from the panel the user sees.
- Alternative: no `crosssession.send`. Rejected: the split lists "enviar mensaje".

### D12. Updater: asset names, not URLs

`updater.download` takes an asset name that the last `updater.check` returned. The backend keeps that listing in memory and resolves the URL itself, and the existing github host allow-list still applies. The download is `always` because it fetches an installer to disk; installing stays human-only. `get_install_source`, `reveal_in_downloads` and `open_log_file` stay `not_agent_facing`.

- Alternative: accept a URL with the existing allow-list. Rejected: it widens the surface for no gain.
- Alternative: `never`. Rejected: a downloaded installer is what a prompt-injected agent would stage.

### D13. `session.cost` reads by session

`get_cost` takes a transcript path from the webview. The ctl command takes a session id and reads the path from the database, so an agent cannot ask Nergal to parse an arbitrary file.

### D14. The ledger closes, in a fixed order

The closing test needs FRI-688, FRI-689 and FRI-691 rows resolved, so this change builds last on the integrated branch. Resolution of the 94 Tauri rows tagged FRI-690 and the 9 `cross_session_*` rows re-tagged by FRI-688:

- `search` moves to FRI-689 (its design D11). `get_cost` and `check_session_has_commits` become `session.cost` and `session.worktree-status`.
- `covered`: every row that a command above implements (table in `implementation.md`).
- `not_agent_facing`: `linear_fetch_image` (returns image bytes for the webview; images are links in `linear.issue` text), `obsidian_open_uri`-style human-only rows already present, and the FRI-691 rows it adds.
- `frozen`: none new.
- Shortcut rows still tagged FRI-690 after FRI-688 should be `covered("ui.action")` already; a task re-checks and resolves any leftover.

`ledger_has_no_pending_entries` lists the names that remain.

## Risks / Trade-offs

- [105 public commands inflate `help --json`] -> The listing is read once per session. Open question: a `domain` filter on `help`.
- [`linear.comment` posts as the user] -> The dialog shows the full text; the log keeps 80 characters; the confirmation `why` says it posts under the user's account.
- [Free mode removes every dialog, so an agent can comment, clear history, kill ports, install hooks] -> Stated trade-off of free mode; the log and toast remain.
- [Cross-session reads expose all sessions' messages to any agent with agent control] -> Logged; scoped MCP tools unchanged.
- [Hook install rewrites another program's settings] -> `always`; reuses the existing idempotent setup.
- [`kill_port` can stop a Docker container] -> `always`; refuses the app's own port and the caller's process tree.
- [Config bounds are my choice] -> Data in one table, asserted by tests; adjust in review.
- [Shared files (`registry.rs`, `coverage.rs`, `redact.rs`, `ctl/mod.rs`) conflict with three siblings] -> Append-only edits, built last, named in `implementation.md`.
- [A key stored through `linear.add-workspace` is validated over the network] -> Runs through `effect::run_async`; failure leaves no half workspace (the Tauri command already orders validate, store, record).

## Migration Plan

No data migration and no new table. Rollback is `git revert`: the Tauri commands are unchanged, so the UI keeps working.

## Open Questions

1. Should `help` take a `domain` filter to keep the listing small?
2. Should `updater.download` be `never`? The plan says `always`.
3. Should `linear.mark-duplicate` ask? The plan says no (same class as `set-state`).
4. Are the new config bounds acceptable?
