Read `implementation.md` first: it holds the verified facts, the file plan, the command table and the execution order. Every test of this change runs against a temp config, an in-memory database, `FakeHost` and `FakePorts`; none reads the user's config, keyring or network. Each domain adds its rows to `integrations::REGISTRY` and its names to the 102-name list test.

## 0. Re-verify the foundation

- [ ] 0.1 After FRI-687, FRI-688, FRI-689 and FRI-691 are on the branch, re-read every "(re-verify after merge)" fact in `implementation.md` against the merged code (`CommandSpec`, `Precheck`, `registry()`, `run_call`, `dispatch`, `PrecheckOutcome`, `Precheck::SendTarget`, `confine::protected_roots`, `confirm_sentence`) and fix the plan where a symbol moved.
- [ ] 0.2 Run the ledger and list the remaining `Pending` names; compare with the table in `implementation.md` section 5 and note any row a sibling did not move.

## 1. Shared foundation: seams, masking, whole text, ports, slice

- [ ] 1.1 Seam refactor first (behavior-preserving): define `LinearApi`, `HttpFetch`, `ProcessPort`, `SecretStore` and `PathsPort` (log file, Claude and Codex settings paths via new behavior-preserving `setup::run_at`, downloads folder, Obsidian global override path, scratchpad root) in `integrations/ports.rs`; make `closure.rs` and `writeback::verify_comment_landed` take `&dyn LinearApi`; run the existing Linear tests unchanged and require them green before any new command.
- [ ] 1.2 Test (Red): execution budget — `ctl/integrations_budget_tests.rs` (tokio `start_paused`, helpers use `tokio::spawn` on the current runtime, never `tauri::async_runtime`): "Caller leaves during a network write" end to end through `execute_with_peer` with a cancelled token; "A long close-out over MCP" returns `still_running` and the effect settles; "An unanswered dialog over MCP" returns `confirmation_expired` and posts nothing; "Slow keyring does not block the loop" on the Local pool; every command declares an allowance (20, 30 or 60 s; `updater.download` is 30 s) and "Download over MCP reaches the dialog" (a 120 s budget opens the dialog, then `still_running`).
- [ ] 1.3 Test (Red): `ctl/redact_tests.rs` — `confirm_args` for `summary.set-api-key` shows `***` ("Dialog masks the key"); `args_summary` masks `api_key`; `settings.get` masks `webhook_secret`; `mask_text` turns the home directory into `~` and masks each shape (`token=abc123`, `token: abc123`, `{"api_key":"abc123"}`, `Authorization: Bearer abc123`, bare `lin_api_`, `sk-`, `ghp_`, `github_pat_` tokens); `Config::default()` has no secret-named leaf; "A long comment is shown whole" (9 000 characters in the `ctl:confirm` payload) and "An oversized text is refused" (20 001 returns `invalid_args` before the dialog) for comment, close-out comment, vault body and scratchpad replace.
- [ ] 1.4 Implement masking inside `redact::confirm_args`, `redact::mask_text`, masking of secret leaves in `settings.get` and `settings.list`, and the whole-text block (`full_text` or an uncut `details` line) with the 20 000 cap (also in free mode).
- [ ] 1.4b Test (Red): `src/lib/ctl/bridgeConfirmBody.test.ts` — `confirmBody` renders `full_text` as a scrollable `pre-wrap break-all` block after the other fields, 9 000 characters intact, and bidi, zero-width and control characters appear as `\u{...}` escapes ("Invisible characters are shown"); Rust test that `full_text` is `redact::visible` output and that `details` lines are unchanged.
- [ ] 1.4c Implement `ConfirmPrompt.full_text`, its `ctl:confirm` payload field and the `confirmBody` block in `src/lib/ctl/bridge.ts`.
- [ ] 1.4d Test (Red): `to_snake_keys` over a camelCase fixture (nested objects and arrays, user content and config values untouched) and one test that runs every read command of this change against a fixture and asserts no key has an uppercase letter ("Every read result is snake_case"). Implement `to_snake_keys` in `integrations/mod.rs`.
- [ ] 1.5 Test (Red): `ctl/commands/integrations/mod_tests.rs` — the 102 names are present, unique and match the name pattern; every schema uses only supported keywords; the `always` set equals the fourteen names of "The always set is pinned"; `read_only` commands are `never`; `dispatch` returns `None` for a foundation name.
- [ ] 1.6 Add `Precheck::Integration`, `FakePorts` and `NoopPorts` over the ports of 1.1, the `ports` field of `CtlRuntime`, `integrations/mod.rs` (`REGISTRY`, `dispatch`, `precheck`), and wire `dispatch` before the frontend fallback arm and the registry concatenation.
- [ ] 1.7 Test (Red): `src/lib/ctl/domainRefresh.test.ts` and Rust tests — "Pinning shows in the panel" (`vault-pins`), `linear` for bind, unbind, pin, unpin, closed-out, close-out, `scratchpad` for create, close, restore, set-geometry, `crosssession.mark-seen` emits `crossmsg:human-seen`, "A failure emits nothing" (valid `issue`, unknown session); extend `domainRefresh.ts`.
- [ ] 1.8 Test (Red): "A read never asks" — `linear.issues`, `obsidian.pins` and `crosssession.threads` through `execute` with free mode off raise no `confirm`.

