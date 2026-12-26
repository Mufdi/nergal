## 1. Locked tests (test-writer; approved by the lead)

- [x] 1.1 Edit the locked tests of plan.md "Builder coordination", only for the removed fields and the dropped argument. Update the hash in every `.red-tests` that lists each file.
- [x] 1.2 (test-writer) Move the three inline tests of `obsidian/config.rs` that use retired fields to the remaining fields: `defaults_match_schema`, `toml_override_replaces_only_present_fields`, `normalize_file_channels_only_touches_file_paths`. The override test still asserts that a field absent from the file keeps its stored value. The Builder compiles against them.

## 2. No session notes

- [x] 2.1 Test (Red): "Deleting a workspace writes no session note" (stored row, not an override file). "Session end and app close leave an existing log unchanged" and "Leftover marker files stay untouched" have no unit seam (they need the app handle): walk 8.3.
- [x] 2.2 Remove the writer calls from the hook dispatcher, PTY end of file, app close, startup, session delete and workspace delete (plan step 1).
- [x] 2.3 Delete the MOC and post-session modules, the log writer and its helpers (plan step 2).

## 3. Retired surface

- [x] 3.1 Test (Red): "The retired subcommand is refused", "A config read omits the retired settings", "An old override file still loads"
- [x] 3.2 Test (Red): "An old settings payload keeps the stored values", "A retired setting is an unknown field"
- [x] 3.3 Remove the three fields from config, database reads and writes, donor inheritance and agent control (plan step 3).
- [x] 3.4 Remove the `post-session` subcommand.

## 4. Path checks on the remaining settings

- [x] 4.1 Test (Red): "A quick capture path outside the vault is refused", "A dot-dot escape is refused", "Folder fields accept folders"
- [x] 4.2 Test (Red): "A stored value outside the vault does not block an unrelated change", "The vault root changes during the dialog"
- [x] 4.3 Test (Red): "A null vault root does not unlock the path fields", "A relative note or folder path is refused"
- [x] 4.4 (test-writer) Rewrite these cases in `obsidian_tests.rs` and `review_round2_tests.rs` on the remaining fields. They guard existing behaviour and pass before and after.

## 5. Session-end cleanup

- [x] 5.1 Test (Red): "Session end releases the cached PR signature" = `server_release_caches_tests.rs`. Existing guards, green before and after: "A launch that never wrote its command runs no session-end cleanup" = the `take_launched` asserts of `pty_launch_prompt_tests.rs` (rolled back, lost reservation, written); "A nested SessionStart opens no log entry" = `server_foreign_drop_tests.rs::a_codex_tagged_event_in_a_claude_session_is_dropped` (the drop does not look at the event kind)
- [x] 5.2 Add `release_session_caches` and call it from both former finalizer callers. Remove `model_cache`. Check that `rg release_session_caches src-tauri/src` shows the SessionEnd arm and the PTY end of file (no unit seam: both need the app handle).

## 6. Settings and project note dialog

- [x] 6.1 Test (Red): "Adding a workspace shows no dialog", "Open Settings → Obsidian Integration", "Settings shows no vault of another workspace"
- [x] 6.2 Remove the three controls, the store fields, the types, the toast listener and the whole project note dialog with its command (plan "Decisions").
- [x] 6.3 Update `README.md:39`, the comments that name the runner and the three comments that name the log cap.
- [x] 6.4 Test (Red): "A new workspace inherits the shared vault only", "A workspace with its own settings inherits nothing", "An archived workspace shares no vault", "Different vaults share nothing", "A vault from the override file only is not stored" (against `inherit_vault_config`), "The vault reaches a workspace that the user adds", "Adding an existing workspace again stores nothing", "A failure to store the vault does not stop the workspace" (against `create_workspace_for_user`), "A workspace that an agent adds gets no vault"
- [x] 6.5 Extract `inherit_vault_config` and call it from `create_workspace_for_user`, never for agent control. Confirm with `rg` that the donor lookup reads stored rows and calls neither `resolve` nor `resolve_with`: the override test has no override file, so it cannot see that mistake.

- [x] 6.6 Remove the prefill of `Vault root` in Settings and the command `obsidian_pre_bootstrap` with its registration and ledger row. The donor comes from active workspaces, and only when they agree on one vault.

## 7. Kept behaviour (guards, green before and after)

Each scenario names its existing test. The test-writer adds only what says "add". "none; code untouched" means the delta only copied the scenario.

