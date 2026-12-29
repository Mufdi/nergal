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

## Two defects from the walk: the mark of a commit, and a staged rename

Test first. Before the change, the two new tests of `viewedKeys.test.tsx` and seven of the ten in `git_rename_tests.rs` failed on the defects. An eighth, the commit digest one, first failed on an invalid hash in the test itself, so it was not seen failing on the defect. The other two are guards.

- A commit takes no mark: `DiffView` ignores the digest when it shows a commit, and `DiffResponse.digest` is now optional and empty for a commit. This replaces the note above that says that `get_commit_file_diff` returns a digest. The old tests missed it because the shared mock gives no digest for a commit.
- Lists: `staged_files`, `unstaged_files`, `untracked_files` and `changed_files` read `-z` output, so a tab, a quote, a line break or a non-ASCII character stays as it is on disk. A rename has the status `Rename`, its new path, and `old_path`. A copy is a new file (`Create`), without `old_path`.
- Unstaged renames (`git add -N`) give one row for each side, because each side is staged on its own.
- Diff: only a file that is new against HEAD asks for the staged renames, so the text of every other file is unchanged. The rename diff uses both paths and the lowest similarity (1%), so edits after the `git mv` keep it as one diff. When nothing of the old content is left, the file shows as new.
- Unstage restores both sides of a rename. Before, the deletion of the old path stayed staged.
- Stage and unstage now read the path literally: staging `app/[id].ts` also staged `app/i.ts`.
- ctl: `git.status` and `git.changed-files` give `old_path` for a rename. The staged counts and the commit needed no change.
- UI: "old → new" in the tooltip of the Files list, in the rows of the Ship dialog, and in the header of the diff.

Checks: Rust tests of git, viewed files, branches, conflicts, ctl commands and worktree 1322 passed; `clippy --all-targets -- -D warnings` and `cargo fmt --check` clean; frontend folder gate 2824 passed; `tsc` clean; `vite build` ok; locked hashes match.

Limits: git still quotes a name with a tab or a quote inside the diff text, so the header of such a rename shows the quoted old name. Unstaging a rename ends its mark, because its diff is then that of a new file. Not checked in the real app. The full Rust suite was not run.

## Fix from the deb13 walk (2026-12-29)

- After a click on `Viewed`, `Space` pressed it again and the mark was undone. WebKitGTK reports `:focus-visible` on a button that the mouse focused once a key is pressed, so the old rule failed there and passed in the tests. The rule now also remembers the button that the mouse pressed. Test: `src/lib/keyboardFocus.test.ts`, with an element that matches as WebKitGTK does.
- A folder cut to one letter read as part of the name (`salpha.ts`). It keeps room for three characters, so the ellipsis shows.
- An open pull request does not read a newer head by itself: the viewer reads the diff when it opens and its copy is over 60 seconds old. That is how it was before this change.

## Gates of the final tree (2026-12-29)

`work-gates.sh 2eace046^ diff-viewed-files`, on `8ce9c2e6`. The range also holds the other changes of the batch.

| Gate | Result | Detail |
|------|--------|--------|
| 1-3. Project gates | PASS | cargo test 5542, clippy and fmt clean, vitest 4201, tsc and vite build clean |
| 5. Deps | SKIP | no manifest or lockfile changed |
| 6a. Placeholders | PASS | none |
| 6b. Bar weakening | PASS | none |
| 6c. Secrets | PASS | gitleaks clean |
| 6d. Local paths | PASS | none |
| B5. Security reviewer | PENDING | round 1 on `6a2bf848` covered this change and its findings are fixed; round 2, over the code after it, is running |
| 2. Red locks | PASS | 7 locked file(s), 0 edited by a later change |
