Read `implementation.md` first: it holds the verified facts, the file plan, the command table and the execution order. Every test of this change runs against a temp config, an in-memory database, `FakeHost` and `FakePorts`; none reads the user's config, keyring or network. Each domain adds its rows to `integrations::REGISTRY` and its names to the 105-name list test.

## 0. Re-verify the foundation

- [ ] 0.1 After FRI-687, FRI-688, FRI-689 and FRI-691 are on the branch, re-read every "(re-verify after merge)" fact in `implementation.md` against the merged code (`CommandSpec`, `Precheck`, `registry()`, `run_call`, `dispatch`, `PrecheckOutcome`, `Precheck::SendTarget`, `confine::protected_roots`, `confirm_sentence`) and fix the plan where a symbol moved.
- [ ] 0.2 Run the ledger and list the remaining `Pending` names; compare with the table in `implementation.md` section 5 and note any row a sibling did not move.

## 1. Shared foundation: effects, masking, ports, slice

- [ ] 1.1 Test (Red): `ctl/effect_tests.rs` (tokio `start_paused`) — `run` finishes its closure after the awaiting future is dropped ("Caller leaves during a network write"); `run_async` likewise; a slow closure does not block a concurrent `help` call ("Slow keyring does not block the loop").
- [ ] 1.2 Implement `ctl/effect.rs` (`run`, `run_async`) per design D6.
- [ ] 1.3 Test (Red): `ctl/redact_tests.rs` — `pretty_args("summary.set-api-key", {api_key})` shows `***` ("Dialog masks the key"); `args_summary` masks `api_key`; `settings.get` output masks a field named `webhook_secret` ("A config field with a secret name is masked"); `mask_text` turns the home directory into `~` and `token=abc123` into `token=***`; `Config::default()` has no secret-named leaf ("Default config has no secret-looking leaf").
- [ ] 1.4 Implement `redact::pretty_args` and `redact::mask_text`, mask secret leaves in `settings.get` and `settings.list`, and call `pretty_args` where `ctl/mod.rs` builds the dialog text.
- [ ] 1.5 Test (Red): `ctl/commands/integrations/mod_tests.rs` — the 105 names are present, unique and match the name pattern; every schema uses only supported keywords; the `always` set equals the seventeen names of "The always set is pinned"; `read_only` commands are `never`; `dispatch` returns `None` for a foundation name.
- [ ] 1.6 Add `Precheck::Integration`, `ctl/ports.rs` (`IntegrationPorts`, `FakePorts`, `NoopPorts`), the `ports` field of `CtlRuntime`, `integrations/mod.rs` (`REGISTRY`, `dispatch`, `precheck`), and wire `dispatch` before the frontend fallback arm and the registry concatenation.
- [ ] 1.7 Test (Red): "A read never asks" — `linear.issues`, `obsidian.pins` and `crosssession.threads` through `execute` with free mode off raise no `confirm`.

## 2. Settings completion

- [ ] 2.1 Test (Red): `ctl/commands/settings_complete_tests.rs` — "Every default leaf is classified" over `Config::default()`; "Integer out of range" (`cross_session.max_hops` 500); "Enum outside its options" (`keyboard_ownership` `both`); "A formerly blocked tuning key is settable" (`summary.history_window_days` 14); "Raising a spawn limit asks"; "Turning the summary backend off does not ask" and "on asks"; "Keymap is redirected to its command"; "Unknown agent id"; the not-settable hints for `agent_overrides`, `summary.disabled_projects`, `custom_themes`, the ClickUp keys; a not-settable entry with an empty reason fails the test.
- [ ] 2.2 Extend `settable.rs` (`IntOrNull`, `range`, `safe_values`, `validate`, the keys of design D8, retyped `keyboard_ownership`, updated `NOT_SETTABLE`) and `settings.rs` (range, enum and validator checks before the write); make `settings_set_is_destructive` honor `safe_values`; add the `unknown_agent` validator for `default_agent` through `ports.app.agent_ids()`.

## 3. Frontend executors: keymap, custom themes, notifications

- [ ] 3.1 Test (Red): `src/lib/keymap.test.ts` — `validateCombo` returns `kind: "collision"` with `clashId: "open-git"` for `leader g` on `open-files`; `kind: "invalid"` for a bare `g` global; `kind: "reserved"` for `ctrl+alt+t`; `reason` strings are unchanged from today.
- [ ] 3.2 Change `validateCombo` to return `{ok, kind, reason, clashId}`; `KeymapSection.tsx` keeps reading `reason`.
- [ ] 3.3 Test (Red): `src/lib/ctl/keymapHandlers.test.ts` — "Collision names the other action", "Valid override saves" (saves only `keymap_overrides`), "Locked action", "Reserved combo", "Unknown action", "Reset one", `keymap.reset-all` saves `{}`; `keymap.list` rows carry `locked` and `overridden`.
- [ ] 3.4 Implement `keymapHandlers.ts`, extend `runRequest.ts` passthrough reasons, add the four names to `handlers.ts` and `frontend-commands.json`.
- [ ] 3.5 Test (Red): `src/lib/ctl/appearanceHandlers.test.ts` — "Create from a built-in", "Bad color", "Raw font stack is refused", "Delete the active custom theme" (saves `custom_themes` and `theme_mode` together), every curated font id maps to a stack, update changes only the given fields.
- [ ] 3.6 Implement `appearanceHandlers.ts` and its registry rows (`theme.custom-delete` is `always`).
- [ ] 3.7 Test (Red): `src/lib/ctl/notificationHandlers.test.ts` — "Read the history" (limit 2, newest first, cap 100), "Clear".
- [ ] 3.8 Implement `notificationHandlers.ts` and rows. Rust test: the frontend-command list equals the registry's frontend rows.

