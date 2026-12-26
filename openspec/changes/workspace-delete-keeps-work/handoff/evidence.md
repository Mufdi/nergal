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
