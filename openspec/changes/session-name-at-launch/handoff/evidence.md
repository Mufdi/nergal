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