## 4. Session info, agents, hooks, updater, provider, browser leftovers

- [ ] 4.1 Test (Red): `ctl/commands/integrations/session_info_tests.rs` — "Cost by session", "No path argument", "Worktree status", `unknown_session`.
- [ ] 4.2 Extract `get_cost_core(db, session_id)` and `worktree_status_core`; implement `session.cost` and `session.worktree-status`.
- [ ] 4.3 Test (Red): `agents_tests.rs` — "Override a project", "Unknown agent", "Remove an override", `agent.resolve` priority (override over default over `claude-code`), `agent.rescan` calls `ports.app.rescan` once.
- [ ] 4.4 Implement the five `agent.*` commands over extracted cores of `list_available_agents`, `refresh_agents`, `resolve_default_agent` and a `ConfigHandle` write for overrides.
- [ ] 4.5 Test (Red): `hooks_tests.rs` — "Setup asks" (Claude Code settings file unchanged until Allow, temp home), "Status does not ask", codex setup asks.
- [ ] 4.6 Implement `hooks.status`, `hooks.setup`, `hooks.setup-codex` (setup through `effect::run`).
- [ ] 4.7 Test (Red): `updater_tests.rs` — "Download needs a checked asset", "Download asks" (no byte before Allow, `FakePorts` counts requests), "Diagnostics hide the home directory", "Diagnostics mask secrets", "Unknown provider", `provider.status` for `claude` returns the parsed detail from a scripted response.
- [ ] 4.8 Implement `updater.*`, `system.health`, `system.diagnostics`, `provider.status` with the asset memory in `AppPort`; network through `effect::run_async` with the existing client timeouts.
- [ ] 4.9 Test (Red): `browser_tests.rs` — "Reject a script scheme", "Kill asks first", "Kill a dev server" (SIGTERM through a fake `kill_pid`), "Nergal's own listener is protected", caller-tree port protected, "Nothing listens".
- [ ] 4.10 Implement `browser.validate-url`, `browser.ports`, `browser.port-info`, `browser.kill-port` (`/proc` and `docker` through `effect::run`).

## 5. Scratchpad and AI summaries

- [ ] 5.1 Test (Red): `scratchpad_tests.rs` (temp scratchpad dir) — "Append does not ask", "Replace asks", "Close and restore", "Cleanup asks", "Unknown tab", geometry round trip, `path` returns the active and default paths.
- [ ] 5.2 Extract cores (`scratchpad_*_core(state, ...)`), add append mode to the write core, implement the ten `scratchpad.*` commands.
- [ ] 5.3 Test (Red): `summary_tests.rs` (fake keyring in `FakePorts`) — "The key never leaves the keyring" (`settings.get`, `activity.list` and config file checked), "Get reports only presence", "Turning summaries on asks", "Turning summaries off does not ask", "Project opt-out canonicalizes the path", slow keyring through `effect::run`.
- [ ] 5.4 Extract `summary_*_core(handle, ...)` and implement the five `summary.*` commands; `summary.set-api-key` is `always` and masked.

## 6. Obsidian and vault rules

- [ ] 6.1 Test (Red): `vault_tests.rs` — "Traversal is refused", "Plugin settings are not notes", "Symlink out of the vault", "Vault root inside a protected root", "Plain note is readable", a `.git` component is refused, a non-`.md` file is refused.
- [ ] 6.2 Implement `integrations/vault.rs` `resolve(vault_root, path, mode)` using `ctl::confine::protected_roots` (create `confine.rs` per FRI-689 D5 only if absent).
- [ ] 6.3 Test (Red): `obsidian_tests.rs` — "Read the config", "Changing the vault root asks", "Quick capture appends in the vault", "Project note never overwrites", "Pin outside the vault", unknown config field rejected, `obsidian.templates` rewatches once, `obsidian.reinject-note` pastes without Enter.
- [ ] 6.4 Extract the obsidian cores from `commands/obsidian.rs` and `pty.rs:2609` and implement the fourteen `obsidian.*` commands over `vault::resolve`.

## 7. Cross-session

- [ ] 7.1 Test (Red): `crosssession_tests.rs` — "Read all conversations", "MCP stays scoped" (calls the MCP `list_threads`), "Mark seen leaves the agent delivery alone", "Clear asks", "External caller cannot send", "Send respects the switch", "Send keeps the hop cap", and the `crossmsg:threads-deleted` event after a clear ("Clearing through ctl is announced to the UI").
- [ ] 7.2 Extract cores of the nine Tauri commands (`&Database` and a delivery handle), implement the nine `crosssession.*` commands, route `send` through `send_to_session`, and update the comment above `cross_session_clear_conversations`.

