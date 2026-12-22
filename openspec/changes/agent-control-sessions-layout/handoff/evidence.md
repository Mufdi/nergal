# Evidence: agent-control-sessions-layout

## Locked-test rulings

- 2026-12-13, `src/lib/ctl/handlersSessionsLayout.test.ts` "layout.get reports panes, the focused one, the open view and the sidebar": the test writes a pane layout with panes A and B and `focusedIndex: 1`, and asserts `panes[1]` (B) is focused, but also asserted `active_session_id` is "A". `activeSessionIdAtom` is derived from the focused pane, so the active session is B. Ruling: the assertion expects "B". The file was re-locked in `.red-tests`.
- 2026-12-13, `src-tauri/src/ctl/budget_tests.rs`: the fixtures used a creating command (60 s allowance) with budgets of 60 s and 5 s. A 60 s budget left a dialog with no time, and a 5 s budget must expire before any dialog opens, so neither could reach the asserted outcome. Ruling: a call expires before its dialog whenever the confirmation wait is zero. `the_dialog_of_an_mcp_call_closes_before_the_client_gives_up` uses the real 120 s budget and asserts a wait of at most 55 s. `a_slow_command_returns_still_running_and_finishes_in_the_background` uses a 70 s budget, an 80 s build and a 30 s background sleep. The two spec scenarios in `specs/nergal-mcp-server/spec.md` were updated to the same numbers. The file was re-locked.
- 2026-12-13, `src-tauri/src/ctl/commands/workspace_tests.rs` `an_env_shell_command_asks_shows_the_command_and_is_stored_only_after_allow`: the test denied a destructive call and retried at once, which the FRI-687 30 s Deny cooldown refuses. The builder had exempted argument-conditional commands from the cooldown; that exemption was reverted, because the cooldown guards every destructive dialog. Ruling: the Allow half runs against a fresh environment with the same setup. The file was re-locked.
- 2026-12-13, security review round 1, finding S2: a destructive dialog showed only the first 200 characters of a text of up to 16,000, so a user could allow content they could not see. `src-tauri/src/ctl/execute_sessions_tests.rs` `long_detail_values_are_cut` asserted that cut. Ruling: the test is now `long_text_in_a_destructive_dialog_is_shown_whole` and asserts all 5,000 characters reach the dialog, which shows them in a scrollable block. The file was re-locked.
- 2026-12-13, security review round 1, finding S3: `SessionStart` reaches `nergal hook` (the `HOOKS` row in `src-tauri/src/setup.rs`) and reports the mode a Claude Code session starts in, so reading it shows a bypass default before the first prompt. `src-tauri/src/hooks/server_permission_mode_tests.rs` used `SessionStart` as an event that does not store the mode. Ruling: `SessionStart` is out of that list, the test is now `an_event_that_carries_no_mode_does_not_store_it`, and a new test covers the store. The file was re-locked.
- 2026-12-14, security review round 2, nit SN4: `workspace.create` plus `workspace.init-git` let an agent turn any folder, the home directory included, into a git repository without a dialog. Ruling: `workspace.init-git` is always destructive. `src-tauri/src/ctl/commands/workspace_tests.rs` `init_git_converts_a_plain_directory_once` scripts an Allow before each call and asserts one prompt for the first, instead of asserting none. The file was re-locked.
- 2026-12-14, adversarial review round 2, finding I4: a destructive `ui.action` acted on whatever session was active when the user clicked Allow. Ruling: the precheck pins the active session from `layout.get`, and a reply that fails, is null or lacks `active_session_id` refuses the call. `src-tauri/src/ctl/commands/ui_actions_tests.rs` `ship_asks_with_free_mode_off_and_runs_without_a_dialog_in_free_mode` and `close_tab_asks_unless_the_zone_is_the_panel` script a `layout.get` reply with the active session. The file was re-locked.

## Rulings from the FRI-689 build (2026-12-14)

