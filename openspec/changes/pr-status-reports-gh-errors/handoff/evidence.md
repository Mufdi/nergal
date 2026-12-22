# Evidence

## Red

Test files: `src-tauri/src/ctl/commands/pr_gh_error_tests.rs` (new, `R` below), `src/components/git/gitPanelCiBadge.test.ts` (new, `P`), `src/stores/prStatusGhFailure.test.ts` (new, `S`), `src/stores/prSignal.test.ts` (`SIG`) and `src/stores/prInfoRefresh.test.ts` (`INF`), renames only. Production stubs: none. `ctl/commands/mod.rs` only declares the new test module (`cfg(all(test, unix))`).

| Scenario | Test | Result today |
|---|---|---|
| A branch without a PR answers has_pr false | R `a_branch_without_a_pr_answers_has_pr_false` | guard, passes today |
| A repository without a GitHub remote has no PR | R `a_repository_without_a_github_remote_has_no_pr` | guard, passes today |
| A gh failure is an error | R `a_gh_failure_is_an_error` | FAIL: answers "no PR" |
| A gh that does not start is an error | R `a_gh_that_does_not_start_is_an_error` | FAIL: answers "no PR" |
| An unreadable gh answer is an error | R `an_unreadable_gh_answer_is_an_error` (`not json`, `{}`) | FAIL: answers "no PR" |
| A created PR survives a failed read | R `a_created_pr_survives_a_failed_read` | FAIL: number 0, expected 12 |
| Auto-merge runs after a failed read | R `auto_merge_runs_after_a_failed_read` | FAIL: number 0, expected 12 |
| Checks are counted by result | R `checks_are_counted_by_result` | FAIL: (0,0,0,0), expected (3,2,1,6) |
| A pull request without checks has a total of 0 | R `a_pull_request_without_checks_has_a_total_of_0` | guard, passes today |
| A failed checks read is an error | R `a_failed_checks_read_is_an_error` | FAIL: answers zeros |
| pr.status fails when gh fails | R `pr_status_fails_when_gh_fails` | FAIL: `ok`, `pr: null` |
| pr.checks fails when gh fails | R `pr_checks_fails_when_gh_fails` | FAIL: `ok`, `checks: null` |
| pr.checks for a PR number fails when gh fails | R `pr_checks_for_a_pr_number_fails_when_gh_fails` | FAIL: `ok`, zeros |
| Session checks name their PR | R `session_checks_name_their_pr` | FAIL: no `pr_number` |
| A gh failure without a signature keeps the pill | S (verbatim) | guard, passes today |
| A branch without a PR clears the pill | S (verbatim) | guard, passes today |
| Passing / Failing / Pending state | P (verbatim) | guards, pass today |
| Indicator hidden when no PR | P (verbatim) | guard, passes today |
| Checks of another session are not shown | P (verbatim) | FAIL: S1's badge shown on S2 |
| A late checks response does not cross sessions | P (verbatim) | FAIL: S1's answer replaces S2's |
| Checks of another PR of the same session are ignored | P (verbatim) | FAIL: PR 30's checks shown on PR 12 |
| The badge leaves with its PR | P (verbatim) | FAIL: badge stays on PR 30 |
| A merged PR has no badge | P (verbatim) | guard, passes today |
| A failed checks read keeps the badge of the same PR | P (verbatim) | guard, passes today |
| Invariant (user) | P `shows only the checks the backend confirmed ... (seeded sequences)`, 40 seeds x 30 steps, mulberry32 | FAIL: seed 1 step 0 |
| A failed fetch keeps the pill and retries, and the other ten scenarios of task 4.2 | existing tests in SIG and INF, title prefixed with the scenario name | guards, pass today |

Task 4.2: no existing test was traceable by name, so 11 titles got the scenario name as a prefix; no body changed. Both files are listed in the `.red-tests` of the archived change `statusline-pr-signal`, whose hashes are now stale.

Run: `cargo test` 4984 passed, 11 failed (the 11 above), 6 ignored; `vitest run` 2864 passed, 5 failed (the 5 above); `tsc`, `clippy --all-targets -D warnings` and `cargo fmt --check` clean. `scenario-trace.py` gives 37/37 with the new files in the index (it reads `git ls-files`, so untracked files are invisible to it; before `git add` it reports fewer).

The panel tests were run once against a throwaway implementation in a scratch copy of `src/`: all 11 passed. That implementation stored each response under `map[sessionId][result.pr_number]`, stored nothing for `null`, and rendered the entry of the session and PR on screen only while that PR is OPEN.

### Notes for the builder

- Targeted commands: `cargo test pr_gh_error`; `pnpm vitest run src/components/git/gitPanelCiBadge.test.ts src/stores/pr`.
- The checks stubs reject `conclusion` (as `gh` 2.108.0 does) and require `bucket` in the arguments.
- `pr_status` errors must contain `gh pr view`, and checks errors `gh pr checks`, also when the program does not start.
- The panel tests read the badge through its tooltip text (`N checks passing`, `X failing / Y total`, `N pending`) and the trigger's `text-{green,red,yellow}-400` class, with `Tooltip*` mocked to render inline. Keep those three texts and the `Tooltip` components.
- The tests answer `poll_pr_checks` by hand. They expect a read when the panel shows a session with an OPEN PR, when that PR changes, and every 20 s.

## Build

Changed:

- `src-tauri/src/worktree.rs`: `pr_status` answers "no PR" only for the three `gh` texts in `NO_PR_ANSWERS`; a spawn failure, another non-zero exit or an unreadable answer is an error. `create_pr` keeps the created PR when the read after it fails, with the number from its URL. `pr_checks` reads `state,bucket`, reports failures and returns `pr_number`.
- `src-tauri/src/commands/ship_pr.rs`: `pr_checks_core` passes the error on; doc comment updated.
- `src-tauri/src/mcp/mod.rs`: `get_pr_status` description states the error contract.
- `src/stores/git.ts`: `PrChecks.pr_number`; `prChecksMapAtom` is keyed by session, then PR number; `activePrChecksAtom` removed.
- `src/components/git/GitPanel.tsx`: the component state is gone; the badge reads the entry of the session and OPEN PR on screen. A `null` response or one for a closed session stores nothing.
- `src-tauri/src/platform_proc.rs`: one comment reworded (leftover, not part of this change).

Deviations: none. `docs/` and the `nergal ctl` help texts hold no sentence this change makes false.

| Gate | Result | Detail |
|---|---|---|
| 2. Red locks | PASS | 5 locked files, 0 edited |
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | REQUIRED | risk_tier critical; not run by the builder, with gate 4 (insecure-defaults) |

Checks:

- `cargo test pr_gh_error`: 14 passed, 0 failed.
- `cargo clippy --all-targets -- -D warnings`: exit 0.
- `cargo test`: 4995 passed, 0 failed, 6 ignored (plus three 1-test targets).
- `cargo fmt --check`: exit 0. `npx tsc --noEmit`: exit 0. `pnpm build`: built.
- `pnpm test`, first run, concurrent with the cargo build: 2889 passed, 1 failed, `CI badge invariant ... (seeded sequences)` with `Test timed out in 5000ms` (5049 ms).
- That file alone: 11 passed, the seeded test in 1033 ms. `pnpm test` again: 331 files, 2890 tests passed.

Open: 6.3, the walk on the rendered app.

### Ruling: seeded invariant test

The locked test passed the 5 s vitest default once (5049 ms) while cargo compiled beside it; alone it takes about 1 s. The orchestrator gave it a 30 s timeout and locked it again. No assertion changed.

## Review fixes: Red

Test files: `P` = `src/components/git/gitPanelCiBadge.test.ts`, `R` = `src-tauri/src/ctl/commands/pr_gh_error_tests.rs`. No production change.

| Scenario | Test | Result today |
|---|---|---|
| A read without an open PR removes the badge | P (verbatim) | FAIL: `1 pending` stays |
| An older checks response does not replace a newer one | P (verbatim) | FAIL: `2 checks passing`, expected `1 failing / 3 total` |
| (same requirement: older response after a newer `null`) | P `an older checks response does not bring back a removed badge` | FAIL: the badge comes back |
| Invariant, now with `null` and out-of-order answers | P, the seeded test | FAIL: seed 1 step 11, never confirmed |
| A numeric branch name does not select another pull request | R `a_numeric_branch_name_does_not_select_another_pull_request` | FAIL: (123, `/pull/123`), expected (12, `/pull/12`) |

The seeded test keeps its assertions. It adds: an outdated answer changes nothing, and the newest read answering `null` leaves no badge. The one exemption added to "badge lost" is a `null` answer for the session on screen that is not outdated. A failed read may or may not count as an answer; the test accepts both.

R gained `session_on(branch, cases)`; `session` calls it with `nergal/x`.

Run: P 10 passed, 4 failed; `cargo test pr_gh_error` 14 passed, 1 failed; `tsc`, `clippy --all-targets -D warnings` and `cargo fmt --check` clean; `scenario-trace.py` 40/40. A throwaway fix in `GitPanel.tsx` passed all 14 tests of P, with failed reads counted as answers and without; the file was restored.

## Review fixes: Build

Changed:

- `src/components/git/GitPanel.tsx` (6.2): each checks read takes a module-level sequence number. A successful answer older than the last answered one of its session is dropped; a `null` answer removes the stored checks of the session. A rejected read records nothing.
- `src-tauri/src/worktree.rs` (6.3): `create_pr` accepts the PR read only when its number matches the number of the printed URL, or the URL has none.
- `src-tauri/src/commands/ship_pr.rs` (6.4): `get_pr_checks` and `pr_checks_core` return `PrChecks` without the `Option`; the JSON is unchanged. The doc comment states only that a `gh` failure is returned as an error.

Deviations: none. Scenario trace 40/40.

| Gate (`work-gates.sh c7ecb37a`) | Result | Detail |
|---|---|---|
| 2. Red locks | PASS | 5 locked files, 0 edited |
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | REQUIRED | risk_tier critical; not run by the builder |

| Command | Tail |
|---|---|
| `cargo clippy --all-targets -- -D warnings` | exit 0, `Finished `dev` profile ... in 30.81s` |
| `cargo test` | exit 0, `5003 passed; 0 failed; 6 ignored` (plus three 1-test targets) |
| `rtk proxy cargo fmt --check` | exit 0, no output |
| `npx tsc --noEmit` | exit 0, no output |
| `pnpm test` | exit 0, `Test Files 332 passed (332)`, `Tests 2898 passed (2898)` |
| `pnpm build` | exit 0, `built in 8.77s` |

One run for both changes and the FRI-714 follow-up, on the same tree.

## Walk of task 7.3 (2026-12-22, build of 571840aa)

PASS with the open pull request 7 of this repository: the git panel showed `PR #7` and 6 passing checks (`gh` reported 5 passed and 1 skipped, which counts as passing). In a session without a pull request there was no number and no badge, also after 30 seconds, and both came back on return. A session without a pull request shows no error.
