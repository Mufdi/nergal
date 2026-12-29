## 1. Storage and commands

- [x] 1.1 Test (Red): "Marks survive a restart", "Marks go with their owner", "The diff text is not stored" (database file reopened; a version 41 database migrates)
- [x] 1.2 Migration `042_viewed_files.sql` with `viewed_files` (session FK cascade, path, digest) and `viewed_pr_files` (workspace FK cascade, number, path, digest), and the database functions
- [x] 1.3 Test (Red), with real git repositories: "One file has one mark", "Staging keeps the mark", "A commit is not a change", "A replaced binary file is a change" (also with `diff.mnemonicPrefix` on)
- [x] 1.4 The four commands and their coverage rows

## 2. The session diff

- [x] 2.1 Test (Red): "V marks and unmarks the file", "Only the view with the keys takes the mark"
- [x] 2.2 The store, `ViewedButton` and `V` in the diff panel
- [x] 2.3 Test (Red): "A commit has no mark", "A failed save returns the button" (and, in the webview, a viewed new file that is committed while its diff is open: one read, no button, no more reads), "A file without lines can be viewed"
- [x] 2.4 The commit rule and the return on error
- [x] 2.5 Test (Red): "The agent edits a viewed file", "A reverted edit is viewed again", "One press clears a change made outside the agent", "An edit during the press shows as changed"
- [x] 2.6 The checks, the new read on another digest, and the rules for an answer (one store test each; also a press before the first answer, a failed first check, and an answer that misses one path)

## 3. The lists

- [x] 3.1 Test (Red): "The Files list shows both states", "The full view counts the viewed files", "No marks, no reads"
- [x] 3.2 Test (Red): "The full view loads its own marks", "The marks do not wait for the timer", "A press shows in the other views at once"
- [x] 3.3 The states in the Files list and in the full view

## 4. Pull requests

- [x] 4.1 Test (Red): "A push changes one of two viewed files", "Marks belong to one pull request", "V waits for the file picker to close", "V marks no file in the Guide view"
- [x] 4.2 The button, `V`, the hint, the picker and the PR file list

- [x] 4.3 Test (Red), from the deb13 walk: "Space after a click folds the chunk"
- [x] 4.4 Remember the button that the mouse pressed (`src/lib/keyboardFocus.ts`) in the three key handlers

## 5. Verification

- [x] 5.1 `npx tsc --noEmit`, `npx vitest run` and `pnpm build`
- [x] 5.2 `cd src-tauri && cargo clippy -- -D warnings && GIT_CONFIG_GLOBAL=/dev/null cargo test && cargo fmt --check`
- [x] 5.3 Update `docs/patterns.md`
- [ ] 5.4 Walk in the sandbox: mark in the panel, in the Files list and in the full view; edit the file from a shell; restart the app; the same in a pull request; dark and light
