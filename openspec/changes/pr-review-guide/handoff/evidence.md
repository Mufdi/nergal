# Evidence: frontend of pr-review-guide

## Verification

| Command | Result |
|---|---|
| `npx tsc --noEmit` | clean |
| `npx vitest run` | 441 files, 3514 tests, all passed. The log holds one happy-dom iframe notice from `ArtifactsPanel.test.tsx` |
| `pnpm build` | built |
| `git hash-object` against `handoff/.red-tests` | the 5 locked files are unchanged |
| `openspec validate pr-review-guide` | valid; only "requirement text is very long" warnings on the delta spec |

Existing PR viewer tests are unedited and green. No mistake was found in the locked files. No cargo command ran.

## Added tests

- `src/lib/prGuide.test.ts`: the lookup of the last chunk of an older diff, and equal chunks in one file (task 5.2).
- `src/components/git/prGuideViewLoad.test.tsx`: the Diff view failed to load while the guide shows (task 5.2).

## Deviations from the plan

- The guide entry keeps the parsed chunks of its diff, not the diff text. Nothing reads the text again.
- Coming back to the Diff view by any route scrolls to its active chunk, not only after `G` or `Open in Diff`.
- A file name shows again when the files of a section alternate, so each chunk stays under its own file.
- Task 6.2: the frontend did the `head_ref_oid` type and the notice; the list command sends the field since the backend part.

## Open

- Tasks 9.4 to 9.6 need a walk.
- Only a walk can prove: the scroll to the active chunk, the fit of the view strip, notices and chunk headers in a narrow panel and the full view, `event.code` of `G` under WebKitGTK, focus rings, and the cost of a page of 100 chunks.

# Evidence: backend of pr-review-guide

## Verification

| Command | Result |
|---|---|
| `cargo test --lib pr_guide -- --test-threads=1` | 22 passed |
| `cargo test --lib translate` | 28 passed |
| Whole suite (`full-test`) | main library 5453 passed, 0 failed, 8 ignored |
| `cargo clippy --all-targets -- -D warnings` | clean |
| `cargo fmt --check` | clean |
| `npx tsc --noEmit` | clean |
| `npx vitest run src/components/git src/lib` | 171 files, 1591 tests, all passed |
| `git hash-object` against `handoff/.red-tests` | the guide and translation test files are unchanged |

## One flaky locked test

`a_failure_leaves_no_pull_request_text_in_the_log` fails at `pr_guide_tests.rs:802` in 5 of 6 parallel runs of the guide tests alone. It passes with one test thread and passed in the whole suite. The subscriber of the test is local to its thread. While it is the only one, `tracing` takes the interest of a new callsite from the thread that reaches it first, so another test can switch the warning off for this one. Keeping a second `tracing::Dispatch` alive inside the test would fix it.

## Deviations from the plan

- A chunk with room for its `@@` line only counts as not read, and the chunks after it in the same file can still be read. The control case of "Pull requests that cannot have a guide" needs that.
- The notes about cut and missing chunks are two lines at the end of the input. Their room is 8 bytes per listed chunk, taken from the allowance of the marker lines.
- The app environment (`AppEnv`) lives in `isolated.rs`; the one of translation wraps it. `TranslateError` is an alias of the shared error.

## Only a walk can prove

A real `gh` and a real model: the usefulness of the guide, `gh pr view --json title,body,headRefOid` on a real pull request, the API key backend with the keyring, and that cancel ends the `claude` process inside the app.

## Log tests

`a_failure_leaves_no_pull_request_text_in_the_log` failed in 5 of 6 parallel runs: with one thread-local subscriber alive, another test that reaches the warning first registers it as disabled. The test now keeps a second subscriber alive (8 parallel runs green), and so does the same test of the translation. Assertions unchanged, locks renewed.

## Gates (work-gates.sh)

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | WARN | manifest changed (package.json pnpm-lock.yaml ); no auditor for it — compare with the base before blocking |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | WARN | 2 suppression/skip line(s) — justify each in evidence.md |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | REQUIRED | risk_tier critical — run the security reviewer and gate 4 (insecure-defaults) |
| 2. Red locks | PASS | 8 locked file(s), 0 edited by a later change |

```
6b bar weakening:
+#[allow(clippy::type_complexity)]
+src-tauri/src/commands/pr_guide.rs:#[allow(clippy::type_complexity)]
```

6b: `type_complexity` is allowed in two test modules only, for the result type of the fake command runner. 5: `package.json` comes from FRI-797.

# Evidence: review fixes, round 1 and 2

| Command | Result |
|---|---|
| Whole Rust suite | 5456 passed, 0 failed, 8 ignored |
| `cargo clippy -- -D warnings`, `cargo fmt --check` | clean |
| `npx tsc --noEmit`, `pnpm build` | clean, built |
| `npx vitest run` | 453 files, 3593 tests, all passed |
| scenario-trace | 40 of 40 |

- `a_path_in_the_text_attaches_no_file` failed before the fix (the variable was not set).
- The reviewer proved with the real CLI, an empty home and a local fake API that the variable alone stops every form. The mark alone missed a mention after four CJK punctuation marks. The mark now follows every `@` that does not come after a letter or a digit.

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | WARN | the manifest change comes from the base branch, none here |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | WARN | `clippy::type_complexity` on two test modules, for their tuple fixtures |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | PASS | round 1 and 2, findings fixed |
| 2. Red locks | PASS | 11 locked files, 0 edited by a later change |