- `coverage_sessions_tests::the_workspace_directory_setters_are_covered_here_and_the_getters_stay_with_fri_689` → renamed `the_workspace_directory_setters_and_getters_are_covered`: FRI-689 covers `get_workspace_openspec_dir`, `get_workspace_plans_dir` and `search`, and its own coverage test requires zero `Pending("FRI-689")`. Re-locked.
- `mcp::review_round2_tests::the_shim_tells_the_daemon_how_long_a_request_waited` (not locked) failed once under full-suite load: the wait is measured from the moment the shim reads the line, so a late read shrinks it below the fixed 200 ms bound. It now asserts the fifth request reports a wait and that it waited longer than the first.

## Ruling from the FRI-702 Red (2026-12-16)

- `coverage_sessions_tests::the_cross_session_commands_move_to_fri_690` → rewritten as `the_cross_session_commands_are_resolved` by `agent-control-integrations` task 9.1: no `cross_session_*` row stays `Pending("FRI-690")`. Re-locked. Detail in `agent-control-integrations/handoff/evidence.md` "Ruling: FRI-702 Red".

Batch security fixes (SEC6): a session with browser control now escalates for `session.send`, `session.resume` and the MCP resume auto-approval; delta spec requirement "A session with browser control is a target that escalates"; details in the evidence of agent-control-integrations.

Batch security verify fixes (VER7): one sentence added to the same requirement saying the worktree gate shows no browser line (VER7-3, accepted); details in the evidence of agent-control-integrations.

Walk fix (design Revision 3, tasks group 14): a Claude Code session with the `default` preset is now judged by the settings `defaultMode` until its first hook reports a mode (user decision 2026-12-17, options a+b). Red 41b3474b (16 tests, 10 failing before the build). Green: cargo --lib 4801/0/6, clippy --all-targets and fmt clean. The reader ignores the user and managed layers under `cfg(test)`: before that, four existing auto-approval tests failed on the dev machine because its own `~/.claude/settings.json` sets `defaultMode` `auto`.

## Verify fix, Red (2026-12-19, design Revision 4, tasks 15.1)

Findings VER1-1, VER1-2, VER1-3 (review-findings.jsonl). Red by a sonnet test-writer: 7 new tests in `default_mode_tests.rs` and `worktree_sessions_settings_mode_tests.rs`, all failing by assertion (filtered cargo run 346 passed / 11 failed, the 11 new across this change and integrations). Stubs: `user_config_dir`, `default_mode_without_local_at`, `settings_mode_new_worktree`, `PendingWorktreeRequest.settings_cwd`, third parameter of `refresh_resume_escalation`.
Ruling: the new struct field forced `settings_cwd: None` into 5 literals of four locked test files (`auto_approve_tests.rs`, `worktree_sessions_build_tests.rs` of agent-control-foundation; `worktree_sessions_cores_tests.rs` and the test support `ctl/sessions_layout_support.rs` of this change). The diff is only that line; the files were re-locked in their owning change.

## Verify fix, Build (2026-12-19, design Revision 4, tasks 15.2 and 15.3)

Builder (sonnet). `default_mode.rs` reads the user layer from `CLAUDE_CONFIG_DIR` (non-empty) else `~/.claude`, and has a reader without the local layer; `settings_mode_new_worktree` judges the stricter of the two views and is used by the `session.create-worktree` precheck, the `session.create` precheck when the plan creates a worktree, and `request_escalates` for a create request; `refresh_resume_escalation` stores `settings_cwd` (both callers pass the target `worktree_path`) and a resume request is read there, else at `repo_path`. Deviation: `settings_layers` keeps its `home` parameter (a locked test expects `home/.claude/settings.json`), so `configured_default_mode` appends the config-dir file itself.
Re-lock: `mcp/ctl_tool_tests.rs`, `mcp/shim_concurrency_tests.rs` and `mcp/annotations_tests.rs` were edited by the browser-agent-tools build (824a932b, f0d80679, FRI-696) after this change's Red, for the browser tools it adds; re-locked at their current content. No edit in this round.

