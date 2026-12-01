# Verification evidence (FRI-635)

Run from `src-tauri` with a shared `CARGO_TARGET_DIR`.

## cargo clippy --all-targets -- -D warnings

```
cargo clippy: 0 errors, 1 warnings
  unused dependency `pulldown-cmark` (1x)
    Cargo.toml:21:1
```

The `pulldown-cmark` note is the known pre-existing one from the rtk wrapper.

## cargo test

```
cargo test: 1884 passed, 5 ignored (5 suites)
```

## rustfmt --edition 2024 --config skip_children=true --check, each changed .rs file

All 15 changed files report no diff: `agents/codex/adapter.rs`, `agents/codex/rollout_resolver.rs`, `agents/codex/rollout_tail.rs`, `agents/mod.rs`, `agents/state.rs`, `db/cross_session.rs`, `db/sessions.rs`, `hooks/events.rs`, `hooks/server.rs`, `mcp/delivery.rs`, `mcp/liveness_tests.rs`, `mcp/messaging.rs`, `mcp/mod.rs`, `mcp/worktree_sessions.rs`, `platform_proc.rs`.

## Frontend

```
npx tsc --noEmit            -> no output (clean)
pnpm test                   -> Test Files 80 passed (80), Tests 880 passed (880)
```

## Locked red tests (git hash-object equals handoff/.red-tests, 11 of 11)

```
locked ok src-tauri/src/platform_proc_held_tests.rs
locked ok src-tauri/src/agents/state_probe_tests.rs
locked ok src-tauri/src/agents/resume_traits_tests.rs
locked ok src-tauri/src/agents/codex/rollout_select_tests.rs
locked ok src-tauri/src/agents/codex/rollout_tail_resolve_tests.rs
locked ok src-tauri/src/agents/codex/adapter_launch_tests.rs
locked ok src-tauri/src/hooks/agent_thread_id_tests.rs
locked ok src-tauri/src/db/cross_session_relay_deadline_tests.rs
locked ok src-tauri/src/mcp/messaging_resume_tests.rs
locked ok src-tauri/src/mcp/worktree_sessions_resume_tests.rs
locked ok src/stores/worktreeGateResumeToast.test.ts
```

## Comment audit

`git diff -U0 | grep` of added comment lines reviewed: WHY-only doc comments kept; no real machine paths in the diff.

## Review fixes

```
cargo clippy --all-targets -- -D warnings -> 0 errors (known unused dependency `pulldown-cmark` note)
cargo test --no-fail-fast                  -> 1919 passed, 1 failed, 5 ignored
  failed: mcp::messaging::resume_tests::an_unknown_target_keeps_the_resume_hint
rustfmt --edition 2024 --config skip_children=true --check (6 changed .rs files) -> no diff
npx tsc --noEmit                           -> no errors
pnpm test                                  -> Test Files 81 passed (81), Tests 895 passed (895)
git hash-object vs .red-tests              -> codex-thread-resume 15 of 15 ok, codex-thread-switch-notice 4 of 4 ok
```

The one failing test is locked (`messaging_resume_tests.rs`) and asserts the opposite of the new locked test `a_target_id_with_no_session_row_is_not_revivable`: an unknown target must keep `revivable: true` and the `request_session_resume` hint. Both cannot pass; the new behavior from review finding 2 is implemented, and the old test needs a deliberate edit by its owner.

`installed_session_probe` stays on the production trait without `#[cfg(test)]`: `run_codex_thread_check` in `pty.rs` (FRI-636) calls it in production code.

## Review fixes (root-thread rule, epoch, notice copy)

```
cargo clippy --all-targets -- -D warnings -> 0 errors (known unused dependency `pulldown-cmark` note)
cargo test                                 -> 1943 passed, 5 ignored (5 suites)
rustfmt --edition 2024 --config skip_children=true --check src/pty.rs src/agents/state.rs src/agents/codex/rollout_resolver.rs src/agents/codex/thread_watch.rs -> clean
npx tsc --noEmit                           -> No errors found
pnpm test                                  -> Test Files 81 passed (81), Tests 897 passed (897)
voseo grep on src/components/session/CodexThreadNotice.tsx -> no matches
.red-tests hashes (git hash-object or sha1sum, per entry): codex-thread-resume 16 of 16 match, codex-thread-switch-notice 4 of 4 match
```

## Walk 2 fix: Codex sessions in the directory

```
cargo clippy --all-targets -- -D warnings -> 0 errors (known unused dependency `pulldown-cmark` note)
cargo test                                 -> 1953 passed, 0 failed, 5 ignored (lib) plus 2 integration tests passed
rustfmt --edition 2024 --config skip_children=true --check src/pty.rs src/agents/mod.rs src/agents/codex/adapter.rs src/agents/codex/adapter_rollout_path_tests.rs src/mcp/directory.rs -> clean
npx tsc --noEmit                           -> no errors
pnpm test                                  -> Test Files 81 passed (81), Tests 897 passed (897)
.red-tests hashes (git hash-object)        -> codex-thread-resume 18 of 18 match, codex-thread-switch-notice 4 of 4 match
openspec validate codex-thread-resume      -> valid
```

## Walk record (2026-12-01)

The user walked the reduced review table (walk 1 on the 2026-11-30 integration build, walk 2 on the follow-up builds) and approved it. The manual steps the reduced table left out (edge cases and obvious checks) were closed on the user's explicit decision of 2026-12-01 that the automated tests cover them; they were not walked.
