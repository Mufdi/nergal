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
