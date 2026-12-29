# Evidence: diff-viewed-files

## Frontend (tasks 2.2, 2.4, 2.6, 3.3, 4.2, 5.3)

Results, in a tree that other builders were changing at the same time:

- `npx tsc --noEmit`: no error in the files of this change. The last run reports one error in `src/components/diff/prDiffView.test.tsx`, which is locked by `diff-panel-renderer`: its new query left the import `screen` unused.
- The four Red files: 34 of 34. Two files of our own, `src/stores/viewedFilesOrder.test.ts` and `src/components/diff/viewedKeys.test.tsx`: 7 of 7.
- `npx vitest run src/components/diff src/components/git src/components/plan src/components/zen src/stores src/lib src/styles --maxWorkers=3`: 2721 of 2721 in 333 files. An earlier run failed in `prDiffView.test.tsx`, "Collapsed chunks survive a file round trip": it searched for a line that the word marks can split. The renderer work changed that query, and the file then passed 6 of 6 runs alone.
- `npx vite build`: built.
- The seven hashes of this change match.

Choices beyond the plan:

- Saves of one file run one after the other, because two commands have no order in the backend. A failed save returns to the last saved state, not to the state of an earlier press that is still open.
- An older check that lands after a newer one is ignored. A check that began during a save is ignored too.
- The header reads at most once for each answer of a check, so digests that never match cannot loop.
- The mark of a pull request keeps the text that it was compared with. A new text shows as changed until its check answers. A diff that arrives during a save is checked again after the save.
- `V` also stands down for a pending leader chord, and in the Linear zone.
- The two header bars wrap when they are narrow.
- "Changed since viewed" uses the foreground colour with a warning icon: the warning token is too light for text in the light theme.
- The hook uses `listen` and not `subscribe`, because the locked `panelTextScale.test.tsx` mocks `@/lib/tauri` without `subscribe`.

Not verified: the real commands (the tests use a fake backend), colours and widths in the webview, and the walk of task 5.4. `docs/shortcuts.md` does not list the viewer keys, so it did not change.

## Rust (tasks 1.1 to 1.4, 5.2)

Results:

- The 17 Red tests pass, and the two locked Rust files keep their hash.
- `GIT_CONFIG_GLOBAL=/dev/null cargo test`: 5509 passed, 0 failed, 8 ignored in the main suite, and no failure in the small ones. `cargo clippy -- -D warnings`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`: clean.

Choices beyond the plan:

- `worktree::session_file_diff` returns the text and `unchanged`. `worktree::file_diff` stays as a test-only wrapper, because `git_core_tests.rs` compares against its text.
- `unchanged` needs a successful diff against HEAD and a tracked path. In a repository without a first commit the diff fails, so a staged file is still new there.
- `get_file_diff` is now async with `blocking`: it ran git on the main thread, and this change adds one more git call to it.
- `get_commit_file_diff` shares the answer type, so it also returns `digest`, with `unchanged` always false.
- `set_file_viewed` reads the current diff before it saves, so an error means that nothing was saved.
- A pull request file without a mark has no `current`, like a session file.
- The version check in `db/mod.rs` moved from 41 to 42.

Limits:

- When the session works in a subfolder of its repository, git names a new file from the subfolder while it is untracked and from the root once it is staged, so staging it ends its mark. The git panel already lists wrong paths in that setup.
- `git diff HEAD` reads the path as a pattern, as before: for `app/[id]/page.tsx` it can also match `app/i/page.tsx`.

Not verified: the commands from the real webview, the migration on a copy of a real database, and the macOS and Windows checks of the CI.

## Frontend, review findings L1 and L2

Test first: the five new tests failed before the change (two in `viewedFilesOrder.test.ts`, three in `viewedKeys.test.tsx`).

- L1, double checks: a list that passes a `revision` has no timer and no listener in the hook. The Files list now checks once for each refresh of its status.
- L1, overlap: a path is in flight at most once. Paths that are already in flight wait in one queue per owner, which takes the union and the newest text, and runs as one call. Paths that are idle are asked at once, so two checks of different paths can run together: the locked test "Checks of different paths never cancel each other" needs that. The rule is per path, not one call per owner.
- L1, one `git diff` for all paths: not done, because the text is not clearly the same. In a shared diff git can pair two marked paths as one rename. `--no-renames` avoids that, but an external diff, a submodule in log format and an unmerged path give text without a `diff --git` line to split at, and a file replaced by a folder gives sections of other paths. This is reasoning from the behaviour of git, not a measurement.
- L2: `Space` stays with a button that has the keyboard focus, in the session diff as in the pull request viewer (which had the rule). The Files list also took `Space` (stage) and `Enter` from the buttons of a diff open inside it; it leaves both now. The rule uses `:focus-visible`, so after a mouse click `Space` still folds the chunk.
- Gate: 2815 of 2822. The seven failures are all in `prViewerPanel.test.tsx`, an untracked file of the guide work that was in progress. The only `tsc` error is in that file too.