## 2. Settings completion

- [ ] 2.1 Test (Red): `ctl/commands/settings_complete_tests.rs` — `soft_worktree_cap` 0 valid and 201 refused, `request_timeout_secs` 5 refused (lower bound 60), a nullable key leaves `value` untyped and the executor checks it, the validator reads the registered agent ids through a context argument; "Every default leaf is classified" over `Config::default()`; "Integer out of range" (`cross_session.max_hops` 500); "Enum outside its options" (`keyboard_ownership` `both`); "A formerly blocked tuning key is settable" (`summary.history_window_days` 14); "Raising a spawn limit asks"; "Turning the summary backend off does not ask" and "on asks"; "Keymap is redirected to its command"; "Unknown agent id"; the not-settable hints for `agent_overrides`, `summary.disabled_projects`, `custom_themes`, the ClickUp keys; a not-settable entry with an empty reason fails the test.
- [ ] 2.2 Extend `settable.rs` (`IntOrNull`, `range`, `safe_values`, `validate`, the keys of design D8, retyped `keyboard_ownership`, updated `NOT_SETTABLE`) and `settings.rs` (range, enum and validator checks before the write); make `settings_set_is_destructive` honor `safe_values`; add the `unknown_agent` validator for `default_agent` with a context-taking validator (`fn(&ValidateCtx, &Value)`) that reaches `ports.app.agent_ids()`.

## 3. Frontend executors: keymap, custom themes, notifications

- [ ] 3.1 Test (Red): `src/lib/keymap.test.ts` — `validateCombo` returns `kind: "collision"` with `clashId: "open-git"` for `leader g` on `open-files`; `kind: "invalid"` for a bare `g` global; `kind: "reserved"` for `ctrl+alt+t`; `reason` strings are unchanged from today; a valid combo still returns exactly `{ ok: true }` so `stores/terminalFindShortcut.test.ts:63` passes unchanged.
- [ ] 3.2 Extend `validateCombo` with `kind` and `clashId` on failure only; `KeymapSection.tsx` keeps reading `reason`.
- [ ] 3.3 Test (Red): `src/lib/ctl/keymapHandlers.test.ts` — "Collision names the other action", "Valid override saves" (saves only `keymap_overrides`), "Locked action" (checked in the handler through `LOCKED_SHORTCUT_IDS`), "Setting the default removes the override", "A non-canonical binding is stored canonically" and "A non-canonical default still removes the override" (through `comboSignature`), "Reserved combo", "Unknown action", "Reset one", `keymap.reset-all` saves `{}`; `keymap.list` rows carry `locked` and `overridden`.
- [ ] 3.3b Test (Red): `src/components/settings/KeymapSection.test.tsx` (or the existing editor test) — the keyboard-shortcuts editor scenarios "Editor and command agree on a collision", "Editor and command agree on a bare global key", "Locked shortcut" (no Rebind button) and "A binding equal to the default removes the override".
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
- [ ] 4.5 Test (Red): `hooks_tests.rs` — "Setup asks" (Claude Code settings path from `PathsPort` pointing at a temp file, unchanged until Allow), "Status does not ask", codex setup asks.
- [ ] 4.6 Implement `hooks.status`, `hooks.setup`, `hooks.setup-codex` (setup on the Local pool).
- [ ] 4.7 Test (Red): `updater_tests.rs` — "Download needs a checked asset", "Download asks" (no byte before Allow, `FakePorts` counts requests), "Download over MCP reaches the dialog", "Diagnostics hide the home directory" (log injected through `PathsPort`), "Diagnostics mask secrets", "Unknown provider", `provider.status` for `claude` returns the parsed detail from a scripted response.
- [ ] 4.8 Implement `updater.*`, `system.health`, `system.diagnostics`, `provider.status` with the asset memory in `AppPort`; network through the `HttpFetch` port on the Network pool with the existing client timeouts and the 120 s allowance for the download.
- [ ] 4.9 Test (Red): `browser_tests.rs` (fake `ProcessPort`) — "Reject a script scheme", "Kill asks first" (dialog details show label, project, pid and port), "Kill a dev server" (SIGTERM through a fake `kill_pid`), "the owner changed after Allow" (different pid or start time returns `target_changed`, nothing signalled), the owner became protected after Allow, container owner pinned, "Nergal's own listener is protected", caller-tree port protected, "Nothing listens".
- [ ] 4.10 Implement `browser.validate-url`, `browser.ports`, `browser.port-info`, `browser.kill-port` (`/proc` and `docker` through `ProcessPort`, owner pinned with `PrecheckOutcome.pin` and re-resolved after Allow).

