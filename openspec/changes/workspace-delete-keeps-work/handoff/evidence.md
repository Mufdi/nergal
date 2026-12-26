# Evidence

## Groups 1-3

Commands (cargo through the batch wrapper):

- `cargo test --lib workspace`: `test result: ok. 150 passed; 0 failed; 0 ignored; 0 measured; 4919 filtered out`
- `cargo test --lib coverage`: `test result: ok. 27 passed; 0 failed; 0 ignored; 0 measured; 5042 filtered out`
- `cargo clippy --all-targets -- -D warnings`: `Finished` with no warning
- `rustfmt --check` on the changed Rust files: clean
- `vitest run src/stores/workspaceDelete src/stores/pendingDeletes src/stores/undoToasts src/stores/toast`: `Test Files 10 passed (10)`, `Tests 39 passed (39)`
- `tsc --noEmit`: clean
- The 3 locked test files keep the hashes of `handoff/.red-tests`

Full suites, `pnpm build` and the walk are not run here.

### Where it lives

- Risk check: `src-tauri/src/worktree/loss.rs:13`
- Gather, remove, finish and the command: `src-tauri/src/commands/workspace_delete.rs`
- Branch rule: `notices_after_removal`, the function session delete calls
- Grouped notices and accepted ids: `src/stores/pendingDeletes.ts`

### Deviations from the plan

- The submodule walk runs before the status of the worktree, not after the rev-list (plan step 1). With `--ignore-submodules=none` the status reports a dirty gitlink as a plain change, and the locked case `changes_in_a_gitlink_without_gitmodules_are_at_risk` expects `Submodule`.
- `gather` takes the path of the Obsidian override file, so tests never read the machine's one.
- The toast description got `whitespace-pre-line` (`src/components/ui/toaster.tsx`), so grouped restore commands stay on their own lines.
- As in session delete, only a session with a worktree has its branch decided. The old code also deleted the branch of a session row that had a branch and no worktree.

## Red ruling: agent dialog fixture (groups 4 to 6)

The builder reported that `the_agent_dialog_names_the_work_that_would_be_lost` contradicted the spec: `docs` had no commit of its own, so the deletion does delete `nergal/docs` and the dialog must name it. The builder is right. The lead gave `docs` a local commit in the fixture, as the preview test does, and locked the file again. The assertions did not change.

## Groups 4-6

- `vitest run src/components/ src/stores/ src/lib/`: `Test Files 355 passed (355)`, `Tests 3045 passed (3045)`
- `tsc --noEmit`: clean
- `cargo test --lib -- workspace ctl:: coverage worktree delete_loss`: `test result: FAILED. 1578 passed; 2 failed`
  - `the_db_lock_is_free_while_the_engine_runs`: a 5 ms timing test under load; alone: `test result: ok. 1 passed`
  - `the_agent_dialog_names_the_work_that_would_be_lost`: its fixture was wrong; passes after the ruling
- `cargo clippy --all-targets -- -D warnings`: clean
- `rustfmt --check` on the changed Rust files: clean
- The locked test files keep the hashes of `handoff/.red-tests`
- `openspec validate`: valid, with length warnings

Full suites, `pnpm build` and the walk (7.x) are not run here.

### Deviations from the plan

- The running check shows `PulseDots`, not a spinner (`docs/patterns.md` section 14).
- `sessionsLine` left the allowlist of `src/lib/confirmBodyEscaping.test.ts` (plan step 7).

### After the ruling on the fixture (task 6.1 closed)

- `cargo clippy --all-targets -- -D warnings`: clean
- `cargo test --lib -- delete_loss workspace_delete`: `test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 5046 filtered out`

## Review round 1, ruling on a locked test

The rulings 2 and 9 change the check: it returns every reason and needs the repository. The lead changed the import and the four `worktree_risk(&docs)` assertions of `src-tauri/src/commands/workspace_delete_tests.rs` to `worktree_risks(&docs, &fx.repo)` with a one-element list. The expected reasons are the same. The file is locked again with its new hash.

## Review round 1, fixes (tasks 7.1 to 7.7, rulings 1 to 13)

- `cargo clippy --all-targets -- -D warnings`: clean
- `cargo test --lib -- workspace_delete round1_tests worktree`: `test result: ok. 418 passed; 0 failed; 0 ignored; 0 measured; 4673 filtered out`
- `vitest run`, full suite in 3 shards: 361 files, 3072 tests passed (121/1117, 120/1051, 120/904)
- `tsc --noEmit`: clean; `rustfmt` on the changed Rust files
- `scenario-trace.py workspace-delete-keeps-work`: `47/47 scenarios named by a test`
- `openspec validate`: valid, with length warnings

`work-gates.sh fbe329e8 workspace-delete-keeps-work`:

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | REQUIRED | risk_tier critical |
| 2. Red locks | PASS | 13 locked file(s), 0 edited by a later change |

The full Rust suite, `pnpm build` and the walk (group 8) are not run here.

Beyond the rulings: Undo after a reload puts a hidden workspace back at its place in the reloaded list (`src/stores/pendingDeletes.ts`); the locked Undo window test asks for the original order. The quoted restore command also shows after a session delete, which shares the function.

## Review round 2 (verify run)

PASS: the 13 findings of round 1 hold. Five new nits. The lead fixed two in the check and wrote their tests, because each fix is a few lines: each nested worktree is judged on its own, and a broken worktree entry outside the session folder no longer flags the session. A deinitialized submodule is now a written non-goal. Two nits are accepted (verdicts in `review-findings.jsonl`).

- Rust, whole suite before these two fixes: 5088 passed, 0 failed.
- `vite build`: exit 0.

Final gates:

| Gate | Result | Detail |
|------|--------|--------|
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | REQUIRED | risk_tier critical — run the security reviewer and gate 4 (insecure-defaults) |
| 2. Red locks | PASS | 13 locked file(s), 0 edited by a later change |

- Rust, `workspace_delete` tests after the two fixes: 41 passed. Task 8.3: 722 locked entries of other changes compared, none differs from `main`.
