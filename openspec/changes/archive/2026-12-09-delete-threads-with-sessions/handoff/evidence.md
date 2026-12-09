# Evidence — delete-threads-with-sessions (FRI-659)

## Red
- Test-writer (sonnet subagent) wrote `src-tauri/src/db/cross_session_delete_tests.rs` (12 tests), `src-tauri/src/commands/threads_deleted_emit_tests.rs` (2), `src/stores/crossSessionThreadsDeleted.test.ts` (1). Red state: compile errors only for the missing/changed APIs; vitest assertion failure (handler not registered).

## Ruling: rustfmt on a locked test
- The Builder ran `cargo fmt` on the crate; it reformatted `cross_session_delete_tests.rs` (formatting only; the file passes `cargo fmt --check` and every test in it passes). Re-locked the hash. Same ruling as FRI-658.

## Builder (sonnet subagent)
- `cargo clippy --all-targets -- -D warnings`: clean (pre-existing manifest warning about `pulldown-cmark` only).
- `cargo fmt --check`: OK.
- `cargo test`: 2402 passed, 0 failed, 5 ignored.
- `npx tsc --noEmit`: no errors. `pnpm test`: 149 files, 1575 tests passed.

## Review (adversarial, sonnet): 0 Important, 6 nits — all accepted
- Red for the nits: `cross_session_delete_review_tests.rs` (sweep rollback, `WorkspaceDeletion` with session ids) and `crossSessionThreadsDeletedReview.test.ts` (messages reset, stale-response guard, empty ids).
## Ruling: contract change in a locked test
- `delete_workspace` now returns `WorkspaceDeletion { thread_ids, session_ids }` (review nit 3). The orchestrator changed one line of `cross_session_delete_tests.rs` (`.unwrap().thread_ids`) and re-locked every hash. No assertion changed.

## After the review fixes
- `cargo clippy --all-targets -- -D warnings` clean; `cargo fmt --check` clean; `cargo test` 2415 passed (3 failures belonged to the concurrent FRI-672 build, fixed there); `npx tsc --noEmit` clean; `pnpm test` 154 files / 1629 tests passed.
- work-gates.sh main delete-threads-with-sessions: all PASS (Red locks 5/5).
- lib.rs is shared with FRI-672; only the sweep hunk is in this commit.
- Walk pending (tasks 4.4, 4.5).

## Ruling: later contract change (FRI-675)
- FRI-675 moved the per-session open map from thread ids to conversation keys. Its test-writer updated `crossSessionThreadsDeleted.test.ts` and `crossSessionThreadsDeletedReview.test.ts` (intent kept); this change's locks were re-hashed.
