## Build (FRI-700, frontend)

Built against the six locked Red files (55 tests). Full `pnpm test` is 287 files / 2572 tests green and `tsc --noEmit` is clean.

- `src/lib/keymap.ts`: `validateCombo` failures now carry `kind` (`invalid`, `reserved`, `collision`) and `clashId` (collision only). Success is still exactly `{ ok: true }` and the reason strings are unchanged. New `canonicalKeys(keys)`: modifier order ctrl, shift, alt as `eventToKeys` emits it, chord continuation canonicalized, null when unparseable.
- `src/lib/ctl/keymapHandlers.ts`: `keymap.list` (rows `id, label, keys, default_keys, locked, overridden`), `keymap.set`, `keymap.reset`, `keymap.reset-all`. Check order in `set`: unknown_shortcut, keymap_locked, canonicalize (keymap_invalid), then the `validateCombo` kind mapped to keymap_invalid, keymap_reserved or keymap_collision. A binding equal to the default (compared canonically on both sides) removes the override. Saves only `{ keymap_overrides }`.
- `src/lib/ctl/appearanceHandlers.ts`: `theme.custom-create` (base must be a built-in, else `unknown_theme`; `primary` must match `#rrggbb`, else `invalid_args`; fonts are curated ids mapped to stacks per slot, else `unknown_font`; optional `label`), `theme.custom-update`, `theme.custom-delete` (deleting the active theme also saves `theme_mode` = its `base_id`).
- `src/lib/ctl/notificationHandlers.ts`: `notification.history` (default 50, cap 100, entries `message, type, ts`), `notification.clear`.
- `src/lib/ctl/domainRefresh.ts` and `domainRefreshRunner.ts`: domains `linear` (re-reads the mirror through `refreshLinearMirror`), `scratchpad` (`reloadTabsFromBackend`), `vault-pins` (re-reads `list_pinned_notes` for the named session, or for every session already in the map when none is named; it does not open note tabs).
- `src/lib/ctl/frontend-reasons.json`: added `keymap_collision`, `keymap_reserved`, `keymap_locked`, `keymap_invalid`, `unknown_shortcut`, `unknown_font` (`unknown_theme` and `invalid_args` were already there).
- `KeymapSection.tsx`: unchanged. The agreement test already passes against it (it validates through `validateCombo`, uses `LOCKED_SHORTCUT_IDS` and the default-removes-override rule).

Readings chosen: `keymap.set` accepts a non-canonical combo and stores the canonical form (per the Red test); an unbindable leader continuation is `keymap_invalid`.

Left for the Rust builder or the lead:

- The three handler maps are NOT spread into `ctlHandlers` in `src/lib/ctl/handlers.ts`. `handlers.test.ts` (locked) would fail "has no handler outside frontend-commands.json" and its `EXPECTED` list lacks the nine names, and `frontend-commands.json` was off limits. When the Rust rows exist: add the nine names (`keymap.list`, `keymap.set`, `keymap.reset`, `keymap.reset-all`, `theme.custom-create`, `theme.custom-update`, `theme.custom-delete`, `notification.history`, `notification.clear`) to `frontend-commands.json`, add `...keymapHandlers, ...appearanceHandlers, ...notificationHandlers` to `ctlHandlers`, and extend `EXPECTED` in `handlers.test.ts` (additive ruling, implementation.md section 3).
- `scratchpad.editors` (internal frontend row) has no handler yet; out of this scope.
- Rust side: `ctl/bridge.rs` reads `frontend-reasons.json`, so no edit is expected for the new reasons. The `ctl:domain-changed` emitters for `linear`, `scratchpad` and `vault-pins` belong to the Rust executors.

Ruling (FRI-700 build): handlers.test.ts EXPECTED extended additively with the nine names (keymap.list/set/reset/reset-all, theme.custom-create/update/delete, notification.history/clear). The file had no `.red-tests` line; one was added with the new `git hash-object`.

## Build (FRI-700, Rust)

Scope: tasks 1.1, 1.4, 1.6, 2.2, 3.1-3.8 (incl. 3.3b), 4.2, 4.4, 4.6, 4.8, 4.10, 4.11.

Checks (worktree, foreground):
- `cargo clippy --all-targets -- -D warnings`: clean (only the pre-existing `unused dependency pulldown-cmark` manifest warning).
- `cargo test --lib`: 4454 passed, 29 failed, 6 ignored. `cargo test --test '*'`: 2 passed. Doc tests not run (the lib failures stop `cargo test`).
- `cargo fmt --check` (through `rtk proxy`): clean. `tsc --noEmit`: clean.
- vitest: 2623 passed, 3 failed (all `scratchpadHandlers.test.ts > scratchpad.editors`, FRI-701).
- work-gates: 2 Red locks pass (23 files unchanged), 6a/6c/6d pass; 5 and 6b WARN come from the base range (no Cargo change in this build, the `too_many_arguments` allow is not mine); B5 security reviewer REQUIRED.

