One Builder does all groups, in order. The Builder needs cargo.

## 1. What is copied

- [x] 1.1 Test (Red): "A listed ignored file is copied", "Only ignored files qualify", "No list copies nothing" (Rust, new test module of the include module; temporary repositories with made-up files)
- [x] 1.2 Add the `ignore` crate, the file and folder functions in `src-tauri/src/fs_guard.rs` and the include module with list, match and copy (plan steps 1 to 3)
- [x] 1.3 Test (Red): "A negated line excludes a file", "A file is taken once" (the second asserts an empty report)
- [x] 1.4 Drop the redundant folder entries and honor `!` lines (plan step 3)

## 2. Ignored folders

- [x] 2.1 Test (Red): "A listed ignored folder is copied whole", "Lines that name an ignored folder enter it"
- [x] 2.2 Add the reach rule and the folder walk (plan step 3)
- [x] 2.3 Test (Red): "Lines that do not name an ignored folder stay out", "Other worktrees and repositories are left out"
- [x] 2.4 Keep every other line out and skip repositories and the worktrees folder (plan step 3)

## 3. Safety of the copy

- [x] 3.1 Test (Red): "An existing file is kept", "A link in the main folder is not copied", "A linked folder in the branch does not redirect the copy"
- [x] 3.2 Add the target checks and the link reasons (plan steps 2 and 3)
- [x] 3.3 Test (Red): "A file in the place of a folder is kept"
- [x] 3.4 Tell a linked parent from a file (plan step 3)
- [x] 3.5 Test (Red): "A file the branch does not ignore is not copied", "A linked list is not read", "Permissions are kept" (also assert the `0600` of the file the create step returns)
- [x] 3.6 Add the check in the new worktree, the list check and the modes (plan steps 2 and 3)

## 4. Limits

- [x] 4.1 Test (Red): "A folder over the file limit is left out whole", "Matches share one limit", "A file over the size limit is left out" (sparse file)
- [x] 4.2 Add the budget (plan step 3)
- [x] 4.3 Test (Red): "A folder that git does not ignore itself is one match"
- [x] 4.4 Group the entries by match (plan step 3)

## 5. Failures and report

- [x] 5.1 Test (Red): "An unreadable file does not stop the rest", "Git cannot list the ignored files", "The report carries no content" (the first one skips when the tests run as root)
- [x] 5.2 Turn every failure into a report line, and add the listener and its event (plan steps 3 and 6)
- [x] 5.3 Test (Red): "Git cannot check the new worktree", "The list cannot be read"
- [x] 5.4 Report the problems of the whole list (plan step 3)
- [x] 5.5 Test (Red): "The notice names what was left out", "A long notice is shortened" (vitest)
- [x] 5.6 Add `src/stores/worktreeInclude.ts` and register it in `src/App.tsx` (plan step 7)

## 6. Every path

- [x] 6.1 Test (Red): "Each way to create a worktree applies the list" (through the three session cores), "An existing worktree is not filled again"
- [x] 6.2 Add the helper and use it for the three `git worktree add` calls (plan step 4)
- [x] 6.3 Test (Red): "Creating a session does not hold the window" (source check: the four commands are `async` and call `blocking`)
- [x] 6.4 Move the four commands to the blocking pool (plan step 5)

## 7. Workspace delete

- [x] 7.1 Test (Red): "A worktree with copies is not at risk" (pins the check of FRI-723 with a copied file)

## 8. Review fixes

- [x] 8.1 Test (Red): "Braces in a line are part of the name", "A list line that is not UTF-8 is skipped", "An unreadable folder that no line matches stays silent"
- [x] 8.2 Escape braces, read the list as bytes and report only matched unreadable folders in the include module
- [x] 8.3 Test (Red): "Approving one request keeps the edit of another", "Each approval keeps its own request busy"
- [x] 8.4 Keep the draft and the busy state per request in the worktree gate
- [x] 8.5 Test (Red): "A repeated start of an item is ignored", "A finished start can be repeated", "A detail opened during the wait stays open"
- [x] 8.6 Guard the two item starts, show progress for Linear and close only the started detail; state the `.gitignore` limit in `README.md`

- [x] 8.7 Test (Red): "A linked worktrees folder gets no copy", "An existing folder is never taken as new"
- [x] 8.8 Refuse a worktree outside the canonical `.worktrees`, and make folders strictly through their descriptor
- [x] 8.9 Test (Red): "A new folder in another group gives it no more than others", "A file below a more open folder is closed to it", "A file below a folder of another group is closed to it"
- [x] 8.10 Apply the group rule to new folders and deny a file the classes that its folder lets in
- [x] 8.11 Test (Red): "A file with an access list gives its group no more than others"
- [x] 8.12 Treat an original with an access list like one of another group (Linux)
- [x] 8.13 Test (Red): "An access list on the worktree folder lets nobody else in"
- [x] 8.14 Count the access list of a copy and of its folder too (Linux); a class that never closes matches nothing, as in git

## 9. Verification

- [x] 9.1 Add the two sentences to `README.md` (plan step 8)
- [x] 9.2 `cargo clippy -- -D warnings`, the full Rust suite with `GIT_CONFIG_GLOBAL=/dev/null`, `cargo fmt --check`
- [x] 9.3 `npx tsc --noEmit` and the vitest suite
- [x] 9.4 CI: `macos-cross-check` and `windows-check` are green
- [x] 9.5 Walk with an isolated profile and a throwaway repository: a new session has the listed `.env`, and a listed link raises the notice