## 8. Linear

- [ ] 8.1 Test (Red): `mirror_resolve_tests.rs` — `resolve_issue_id` by identifier (case-insensitive), by id, and `unknown_issue` ("Read by identifier", "Unknown issue").
- [ ] 8.2 Implement `mirror::resolve_issue_id` and the six read commands plus `linear.states`, `linear.cycles`, `linear.closed-out` ("List is bounded").
- [ ] 8.3 Test (Red): `linear_keys_tests.rs` (`FakePorts.linear`) — "Set the key and sync", "The key is not in the dialog, the log or the result", "Validate with no key", "Validate returns no email", "Clearing the key asks", "Sync does not ask", workspace add/remove/set-active ordering (validate, store, record).
- [ ] 8.4 Extract cores from `linear/mod.rs:106-:309` and implement the eleven key, workspace and sync commands (keyring through `effect::run`, API through `effect::run_async`).
- [ ] 8.5 Test (Red): `linear_writes_tests.rs` — "Set the state by name", "Unknown state", "Assign to me without a viewer", "Failed write clears the provisional record", set-cycle `null`, duplicate relation created before the state, closed-out markers.
- [ ] 8.6 Extract cores from `linear/mod.rs:1076-:1357` and implement `linear.set-state`, `linear.mark-duplicate`, `linear.set-assignee`, `linear.set-cycle`, `linear.mark-closed-out`, `linear.unmark-closed-out`.
- [ ] 8.7 Test (Red): `linear_gated_tests.rs` — "Comment asks with free mode off", "Allow posts once", "Deny posts nothing", "Free mode runs without a dialog", "Close out unbinds and marks" (order state, comment, close-out), "Blank comment never opens a dialog", "Uncertain comment can be verified", "The human path still needs a token", "Agent control off blocks the write", and that no result or log row contains a token.
- [ ] 8.8 Add `closure::comment_core` and `closure::close_out_core` (token issued and spent inside; `GatedTokenStore` methods `pub(super)`), implement `linear.comment`, `linear.close-out`, `linear.verify-comment`, the precheck validations, and the `confirm_sentence` that says the call posts under the user's account.
- [ ] 8.9 Test (Red): `linear_prompts_tests.rs` — "Send an issue to a ready session", "Target is busy", "Send into a bypassed session asks", "Reinject does not submit", "Spawn a worktree with an issue", "Spawn with an escalation input asks", bind/unbind/pin/unpin round trips, the composed block is sanitized.
- [ ] 8.10 Implement `linear.bind`, `unbind`, `pin`, `unpin`, `compose-prompt`, `reinject`, `send-issue` (precheck `SendTarget`) and `spawn-worktree` over the `session.create-worktree` core.
- [ ] 8.11 Test (Red): `linear_vault_tests.rs` — "Write the body of a vault note" (frontmatter intact), "Live issues are not writable through the vault", vault list and read return paths inside the vault.
- [ ] 8.12 Implement `linear.vault-list`, `vault-read`, `vault-write` over `vault::resolve`.

## 9. Ledger closure and docs

- [ ] 9.1 Test (Red): `coverage_tests.rs` — `ledger_has_no_pending_entries` ("No entry is pending", "The closed ledger passes"), `not_agent_facing_reasons_are_meaningful` ("A reason is required"), every `Covered` name exists in the registry, one entry per handler.
- [ ] 9.2 Resolve every `Pending("FRI-690")` row per `implementation.md` section 5 (`Covered`, `NotAgentFacing` for `linear_fetch_image`), re-check the ten shortcut rows, and move `search` only if FRI-689 has not.
- [ ] 9.3 Update `docs/architecture.md` (integrations slice, `ctl/effect.rs`, masking) and `docs/shortcuts.md` (one note on `keymap.set`).
- [ ] 9.4 Audit added comments (`git diff -U0 <base> | grep -nE '^\+\s*(#|//|/\*|\*|\{/\*)'`); keep only WHY comments. Sweep the diff for real machine paths and for Spanish voseo in any copy.

## 10. Verification

- [ ] 10.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test && rtk proxy cargo fmt --check && cd .. && npx tsc --noEmit && pnpm test` pass.
- [ ] 10.2 `openspec validate agent-control-integrations` passes (without `--strict`).
- [ ] 10.3 Walk (installed deb, agent control on, free mode off), a few rows only:
  - `nergal ctl keymap.set action=open-files keys="leader g"` from a terminal prints `keymap_collision` naming `open-git`; Settings keymap shows no change.
  - `nergal ctl linear.comment issue=<real issue> text="walk check"` shows one dialog with the full text; Allow posts one comment, Deny posts none.
  - `nergal ctl summary.set-api-key api_key=<test value>` shows `***` in the dialog and in the Agent activity row.
  - `nergal ctl theme.custom-create base_id=v1-dark primary="#22d3ee"` adds a theme to the Appearance picker without reopening Settings.
  - `nergal ctl browser.kill-port port=<dev server port>` asks, then the dev server stops.
