# Evidence: mcp-tool-annotations (FRI-631)

## Baseline (2026-11-30)

- Base: main `6f0fad2`. Main CI failed on `b3a6f3f` with a clippy `needless_range_loop` lint in `src-tauri/src/terminal/session_placeholder_tests.rs:153` that the local toolchain (rustc 1.99.0) did not report. Fixed on main in `6f0fad2` after `rustup update stable` (rustc 1.100.1), merged into this branch (`b68e916`).
- `cargo clippy --all-targets -- -D warnings` on rustc 1.100.1: exit 0. A manifest warning remains: `unused dependency pulldown-cmark` (`src-tauri/Cargo.toml:21`), pre-existing and outside this change.
- `cargo fmt --check`: exit 0. `cargo test --lib placeholder`: 37 passed, 0 failed, 2 ignored.

## Plan review

- iprev round 1 (opus): REVISE, 10 items (1 High: `send_to_session` injects a turn into another session; resolved by the user, who accepted running it without Codex approval). Round 2: APPROVED, 2 lows fixed. Reviews in `handoff/iprev/`.

## Group 1: tool annotations (2026-11-30)

- Red (test-writer, sonnet): `src-tauri/src/mcp/annotations_tests.rs` (tasks 1.1, 1.2) and the widened shim parity test in `src-tauri/src/mcp/shim.rs` (task 1.3, drift guard). Red run: both new tests failed on the assertion for `whoami` (`annotations` null; approval required). Shim test passed before Green, as expected. Locked in `handoff/.red-tests`; committed in `6cc6867`.
- Green (Builder, sonnet): 15 `annotations` lines added to `tool_definitions()` in `src-tauri/src/mcp/mod.rs`, nothing else changed. No deviations, no locked-test conflicts.
- Locks re-hashed after Green: unchanged (`ae87072` annotations_tests.rs, `e8f8669` shim.rs).

### Gates (rustc 1.100.1)

| Gate | Result | Detail |
|------|--------|--------|
| 1. `cargo clippy --all-targets -- -D warnings` | PASS | exit 0 (pre-existing manifest warning: unused `pulldown-cmark`) |
| 1. `npx tsc --noEmit` | PASS | exit 0 |
| 2. `cargo test` | PASS | exit 0; lib `1628 passed; 0 failed; 5 ignored`; other suites green |
| 3. `cargo fmt --check` | PASS | exit 0 |
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 2. Red locks | PASS | 2 locked file(s) unchanged |

## Adversarial review 1 (opus) and Revision 1 (2026-11-30)

- Verdict FAIL: 2 Important with one root cause (`whoami` reused `get_session` and triggered summary generation, contradicting the session-directory and session-summary specs and the `openWorldHint: false` annotation), 3 nits. Report in `handoff/REVIEW.md`.
- User ruling: fix the cause. Design Revision 1, session-directory delta spec, task group 2.
- Nits fixed: anchors (`directory.rs:208`, `messaging.rs:323`, `messaging.rs:347`), tasks 1.1-1.4 marked, daemon `tools/list` drift guard added (task 2.2).
- Red (test-writer, sonnet): `#[cfg(test)]` recording seam in `maybe_spawn` (`src-tauri/src/mcp/summary/runner.rs`; tests never spawn a real backend), `src-tauri/src/mcp/directory_whoami_tests.rs`. Red run: `whoami_on_a_dirty_session_does_not_trigger_summary_generation` failed on "whoami must not spawn summary generation"; the `get_session` positive control passed. Locked; committed `611bc0e`.
- Green (Builder, sonnet): private `describe_session(ctx, id, trigger_summary)` in `src-tauri/src/mcp/directory.rs`; `get_session` passes true, `whoami` false. No deviations, no lock conflicts.

### Gates after Revision 1 (rustc 1.100.1)

| Gate | Result | Detail |
|------|--------|--------|
| 1. `cargo clippy --all-targets -- -D warnings` | PASS | exit 0 (pre-existing `pulldown-cmark` manifest warning) |
| 2. `cargo test` | PASS | exit 0; lib `1630 passed; 0 failed; 5 ignored` |
| 3. `cargo fmt --check` | PASS | exit 0 |
| 1. `npx tsc --noEmit` | PASS | no frontend change since the last run (exit 0) |
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a/6b/6c | PASS | placeholders none, bar weakening none, gitleaks clean |
| 2. Red locks | PASS | 4 locked file(s) unchanged |

## Manual walk (user, 2026-11-30, deb built from 8c744ec)

- W1 (Codex Accept edits: whoami, list_sessions), W3 (create_worktree_session, cancel_worktree_request, request_session_resume), W4 (Codex default preset: list_sessions, get_session), W5 (Claude Code unchanged): PASS. No `MCP tool call requires approval` error in any call.
- W2: Codex read the message with `read_messages` and sent with `send_to_session` without approval errors (annotation scope PASS). The walk exposed separate delivery defects for Codex targets: messages stay `queued` and never wake the Codex session, a default-preset Codex session reports a "restriction" to reply, and an auto-preset Codex session never sees its messages. Out of this change's scope (annotations); tracked as a new issue. Task 3.4 text narrowed to the approval scope with the user's agreement.