Checks: clippy `--all-targets -D warnings` clean (known `pulldown-cmark` warning only); `cargo test --lib` 4815 passed / 0 failed / 6 ignored; `cargo test --test '*'` and `cargo test --doc` pass; `rtk proxy cargo fmt --check` clean; `npx tsc --noEmit` clean; `pnpm vitest run` 300 files, 2644 passed; `openspec validate` valid for the four agent-control and browser changes. Comment audit: every added comment states a WHY; no machine paths in the diff.

Gates (`work-gates.sh 42ecd6e0 agent-control-sessions-layout`):

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | WARN | 1 line(s) naming ~/.config or ~/.ssh: describe the location instead, or justify in evidence.md |
| B5. Security reviewer | REQUIRED | paths: src-tauri/src/ctl/commands/session.rs src-tauri/src/ctl/security_round3_tests.rs src-tauri/src/ctl/sessions_layout_support.rs src-tauri/src/mcp/worktree_sessions.rs src-tauri/src/mcp/worktree_sessions_build_tests.rs  — run the security reviewer and gate 4 (insecure-defaults) |
| 2. Red locks | PASS | 36 locked file(s) unchanged |

Gate 6d WARN is the `AGENTS.md` line brought by the merge of main (5bf8dc72): it names the product's own config directory, not an operator credential path. Accepted. B5 security review: covered by the short verify of this round (security in scope).

## Walk fix: mouse reports do not dirty the draft (2026-12-20, design Revision 5, tasks group 16)

- Red f3af5b80 (test-writer, sonnet). Build on the main thread. Full check: `cargo clippy --all-targets -- -D warnings` clean (only the pre-existing manifest warning `unused_dependencies` for `pulldown-cmark`); `cargo test --lib` 4817 passed, 0 failed, 6 ignored; `cargo test --test '*'` ok (1 + 1); `cargo test --doc` ok; `rtk proxy cargo fmt --check` clean; `npx tsc --noEmit` clean; `npx vitest run` 2648 passed.
- Gate 6d WARN and the B5 row name lines and paths from earlier rounds of the branch diff since 42ecd6e0 (already reviewed); this round touches no config path and no security path.
- Locked-test rulings: (1) clippy `manual_is_multiple_of` on `written.len() % 3 == 0` in `pty_launch_rename_input_tests.rs`; replaced by `is_multiple_of(3)` (same meaning). (2) The byte assertions read the captured writer before the `PtyWriteQueue` thread (`src-tauri/src/terminal/write_queue.rs`) wrote, so they failed intermittently; the test-writer added `wait_for_bytes` (2 s deadline); no assertion or expected value changed. Re-locked after each.

`work-gates.sh 42ecd6e0 agent-control-sessions-layout`:

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | WARN | 1 line(s) naming ~/.config or ~/.ssh: describe the location instead, or justify in evidence.md |
| B5. Security reviewer | REQUIRED | paths: src-tauri/src/ctl/commands/session.rs src-tauri/src/ctl/security_round3_tests.rs src-tauri/src/ctl/sessions_layout_support.rs src-tauri/src/mcp/worktree_sessions.rs src-tauri/src/mcp/worktree_sessions_build_tests.rs  — run the security reviewer and gate 4 (insecure-defaults) |
| 2. Red locks | PASS | 37 locked file(s) unchanged |


## Frontend review and walk fixes (2026-12-21)

Red f2d733c6 (failed by assertion first), build on top. Checks: tsc clean; pnpm test 300 files, 2659 passed; cargo clippy --all-targets -D warnings clean (known pulldown-cmark manifest warning only); cargo test --lib 4830 passed, 0 failed, 6 ignored; --test and --doc ok; rtk proxy cargo fmt --check clean; openspec validate valid. `work gates f2d733c6 agent-control-sessions-layout`: 6a, 6b, 6c, 6d PASS; 2 PASS (locks unchanged).

