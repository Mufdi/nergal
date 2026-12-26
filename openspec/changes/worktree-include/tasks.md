One Builder does all groups, in order. The Builder needs cargo.

## 1. What is copied

- [ ] 1.1 Test (Red): "A listed ignored file is copied", "Only ignored files qualify", "No list copies nothing" (Rust, new test module of the include module; temporary repositories with made-up files)
- [ ] 1.2 Add the `ignore` crate, the file and folder functions in `src-tauri/src/fs_guard.rs` and the include module with list, match and copy (plan steps 1 to 3)
- [ ] 1.3 Test (Red): "A negated line excludes a file", "A file is taken once" (the second asserts an empty report)
- [ ] 1.4 Drop the redundant folder entries and honor `!` lines (plan step 3)

## 2. Ignored folders

- [ ] 2.1 Test (Red): "A listed ignored folder is copied whole", "Lines that name an ignored folder enter it"
- [ ] 2.2 Add the reach rule and the folder walk (plan step 3)
- [ ] 2.3 Test (Red): "Lines that do not name an ignored folder stay out", "Other worktrees and repositories are left out"
- [ ] 2.4 Keep every other line out and skip repositories and the worktrees folder (plan step 3)

## 3. Safety of the copy

- [ ] 3.1 Test (Red): "An existing file is kept", "A link in the main folder is not copied", "A linked folder in the branch does not redirect the copy"
- [ ] 3.2 Add the target checks and the link reasons (plan steps 2 and 3)
- [ ] 3.3 Test (Red): "A file in the place of a folder is kept"
- [ ] 3.4 Tell a linked parent from a file (plan step 3)
- [ ] 3.5 Test (Red): "A file the branch does not ignore is not copied", "A linked list is not read", "Permissions are kept" (also assert the `0600` of the file the create step returns)
- [ ] 3.6 Add the check in the new worktree, the list check and the modes (plan steps 2 and 3)

## 4. Limits

- [ ] 4.1 Test (Red): "A folder over the file limit is left out whole", "Matches share one limit", "A file over the size limit is left out" (sparse file)
- [ ] 4.2 Add the budget (plan step 3)
- [ ] 4.3 Test (Red): "A folder that git does not ignore itself is one match"
- [ ] 4.4 Group the entries by match (plan step 3)

## 5. Failures and report

- [ ] 5.1 Test (Red): "An unreadable file does not stop the rest", "Git cannot list the ignored files", "The report carries no content" (the first one skips when the tests run as root)
- [ ] 5.2 Turn every failure into a report line, and add the listener and its event (plan steps 3 and 6)
- [ ] 5.3 Test (Red): "Git cannot check the new worktree", "The list cannot be read"
- [ ] 5.4 Report the problems of the whole list (plan step 3)
- [ ] 5.5 Test (Red): "The notice names what was left out", "A long notice is shortened" (vitest)
- [ ] 5.6 Add `src/stores/worktreeInclude.ts` and register it in `src/App.tsx` (plan step 7)

## 6. Every path

- [ ] 6.1 Test (Red): "Each way to create a worktree applies the list" (through the three session cores), "An existing worktree is not filled again"
- [ ] 6.2 Add the helper and use it for the three `git worktree add` calls (plan step 4)
- [ ] 6.3 Test (Red): "Creating a session does not hold the window" (source check: the four commands are `async` and call `blocking`)
- [ ] 6.4 Move the four commands to the blocking pool (plan step 5)

## 7. Workspace delete

- [ ] 7.1 Test (Red): "A worktree with copies is not at risk" (pins the check of FRI-723 with a copied file)

## 8. Verification

- [ ] 8.1 Add the two sentences to `README.md` (plan step 8)
- [ ] 8.2 `cargo clippy -- -D warnings`, the full Rust suite with `GIT_CONFIG_GLOBAL=/dev/null`, `cargo fmt --check`
- [ ] 8.3 `npx tsc --noEmit` and the vitest suite
- [ ] 8.4 CI: `macos-cross-check` and `windows-check` are green
- [ ] 8.5 Walk with an isolated profile and a throwaway repository: a new session has the listed `.env`, and a listed link raises the notice
