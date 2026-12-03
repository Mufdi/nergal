# Evidence: session-name-at-launch (groups 2 and 3)

- `cargo clippy -- -D warnings` (lib): clean.
- `cargo clippy --all-targets -- -D warnings`: 1 error in the LOCKED file `adapter_args_tests.rs:60` (`clippy::type_complexity` on the `cases` tuple array). Not editable by the Builder; needs a test-writer fix (a type alias or a struct).
- `cargo test`: 2068 passed, 0 failed, 5 ignored (lib), plus bin/doc tests ok. Locked tests in `adapter_args_tests.rs` and `pty_launch_quote_tests.rs` pass.
- `rustfmt --edition 2024 --config skip_children=true --check adapter.rs pty.rs`: OK.
- `pnpm exec tsc --noEmit`: exit 0.
- `pnpm test`: 125 files, 1340 tests passed.
- Task 3.2: no existing launch-command expectation needed changes.
- Open: groups 1, 4, 5, 6 (Codex), tasks 7.x walks.

## Orchestrator gates, groups 2-3 (2026-12-02)

Test-writer fixed clippy::type_complexity in locked adapter_args_tests.rs (type alias, assertions unchanged) and re-locked. work-gates.sh 1836a7be: 6a-6d PASS, Red locks PASS (2 files). Codex groups 1/4/5/6 pending the user spike (task 0).

## Review fixes

- Old Claude Code: `ClaudeCodeAdapter.supports_name` probed once by `detect` (`claude --help`, `help_lists_name_flag`), unknown means no flag; `cc_launch_args` is the pure builder (tests in `adapter_name_tests.rs`, new file; the locked file is untouched). `new()` starts as supported under `cfg(test)` so the locked spawn tests keep passing.
- Important 3 refuted (design.md Risks). Shared `clean_session_name`, `launch_session_name` and `DEFAULT_SESSION_NAME` in `agents/mod.rs` (tests in `agents/launch_name_tests.rs`); `pty.rs` passes `launch_name` (no name for `resume_pick` or `New session`). Task 5.5 marked. `posix_maybe_quote` doc trimmed. cc-adapter delta spec updated.
- Gates: cargo clippy --all-targets -D warnings clean; cargo test all pass; rustfmt on touched files; tsc clean; pnpm test 125 files / 1340 tests pass.

## Codex section (groups 1, 4, 5, 6)

- Implemented: `agents/codex/launch_rename.rs`; `AgentRuntimeState` arm/disarm/note/eligible (and removal in `forget_session`); `delivery::deliver_rename` + `drain_launch_rename` + `AppBridge::draft_clean`; `PtyManager.draft_clean`, `note_input`, `should_arm_rename`, `*_inner` seams (paste, scroll, mouse, input), arm after `send_launch`, disarm in `kill_session_pty_inner`; `rename_session_inner` + command wiring; `TerminalSession::is_mouse_grabbed` made `pub`; `Stop` wiring after both drains in `hooks/server.rs`; `renameCommandFor` returns null for codex and Sidebar imports it. Temporary `#[allow(dead_code)]` stubs removed.
- `cargo clippy --all-targets -- -D warnings`: clean (only the pre-existing unused `pulldown-cmark` manifest warning).
- `cargo test`: 2110 passed, 0 failed, 5 ignored (lib); bin/doc ok.
- rustfmt `--edition 2024 --config skip_children=true` on all touched .rs files: applied, no diff left.
- `pnpm exec tsc --noEmit`: exit 0. `pnpm test`: 126 files, 1344 tests passed.
- `openspec validate session-name-at-launch`: valid (1 pre-existing warning: long requirement text in codex-adapter spec).
- Red locks: all hashes in `.red-tests` unchanged.
- Deviation: `terminal_input` runs the aux tracking in its own lock scope, then calls `terminal_input_inner` (which re-locks), instead of one lock span.
- Open: walk tasks 7.5 to 7.11, and 7.1 to 7.4 are covered by the gates above (7.4 comment audit: no WHAT comments added).

## Review fixes (Codex)
- Lock order: `note_input` now runs before `instances` is taken (terminal_input_inner) or after `drop(instances)` (scroll, mouse); order session_ptys -> instances kept. `terminal_paste_inner` already dropped `instances`; its needless clones were removed.
- Codex rename skips the default `New session` (`rename_text`), launch and manual.
- Settle race: `LaunchRename` carries a nonce; the settle callback disarms only if the entry still matches (`disarm_pending_rename_if`).
- `AgentId::codex()` used in `rename_session`; log text now "pending rename paste failed"; design.md Non-Goal and implementation.md updated; `openspec validate` valid.
- Not done: renaming `launch_renames` / `arm_launch_rename` / `note_launch_stop` to neutral names with a private field. Locked tests access the public field `agents.launch_renames` and call `arm_launch_rename`, `note_launch_stop`, `launch_rename_eligible` directly, so a rename or a private field would break them.
- Gates: cargo clippy --all-targets -D warnings clean; cargo test all ok; rustfmt --check clean on touched files; tsc clean; pnpm test 1344 passed.
- Naming nit (launch_renames → neutral) not applied: the locked tests read the public field and call the launch_* methods; renaming would break them. Accepted by the orchestrator.

## Builder: pending rename (group 7, 2026-12-02)

- Migration 035_codex_rename_pending.sql registered in migrate(); db/mod.rs version test now 35
- set_codex_rename_pending / codex_rename_pending in db/sessions.rs; should_arm_rename_pending also arms a resolved Codex resume when pending; start_claude_session reads the flag; rename_session_inner sets it for every Codex rename (the confirmed settle in deliver_rename clears it when no newer launch entry remains, DB lock taken only inside the callback)
- cargo clippy --all-targets -- -D warnings: clean; cargo test: ok. 2207 passed; 0 failed; 5 ignored
- rustfmt --check on touched files (pty.rs, db/mod.rs, db/sessions.rs, commands/workspaces_sessions.rs, mcp/delivery.rs): clean
- tsc clean; pnpm test: 143 files, 1543 tests passed; lock check: all .red-tests hashes match
- Deviation: db/session_layout_tests.rs (FRI-641, not locked here) asserted schema version == 34; relaxed to >= 34 because migration 035 now exists
- Open walk tasks: 7.7, 8.5 to 8.11

## Review fixes (adversarial walk-fix review)

Gates run in the batch worktree after the fixes:
- tsc --noEmit: clean
- pnpm test: Test Files 143 passed (143), Tests 1543 passed (1543)
- cargo clippy --all-targets -- -D warnings: Finished, no warnings from code (one pre-existing manifest warning, unused dependency pulldown-cmark)
- cargo test: test result ok. 2210 passed; 0 failed; 5 ignored (plus 3 single-test binaries ok)
- rustfmt --check on touched .rs files: clean
- lock check over every .red-tests of session-name-at-launch, pane-session-label, codex-plan-tasks: no mismatch
- Red proof for the sentinel/default-name fixes: both new tests failed on assertion before the fix and pass after (pty_launch_rename_sentinel_tests.rs, mcp/delivery_rename_review_tests.rs, locked in .red-tests).