## Walk fix round 2 (2026-12-21)

Red c5dd7585 (failed by assertion first; test-writer report: 16 failing across the four changes), build on top. Checks: tsc clean; pnpm test 307 files, 2705 passed; no Rust touched. Gates (base 67d163f7):

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | SKIP | no critical risk, auth/session/crypto/config path, env read, raw SQL or outbound fetch in the diff |
| 2. Red locks | PASS | 38 locked file(s) unchanged |

## Walk fix round 3 re-checks (2026-12-21)
- 18.2 PASS: top bar "Shell Pane (Alt+])" button added a shell pane, focused, zone terminal (`layout.get`: panes session, session, shell index 2 focused; the scenario assumes one starting pane).

## Flaky send test (2026-12-21)
- `free_mode_sends_to_a_session_with_browser_control_without_a_dialog` failed once in a full `cargo test` and passed 3/3 alone and 4/4 in `ctl::` runs. Cause: `delivery::try_mark_in_flight` is a process-wide set keyed by session id, and three parallel tests delivered to the literal `S4` (two in `review_fixes_sec6_tests.rs`, one in the locked `execute_sessions_tests.rs`), so one could get `in_flight`. The three sec6 tests now use their own ids (`sec6-ask`, `sec6-no-browser`, `sec6-free`), the convention other in-flight tests follow; production ids are UUIDs, no code change. Full `cargo test` after: 4837 passed / 0 failed.

## Task 0.1 re-check after the merge (2026-12-21)
- Every fact of `implementation.md` that was marked for a re-check after the FRI-687 merge was read again at `fe641444`; line numbers updated in place. No listed symbol was renamed (`execute`, `Precheck`, `ConfirmPrompt`, `CtlHost`, `classify_caller`, `TAURI_COMMANDS`, `SHORTCUT_ACTIONS`). Facts that changed since planning are written as they are now: `execute` delegates to `execute_over` with a `Transport`; `ConfirmPrompt` gained `details`; `Precheck` holds the variants of this change and of the later changes; the inline `session.open` path became `Precheck::OpenTarget`; `register_session` has five more callers; `refresh_resume_escalation` keeps the `Bypass`, `Auto` and `AcceptEdits` presets; the frontend-commands json test lives in `ctl/commands/integrations/mod_tests.rs`.

Close gates 2026-12-21 (HEAD 76ad82b6, after the batch-wide comment audit): `cargo clippy --all-targets -- -D warnings` clean (only the pre-existing unused `pulldown-cmark` notice), `cargo test` 4840 passed / 0 failed / 6 ignored, `cargo fmt --check` clean; `npx tsc --noEmit` clean; `pnpm test` 315 files, 2749 tests passed; `openspec validate` valid for all 12 batch changes. Comment audit over the whole batch diff: 44 WHAT comment lines removed in 25 files (76ad82b6, comment-only); 6 WHAT-leaning lines in locked test files kept (locks untouched). Path scan of the diff and change dirs: no real machine path (only placeholder paths such as `/home/u/proj` in deep-link scenarios and protected-root names in policy prose). Voseo sweep: 0 hits. Locks: 273/273 hashes match.

## Close checks 2026-12-21 (Claude, installed deb12)

- 19.6 row 5 PASS: `ui.action id=ship-session` with free mode off showed the dialog naming `ui.action`, `id: "ship-session"`, the Session, Workspace and Branch lines and the reason "the action deletes or ships something"; Escape returned `confirmation_denied` and no Ship dialog opened.
- 19.6 row 9 PASS: a new Codex session created after agent control was turned on answered which skill controls Nergal with `nergal` at the user skills dir path.
- Rows 1-4, 6-8, 10-14 were covered by the user walks and the earlier Claude checklists (mapping-close-1221 in the work folder).