Still failing (all outside groups 1-4: the subject command is not registered yet):
- FRI-702 (Linear commands, linear.* rows): `integrations::domain_refresh_tests::{a_failure_emits_nothing, a_posted_comment_and_a_close_out_emit_the_linear_domain, a_read_emits_nothing, linear_field_writes_and_the_closed_out_markers_emit_the_linear_domain, linear_session_binding_commands_emit_the_linear_domain}`, `dto_tests::{every_read_result_is_snake_case, the_status_result_holds_snake_case_names}`, `multiline_tests::the_comment_dialog_carries_one_block_line_and_leaves_the_other_details_alone`, `reads_tests::{a_read_never_asks, a_read_does_not_ask_with_free_mode_off_even_for_every_listed_read}`, `ctl::integrations_budget_tests::{a_caller_who_leaves_during_a_network_write_does_not_stop_it, a_long_close_out_over_mcp_answers_still_running_and_settles, an_mcp_budget_too_short_to_confirm_expires_and_posts_nothing, every_backend_command_declares_an_allowance_of_20_30_or_60_seconds, the_allowance_follows_the_class_of_the_command}`, `ctl::redact::integrations_tests::{a_long_comment_is_shown_whole_in_the_dialog_payload, an_oversized_text_is_refused_before_any_dialog_in_both_modes}` (linear.comment/close-out/set-state/status missing).
- FRI-701 (scratchpad, summaries, Obsidian, cross-session): `integrations::domain_refresh_tests::{marking_a_thread_seen_emits_the_human_seen_event_through_the_app_port, pinning_shows_in_the_panel, scratchpad_create_close_and_restore_emit_the_scratchpad_domain}`, `settings_complete_tests::every_not_settable_hint_names_a_real_command_and_has_a_reason` (summary.set-project-disabled), `ctl::integrations_budget_tests::a_slow_keyring_does_not_block_the_loop` (summary.set-api-key), `reads_tests` also lists summary.get.
- Closing set (all 102 names registered): `integrations::mod_tests::{the_102_names_are_present_unique_and_match_the_pattern, the_always_set_is_pinned, the_depends_set_is_pinned, read_only_commands_are_never_destructive_and_flagged_read_only, every_schema_uses_only_supported_keywords}` go green when 701 and 702 land; `frontend_commands_json_equals_the_registry_frontend_rows` and `scratchpad_editors_is_an_internal_frontend_row` need the `scratchpad.editors` internal frontend row (FRI-701; it needs a handler and an EXPECTED entry the ruling above does not cover).

Deviations and readings:
- The locked hooks/updater tests deny then allow with the same caller, which the 30 s destructive-deny cooldown refuses. `ConfirmGate` gained a `#[cfg(test)]` `with_destructive_cooldown`, and the `Ig` fixture (unlocked `support.rs`) builds it with a zero cooldown; production keeps 30 s.
- `LinearApi` gained `issue_comments` (verify-after-comment goes through the seam); `ActiveWorkspaceLinear` resolves the per-workspace key per call, FRI-702 builds on it.
- `agent.override-set` canonicalizes the project path like the Tauri command.

Walk-only: dev-port protection of `browser.kill-port` under `pnpm tauri dev`; real keyring access; a real download to the Downloads folder; the `hooks.setup` dialog on the installed app.


## Review fixes r1 (FRI-700)

Fixed (tests in `src-tauri/src/ctl/redact_round1_tests.rs` and `src-tauri/src/ctl/commands/integrations/review_round1_tests.rs`): `mask_text` covers quoted, escaped, separator-less and multi-word forms and keeps the `Authorization` scheme word; `visible_multiline` escapes the whole `Cf` and default-ignorable range (tags included); `mask_for_dialog` walks arrays; `agent_overrides` keys are no longer tested as secret names; `keymap.set` is a `depends` row that asks for actions guarded in the `ui.action` table; `settings.set` refuses an invalid value before the dialog; `agent.resolve` uses the launcher resolver; `agent.override-set` needs an absolute path; `updater.download` pins `{name, url, size}`; `system.diagnostics` reads at most 256 KiB of the log.

Checks: `cargo clippy --all-targets -- -D warnings` clean; `cargo test --lib` 4476 passed, 96 failed, 6 ignored (the 96 are the FRI-701 and FRI-702 Red tests, same count as before; 22 new tests pass); `rtk proxy cargo fmt --check` clean; `tsc --noEmit` clean; `pnpm test` 3 failed (the known FRI-701 Red), 2623 passed. `openspec validate agent-control-integrations` is valid.

Not fixed: task 11.7. The keymap and custom-theme handlers still write the Settings draft because the locked `keymapHandlers.test.ts` and `appearanceHandlers.test.ts` seed only `configAtom`; reading the baseline fails "Valid override saves" and "keeps the themes that already exist". Their `withOverrides` and `withConfig` helpers need to seed `configBaselineAtom` too.

Red-first was run for the masking and invisible-character tests against the previous `redact.rs` (9 of 10 failed); the other new tests were written with the fix in the same step.

### Ruling: locked keymap and appearance handler tests seed the saved baseline (ADV1-2, 2026-12-16)

The adversarial review (ADV1-2) found that `keymap.*` and `theme.custom-*` built their write from the Settings draft (`configAtom`), so an agent command persisted the user's unsaved Settings edits. The locked `keymapHandlers.test.ts` (`withOverrides`) and `appearanceHandlers.test.ts` (`withConfig`) seeded only `configAtom`, which encoded the defect. Orchestrator ruling: both helpers also seed `configBaselineAtom` with the same value (additive, no assertion changed); both files re-locked. The handlers now read the baseline, save it, and apply only the touched action or theme to the draft. New test `src/lib/ctl/ctlConfigDraft.test.ts` covers a draft that differs from the baseline. Task 11.7 [x].
