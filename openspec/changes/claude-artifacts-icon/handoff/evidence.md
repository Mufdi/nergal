# Evidence

## Baseline
CI green on the base commit 1d76ea6f, so no baseline run.

## Build (2026-12-28)
2 Red tests failed by assertion before the change (no button named "Claude Artifacts").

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
ADV1-1 fixed: the change to `MergeModal` and its test are dropped, because no component renders it. ADV1-2 fixed: the dialog is at most 40rem wide and the title wraps.

Recheck: tsc clean; 121 tests of session, artifacts, layout and styles pass. The full suite and the build ran before these fixes.

## Before the commit (2026-12-28)
On the final tree: Rust suite 5383 passed, 0 failed; vitest 434 files, 3465 tests passed; clippy, fmt and tsc exit 0.
