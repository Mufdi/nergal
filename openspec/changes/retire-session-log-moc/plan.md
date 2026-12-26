# Plan: retire-session-log-moc

## Decisions

- **Leftover `pending-mocs/`, `post-session.lock` and `logs/post-session.log*`: leave them.** Nothing reads them. Alternative: delete at startup. It adds code and a delete path for no user value. Pending markers never become notes.
- **Old settings payload or override file: ignore the unknown fields.** Neither type denies unknown fields, so no code is needed. The upsert stops listing the three columns, so stored values survive every save.
- **Drop the override-path argument of the workspace-delete gather step.** Its only use was the MOC. Alternative: keep an unused argument to avoid edits in locked tests. It leaves dead code.
- **Keep `take_launched` and gate the cache release with it.** Locked tests assert it. Alternative: release on every PTY end and edit those tests.
- **Replace the finalizer with `release_session_caches(csid)`.** It evicts the PR signature only. No database argument. `model_cache` goes: only the log read it.
- **Extract the vault inheritance into `inherit_vault_config(db, workspace_id)`.** It returns whether it stored a row. The donor is the first other active workspace whose stored row has a `vault_root`, and only when every such row has the same one: with two vaults the order of the sidebar would pick silently. It never reads the override file, which already applies to every workspace. Alternative: the resolved config of the donor. It freezes the override into the row.
- **`create_workspace_for_user(db, path)` calls it.** The Tauri command `create_workspace` is one line over this function, so a test covers the path of the user. It inherits only when the workspace is new; an error is a log line. `create_workspace_core` does not call it, because agent control uses that function, and a call of an agent must not store settings that the user did not choose. This is no isolation: the Obsidian commands of agent control accept any workspace id.
- **Test the compose stop with a fake `docker` in a child process.** The child test runs with `PATH` set to a temporary folder only, so the real daemon is unreachable. Alternative: a seam that returns the stop commands. It changes production code. Each stop is detached and nothing waits for it. So the fake lists `other` before `demo`, and the test waits for the `demo` line, then one more second, before it counts the lines.
- **Delete the project note dialog.** `ProjectBootstrapPrompt.tsx`, its mount in `Workspace.tsx:35` and `:475`, `bootstrapPromptAtom` and `BootstrapPromptState` (`src/stores/obsidian.ts:91-98`), the probe in `useSidebarController.ts:224-240`, the Tauri command `obsidian_create_project_note` with its registration and its ledger row (`ctl/coverage.rs:494`), and what only it used in `obsidian/bootstrap.rs`: `create_project_note`, `create_project_note_in_vault`, `resolve_existing_prefix`, `suggested_layout_paths`, and `slugify_for_vault`. `encode_uri_component` stays: `channels.rs` uses it. `create_project_note_at` stays: agent control uses it. The Builder deletes the tests that lose their subject (`suggested_paths_under_project_dir`, `the_window_path_still_works_when_the_vault_root_is_a_link`, `slug_strips_diacritics_and_spaces`, `slug_trims_leading_trailing_dashes`) and the test helper `cfg_with_vault`; the two template guards already use `create_project_note_at`. `obsidian_pre_bootstrap` goes too: it only prefilled `Vault root` in Settings with the vault of a sibling, which showed a vault that the workspace does not have. `pre_bootstrap_core` stays for agent control.
- **Pi, OpenCode and Codex need no own step.** They reach the log through the shared hook dispatcher and PTY end of file.

## Verified codebase facts (do not re-assume)

Paths are under `src-tauri/src/` unless they start with `src/`, `src-tauri/` or `README.md`.