## 5. Scratchpad and AI summaries

- [ ] 5.1 Test (Red): `scratchpad_tests.rs` (temp scratchpad dir) — "A write to an open note is refused" (`note_open` with the `tab.close` hint, file unchanged), "A write to a closed note works", the frontend test that `scratchpad.editors` lists exactly the mounted editors, "An append over the size limit is refused" (`invalid_args`), the frontend-unavailable path passes, "A stale hash is refused" (`tab_changed`), `read` returns `hash`, "Append does not ask", "Replace asks", "Close and restore", "Unknown tab", geometry round trip, `path` returns the active and default paths.
- [ ] 5.2 Extract cores (`scratchpad_*_core(state, ...)`), add append mode to the write core, implement the nine `scratchpad.*` commands and the internal `scratchpad.editors` frontend row (a mount registry in `ScratchpadEditor.tsx`); `scratchpad_cleanup_tmps` stays Tauri-only.
- [ ] 5.3 Test (Red): `summary_tests.rs` (fake keyring in `FakePorts`) — "The key never leaves the keyring" (`settings.get`, `activity.list` and config file checked), "Get reports only presence", "Turning summaries on asks", "Turning summaries off does not ask", "Project opt-out canonicalizes the path", "Turning summaries off keeps the rest" (merge), "Opting a project back in asks", slow keyring on the Local pool.
- [ ] 5.4 Extract `summary_*_core(handle, ...)` and implement the five `summary.*` commands; `summary.set-api-key` is `always` and masked.

## 6. Obsidian and vault rules

- [ ] 6.1 Test (Red): `vault_tests.rs` — "Vault root that contains a protected root" (root `$HOME`, target `.claude/x.md`, `path_denied`), "Traversal is refused", "Plugin settings are not notes", "Symlink out of the vault", "Vault root inside a protected root", "Plain note is readable", a `.git` component is refused, a non-`.md` file is refused.
- [ ] 6.2 Implement `integrations/vault.rs` `resolve(vault_root, path, mode)` on top of `confine::resolve_confined_with` and `ctl::confine::protected_roots` (create `confine.rs` per FRI-689 D5 only if absent).
- [ ] 6.3 Test (Red): `obsidian_tests.rs` — "Read the config", "Changing the vault root asks", "Quick capture appends in the vault", "Project note never overwrites", "Project note never touches the config" (`no_vault`, stored config unchanged, no `suggested_layout` argument), "Folder fields accept folders", "A relative search subdir with dot-dot is refused", "A stored value outside the vault does not block an unrelated change", "The vault root changes during the dialog" (executor check), the Obsidian global override path points at nothing in every test, "Pin outside the vault", unknown config field rejected, "Config-set merges", "A session log path outside the vault is refused", "A dot-dot escape is refused", every absolute path field checked, dialog details list the path fields, `obsidian.templates` rewatches once, `obsidian.reinject-note` pastes without Enter.
- [ ] 6.4 Extract the obsidian cores from `commands/obsidian.rs` and `pty.rs:2609` and implement the fourteen `obsidian.*` commands over `vault::resolve`.

## 7. Cross-session

- [ ] 7.1 Test (Red): `crosssession_tests.rs` — "Read all conversations", "MCP stays scoped" (calls the MCP `list_threads`), "Mark seen leaves the agent delivery alone", "Clear asks", "External caller cannot send", "Send respects the switch", "Send keeps the hop cap", and the `crossmsg:threads-deleted` event after a clear ("Clearing through ctl is announced to the UI").
- [ ] 7.2 Extract cores of the nine Tauri commands (`&Database` and a delivery handle), implement the nine `crosssession.*` commands, route `send` through `send_to_session`, and update the comment above `cross_session_clear_conversations`.

## 8. Linear

