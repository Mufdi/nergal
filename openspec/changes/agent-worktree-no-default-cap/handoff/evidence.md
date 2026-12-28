# Evidence

## Baseline
CI green on the base commit 1d76ea6f, so no baseline run.

## Build (2026-12-28)
5 Red tests failed by assertion before the change; 4 fixtures moved to an explicit cap of 8 and passed before and after.

| Check | Result |
|---|---|
| Rust suite (whole crate) | 5383 passed, 0 failed, 8 ignored; the 4 other binaries pass |
| `cargo clippy --all-targets -- -D warnings` | exit 0 |
| `cargo fmt --check` | exit 0 |
| `npx tsc --noEmit` and `npx vitest run` | 434 files, 3466 tests passed |
| production build of the frontend | built, exit 0 |

| Gate | Result |
|---|---|
| 5. Deps | SKIP |
| 6a. Placeholders | PASS |
| 6b. Bar weakening | PASS |
| 6c. Secrets | PASS |
| 6d. Local paths | PASS |
| B5. Security reviewer | SKIP |
| 2. Red locks | PASS |
| 2b. Scenario to test | PASS |

## Review round 1 (adversarial)
ADV1-1 fixed: the probe of the flaky-test fix keeps a `Weak` handle and compares it with `ptr_eq`. ADV1-2 accepted: older than the change, and on a full disk git cannot build the worktree, so the create fails.

Recheck: 47 tests of `search_tests` and `spawn_guard` pass, clippy exit 0.

## Before the commit (2026-12-28)
On the final tree: Rust suite 5383 passed, 0 failed; vitest 434 files, 3465 tests passed; clippy, fmt and tsc exit 0.