- [x] 7.1 Test (Red): "Quick capture, pins and templates work beside retired values" = add; "Links to and from the vault still work" = add; "App close stops only the compose projects of its folders" = add `pty_compose_stop_tests.rs` (plan decision: fake `docker`, child process, never the real daemon)
- [x] 7.2 Test (Red): "Read the config" = `obsidian_tests.rs::read_the_config`; "Changing the vault root asks" = `obsidian_tests.rs::changing_the_vault_root_asks`; "Config-set merges" = `obsidian_tests.rs::config_set_merges`; "Quick capture appends in the vault" = `obsidian_tests.rs::quick_capture_appends_in_the_vault`; "Project note never overwrites" = `obsidian_tests.rs::project_note_never_overwrites`; "Project note never touches the config" = `obsidian_tests.rs::project_note_never_touches_the_config`; "A relative search subdir with dot-dot is refused" = `obsidian_tests.rs::a_relative_search_subdir_with_dot_dot_is_refused`; "Pin outside the vault" = `obsidian_tests.rs::pin_outside_the_vault`; "Confirm writes a fresh template" and "Existing index.md is not overwritten" = the inline tests of `obsidian/bootstrap.rs`
- [x] 7.3 Test (Red): "Default pins are stored as canonical paths" = `review_round2_tests.rs::default_pins_are_stored_as_canonical_paths`; "A templates read does not move the watcher of another workspace" = `review_round2_tests.rs::a_templates_read_does_not_move_the_watcher_of_another_workspace`; "A quick capture ends with the inbox tag line" = `review_round2_tests.rs::a_quick_capture_ends_with_the_inbox_tag_line`; "A global override root does not give a workspace a vault" = `review_round2_tests.rs::a_global_override_root_does_not_give_a_workspace_a_vault`; "Unpin refuses a path outside the vault" = `review_round2_tests.rs::unpin_refuses_a_path_outside_the_vault`; "Reinjecting into another session with a draft is refused" = `review_round2_tests.rs::reinjecting_into_another_session_with_a_draft_is_refused`
- [x] 7.4 Test (Red): "Per-workspace configuration" = none; the column indexes change, so add a two-workspace store and read test; "Global TOML override" = `config.rs::toml_override_replaces_only_present_fields` (moved in 1.2); "Workspace deletion cascades" = none; code untouched, add nothing; "Save with vault_root set, other paths empty" = `channels.rs::append_noop_when_path_unset` (backend only; the notice has none, code untouched); "User-typed wikilink in transcript history" = `markdownLinks.test.ts` "hands an obsidian link to onWikilinkNavigate" (MarkdownView only); "Wikilink in terminal output is not linkified" = none; code untouched, add nothing
- [x] 7.5 Test (Red): "Prompt file cannot be written" = `pty_launch_prompt_tests.rs::prepare_launch_fails_and_leaves_no_file_when_the_dir_cannot_be_created` and `pty_launch_prompt_tests.rs::a_dropped_armed_guard_leaves_no_trace_and_requeues_the_prompt`; "Writing the command to the PTY fails" = `pty_launch_prompt_tests.rs::send_launch_fails_without_a_writer_or_when_the_write_errors`; "The session was killed during startup" = `pty_launch_prompt_tests.rs::a_rollback_of_a_launch_that_lost_its_reservation_leaves_the_new_owner_alone`; "A newer queued prompt wins" = `pty_launch_prompt_tests.rs::a_newer_queued_prompt_survives_the_rollback`; "Retry after a failed launch spawns a new shell" = `pty_launch_prompt_tests.rs::a_rolled_back_launch_frees_the_reservation_for_a_retry`
- [x] 7.6 Test (Red): "Helper truth table" = `server_foreign_agent_tests.rs::only_two_differing_values_make_an_event_foreign`; "A foreign-agent event emits no hook:event" = `server_foreign_drop_tests.rs` (tests of `should_drop_foreign_event`); "A nested SessionEnd does not finalize or disarm the session" = `server_foreign_drop_tests.rs` (same drop, before processing)
- [x] 7.7 Test (Red): "ship does not freeze the data layer" = none; code untouched, add nothing; "delete_session with slow worktree removal" = none; the guard block changes, so review it and check walk 8.3; "row deleted between phases" = none; same block, review; "git push wrapper does not hold the guard" = none; code untouched, add nothing; "per-session close sweep does not serialize on file I/O" = `branches_tests.rs::a_delete_waits_for_the_repo_lock_without_holding_the_db_guard` (nearest; workspace delete code only loses lines)
- [x] 7.8 Test (Red): "Both switches off is a no-op" = `summary/mod.rs::off_backend_never_reads_or_invokes`; "Switches are mutually exclusive" = none; the config holds one backend value, code untouched; "Agent CLI mode works on subscription with no API key" = `summary/isolation_tests.rs` (command build); "API key mode is keyring-stored" = `summary_tests.rs::the_key_never_leaves_the_keyring`; "Summary appears within a refresh cycle" = none; code untouched, add nothing; "Token cost recorded when available" = `agent_cli.rs::parses_opencode_text_and_tokens`; "Backend unavailable handled" = `thread_tests.rs::a_failed_summary_stores_nothing_and_keeps_the_previous_one` (thread path)
- [x] 7.9 Test (Red): "All ungated libc call sites compile on macOS" = CI cross-checks; no test; "Linux behavior unchanged" = CI cross-checks; no test; "statvfs field-width difference handled portably" = CI cross-checks; no test; "Docker-compose stop completes after Nergal exits on Windows" = Windows CI check; code untouched; "Unix docker stop stays detached" = none; `setsid` code untouched

## 8. Verification

- [x] 8.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && GIT_CONFIG_GLOBAL=/dev/null cargo test && cargo fmt --check` (through the batch cargo wrapper), then `npx tsc --noEmit` and the frontend tests.
- [x] 8.2 Run the plan step 5 sweep and read the result.
- [ ] 8.3 Walk with the batch harness `walk/walk-env.sh` (backlog work folder; a bwrap mount namespace, never plain XDG variables). Put a fake `docker` in the profile `bin` folder: `compose ls` reports a project under the workspace repo, every other call is appended to a log. Seed a test vault with `log.md`, a `pending-mocs/S1.json` marker and the old stored paths. Start, run a session, end it, delete one session with a worktree, then close the window (not `killapp`). The vault and marker are unchanged, no snapshot toast shows, the worktree and shells are gone, and the log holds one `compose -p <name> stop`.
- [ ] 8.4 Walk: Settings → Obsidian shows no log, MOC or backlinks control; adding a workspace opens no dialog, and before any save in Settings its Settings → Obsidian shows the shared vault; quick capture appends.