- [ ] 8.1 Test (Red): `mirror_resolve_tests.rs` — `resolve_issue_id` by identifier (case-insensitive), by id, and `unknown_issue` ("Read by identifier", "Unknown issue").
- [ ] 8.2 Implement `mirror::resolve_issue_id` and the six read commands plus `linear.states`, `linear.cycles`, `linear.closed-out` ("List is bounded").
- [ ] 8.3 Test (Red): `linear_keys_tests.rs` (`FakePorts.linear`, fake `SecretStore`) — "Add a workspace", "A plaintext fallback is reported" (`key_on_disk` and `warning`), "The key is not in the dialog, the log or the result", "The legacy key commands are not commands" (`unknown_command`), "Validate with no key", "Validate returns no email", "Removing a workspace asks", "Results are snake_case", "Sync does not ask", workspace add/remove/set-active ordering (validate, store, record).
- [ ] 8.4 Extract cores from `linear/mod.rs:146-:309` and implement the nine workspace, key and sync commands (keyring through `SecretStore`, API through `LinearApi`, both on the pools).
- [ ] 8.5 Test (Red): `linear_writes_tests.rs` — "Set the state by name", "Unknown state", "Assign to me without a viewer", "Failed write clears the provisional record", set-cycle `null`, duplicate relation created before the state, closed-out markers.
- [ ] 8.6 Extract cores from `linear/mod.rs:1076-:1357` and implement `linear.set-state`, `linear.mark-duplicate`, `linear.set-assignee`, `linear.set-cycle`, `linear.mark-closed-out`, `linear.unmark-closed-out`.
- [ ] 8.7 Test (Red): `linear_gated_tests.rs` (fake `LinearApi`) — "A comment that was posted verifies with the `posted_at` it returned", "A mention does not defeat the verify" (`comment_sent` is the sanitized text), "Close-out without a bound session" (`session_not_bound`), "External caller without a session" (`session_required`), session defaults to the caller's, "Comment asks with free mode off", "Allow posts once" (result holds `"comment":{"status":"posted"}` and `posted_at`), "Deny posts nothing", "Free mode runs without a dialog", "Close out unbinds and marks" (order state, comment, close-out), "Blank comment never opens a dialog", "Uncertain comment can be verified", "The human path still needs a token", "Agent control off blocks the write", and that no result or log row contains a token.
- [ ] 8.8 Add `closure::comment_core` and `closure::close_out_core` (token issued and spent inside; `GatedTokenStore` methods `pub(super)`), implement `linear.comment`, `linear.close-out` (both return `posted_at`, the core's `now_secs`), `linear.verify-comment`, the precheck validations, and the `confirm_sentence` that says the call posts under the user's account.
- [ ] 8.9 Test (Red): `linear_prompts_tests.rs` — "Send an issue to a ready session", "Target is busy", "Send into a bypassed session asks", "Reinject does not submit", "Spawn a worktree with an issue", "Spawn with an escalation input asks", bind/unbind/pin/unpin round trips, the composed block is sanitized.
- [ ] 8.10 Implement `linear.bind`, `unbind`, `pin`, `unpin`, `compose-prompt`, `reinject`, `send-issue` (precheck `SendTarget`) and `spawn-worktree` over the `session.create-worktree` core.
- [ ] 8.11 Test (Red): `linear_vault_tests.rs` — "Vault commands do not consult the mirror" (a note whose issue the mirror does not list reads and writes), "A concurrent edit is not overwritten" (`note_changed`), "A project directory that escapes the vault" (`path_denied`), list returns `project_dir` and `hash`, "Write the body of a vault note" (frontmatter intact), "Live issues are not writable through the vault", vault list and read return paths inside the vault.
- [ ] 8.12 Implement `linear.vault-list`, `vault-read`, `vault-write` over `vault::resolve`.

## 9. Ledger closure and docs

- [ ] 9.1 Test (Red): `coverage_tests.rs` — `ledger_has_no_pending_entries` ("No entry is pending", "The closed ledger passes"), `not_agent_facing_reasons_are_meaningful` ("A reason is required"), every `Covered` name exists in the registry, one entry per handler.
- [ ] 9.2 Resolve every `Pending("FRI-690")` row per `implementation.md` section 5 (`Covered`, `NotAgentFacing` for `scratchpad_cleanup_tmps`, `linear_fetch_image`, `linear_set_key` and `linear_clear_key`), re-check the ten shortcut rows, and move `search` only if FRI-689 has not.
- [ ] 9.3 Update `docs/architecture.md` (integrations slice, ports, masking) and `docs/shortcuts.md` (one note on `keymap.set`).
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
