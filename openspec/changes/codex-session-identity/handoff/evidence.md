# Evidence: codex-session-identity (FRI-632)

## Plan review

- Root cause: Codex 0.172 shared `codex app-server` daemon hosts hooks and MCP servers with the first session's environment (analysis in the project work folder `codex-messaging`).
- iprev (opus, risk critical): R1 REVISE (1 critical: wake into the shell), R2 REVISE (2 high; convergence rule on the fresh-session wake mechanism → user invariant: never paste before a session's first completed turn), R3 REVISE (1 high: stale turn flag → turn owner = foreground process group), R4 REVISE (mediums), R5 APPROVED (4 lows fixed). Reviews in `handoff/iprev/`.

## Baseline

Main CI green on `0090912` (the branch base; `17c12bc` is docs-only and skipped by the CI path filter). No local baseline run needed.

## Groups 1-2 Red (2026-11-30)

- Task 1.1: first Codex release with `--no-daemon` is `rust-v0.156.0` (openai/codex commit 787823cf95, PR #46088, 2026-09-17; `no_daemon` absent from `codex-rs/tui/src/cli.rs` at `rust-v0.155.1`, present at `rust-v0.156.0`). Installed: codex-cli 0.172.0.
- Test-writer (sonnet) added Red tests and compiling stubs: `codex_args(resume_from, preset, version)` in `src-tauri/src/agents/codex/adapter.rs` (today's argv, no flag); `ProcStat`, `parse_proc_stat`, `ancestors_of`, `start_time_of` in `src-tauri/src/platform_proc.rs` (None/empty); `CallerError`, `set_shell_pid`, `shell_pid`, `resolve_caller` in `src-tauri/src/agents/state.rs` (no-op / None / hint echo).
- Red run: `cargo test` 1634 passed, 21 failed (all new, on assertions), 5 ignored; clippy clean.
- Locked: `src-tauri/src/agents/caller_identity_tests.rs`. The adapter and platform_proc tests are inline in production files: the Builder must not change their `mod tests` blocks (checked by diff after Green).