- Log helpers: `hooks/server.rs:1020`, `hooks/server.rs:1039`. Append and header calls: `hooks/server.rs:1824-1874`.
- `model_cache` feeds only the log header and footer: `hooks/server.rs:1089-1103`, `hooks/server.rs:1138-1140`. Its writers: `hooks/server.rs:2117`, `hooks/server.rs:2155`.
- `pr_signature_cache` dedups the status line's log line: `hooks/server.rs:1119-1136`. Only the finalizer evicts it: `hooks/server.rs:1183-1187`.
- Finalizer callers: `hooks/server.rs:1901` (SessionEnd) and `pty.rs:1465-1470` (end of file, gated by `take_launched`).
- Footer, marker and MOC code: `hooks/server.rs:1145-1243`.
- Startup recovery and toast event: `lib.rs:444-457`, `lib.rs:1321-1329`. App close: `lib.rs:1367`, `lib.rs:1371-1488`. `shutdown_cleanup` also stops compose stacks and shells, which stays.
- Session delete: `commands/workspaces_sessions.rs:701-756`.
- Workspace delete: `commands/workspace_delete.rs:35-44`, `commands/workspace_delete.rs:57-128`, `commands/workspace_delete.rs:287-288`.
- Bootstrap: `commands/obsidian.rs:218`, `commands/obsidian.rs:249-253`, `commands/obsidian.rs:281-291`, `obsidian/bootstrap.rs:82`.
- Vault inheritance: `commands/obsidian.rs:230-265`, donor lookup `commands/obsidian.rs:176`.
- User adds a workspace: `commands/workspaces_sessions.rs:130-133`, called by the sidebar and by the deep links. Agent control calls `create_workspace_core` (`commands/workspaces_sessions.rs:146`).
- Settings: only the vault root uses `ValidatedPathField`: `src/components/settings/SettingsPanel.tsx:663-672`. The section is `Obsidian` under `Integrations`: `src/components/settings/SettingsPanel.tsx:2245-2250`.
- Compose stop: `pty.rs:827-890` runs `docker` from `PATH`. Its caller is `lib.rs:1346-1369`.
- Comments that name the deleted log cap: `obsidian/pinned_notes.rs:6`, `clickup/integration.rs:14`, `linear/integration.rs:17`.
- Writer and its private helpers: `obsidian/channels.rs:99`, `obsidian/channels.rs:200-238`. `iso_timestamp` and `iso_from_unix` serve only the MOC. They are `pub`, so no warning finds them.
- Config: `obsidian/config.rs:7`, `obsidian/config.rs:145`, `obsidian/config.rs:234`, `obsidian/config.rs:262`. Columns: `db/obsidian.rs:11`, `db/obsidian.rs:41-52` (`ON CONFLICT DO UPDATE`).
- Agent control: `ctl/commands/integrations/obsidian.rs:21`, `ctl/commands/integrations/obsidian.rs:34`, `ctl/commands/integrations/obsidian.rs:382`, `ctl/commands/integrations/obsidian.rs:457`, `ctl/commands/integrations/rows.rs:344`. An unknown field is refused before the dialog: `ctl/commands/integrations/obsidian.rs:375`.
- Subcommand: `src-tauri/src/cli.rs:23`, `main.rs:93`. `Cli` has no positional argument, so clap rejects `post-session` after removal: `src-tauri/src/cli.rs:5-8`.
- `fs2` stays: the IPC lock uses it (`platform/mod.rs:395`). Only the comment at `src-tauri/Cargo.toml:102` changes. `walkdir` has other users.
- Frontend: `src/stores/obsidian.ts:33`, `src/stores/obsidian.ts:204`, `src/lib/types.ts:322-326`, `src/components/settings/SettingsPanel.tsx:710`, `src/components/settings/SettingsPanel.tsx:739`, `src/components/settings/SettingsPanel.tsx:810`.
- README: `README.md:39`. `CHANGELOG.md` is history and stays.

## Execution order

1. Teardown: `hooks/server.rs`, `pty.rs`, `lib.rs`, `commands/workspaces_sessions.rs`, `commands/workspace_delete.rs`. Delete the inline `session_log_line` tests. Risk: losing the cache eviction or the compose stop. The guard scenarios cover the first. The compose test and walk 8.3 cover the second.
2. Delete `obsidian/moc.rs`, `obsidian/post_session.rs`, their `mod` lines, `PostSession`, and the writer in `obsidian/channels.rs` with its tests. Keep `QuickCaptureWriter`.
3. Config surface: `obsidian/config.rs`, `db/obsidian.rs` (renumber the column indexes and placeholders), ctl files, `commands/obsidian.rs`, `obsidian/bootstrap.rs`. Risk: an index shift reads the wrong column. The preserved-values scenario covers it.
4. Frontend, README, comments that name the runner (`lib.rs:87`, `Cargo.toml`) and the three comments that name the log cap. Keep the budget values.
5. Final sweep: `rg -i "session.?log|moc|backlink|post.?session" src src-tauri/src README.md docs`. Only the three DB columns, tests of retired values, Pi's transcript wording and unrelated words may remain.

## Builder coordination

One Builder. Do not split: Rust does not compile between steps 1 and 3. The Builder also extracts `inherit_vault_config`.

- **Locked tests: the lead approved the edits (2026-12-26).** The test-writer edits them, not the Builder. Only the removed fields and the dropped argument change. Find every lock with a `git hash-object` loop over all `.red-tests`.
  - `ctl/commands/integrations/obsidian_tests.rs`: rewrite the cases onto `quick_capture_path` and `templates_path`, as the delta scenarios say.
  - `commands/workspace_delete_tests.rs`, `commands/workspace_delete_review_tests.rs`, `commands/workspace_delete_archive_tests.rs`, `commands/pr_branch_tests.rs`: drop one argument of `gather`.
  - `ctl/commands/integrations/review_round2_tests.rs` uses the fields too and has no lock.
- `deps-majors` merges later (`parking_lot`, `notify`, jotai, TypeScript). It can touch `lib.rs`, `pty.rs`, `hooks/server.rs` and `src/stores/obsidian.ts`.

## Archive step

`.openspec.yaml` holds `retire_capabilities: true`. With it, `openspec archive` deletes the three retired `spec.md` files and their folders. Run it with validation on: `--no-validate` retires nothing. Check afterwards that the three folders are gone.
