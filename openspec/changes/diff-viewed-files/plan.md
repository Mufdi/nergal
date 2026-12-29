# Plan: diff-viewed-files

## Decisions

- **Every diff text comes with its digest, and a state is a comparison of digests.** The backend makes the SHA-256: `get_file_diff` returns it with the text, a mark stores it, and a check returns the one of the file now. The invariant for a header: its state compares the mark with the digest of the text ON SCREEN, and a check whose digest differs from the one on screen makes the header read again, also on the first check. So a header never says "changed" over old rows for longer than one read. A check without a current digest (no diff) wins over that comparison: no state, one new read, then no button; later checks that still have none cause no read. The button, `V` and the comparison apply only when the text on screen was read for the current file (`shown.source`). A list has no text, so it compares the mark with the check. For a pull request, the webview hands over the text of each listed file and gets the digests. Alternative: hash in the webview with `crypto.subtle`. It lost: two hash paths, and it depends on the custom scheme being a secure context.
- **Diff text, not file content.** Alternative: the blob of the file on disk. It is cheaper, but it says "viewed" when the base moves and the diff shows new lines.
- **Two tables instead of one with an owner kind.** Each one has a real foreign key, so the cleanup is the cascade. Alternative: one table and a cleanup in code, which every delete path must call.
- **The states live in one atom per owner,** written by the lists and by the headers, so a press shows everywhere at once. A press writes the atom first and restores it on error. The map is keyed by the path relative to the working directory, which the backend returns with each answer; the store keeps the requested spelling as an alias. Alternative: each view asks for itself. The list would lag up to its 10 second refresh.
- **A check reads the current digest,** whatever program made the edit. Alternative: rely on `files:modified`. It lost: a shell edit sends none, and a relative path does not match the entry of the event.
- **`V` stays local to each viewer,** like `Space` and `A`. `V` is taken only inside the Linear zone. Alternative: a registry shortcut, with no meaning outside a diff.

## Verified codebase facts

- The panel diff command and its core: `src-tauri/src/commands/git.rs:72-104`. It accepts absolute and relative paths, and a clean or untracked file reads as all added: `src-tauri/src/worktree.rs:1210-1246`.
- Synchronous commands block the main thread. New ones are async with `blocking`: `src-tauri/src/commands/shared.rs:5-13`.
- The last migration is `src-tauri/migrations/041_session_artifact_history.sql`. The list is in `src-tauri/src/db/mod.rs:277-319`. A foreign key with cascade needs the pragma that `src-tauri/src/db/mod.rs` already sets for `session_layout`.
- Every command needs one coverage row: `src-tauri/src/ctl/coverage.rs:12`.
- The Files list refreshes on `files:modified`, on agent git commands and every 10 seconds: `src/components/git/chips/FilesChip.tsx`, `refresh`. It has one mount (`src/components/git/GitPanel.tsx:523`). The full view renders its own list from `state.files` (`src/components/zen/ZenMode.tsx:274-324`), which the Diff tab, History and Branches also open. Those paths are absolute; those of the Files list are relative.
- The panel and the full view share `src/components/plan/DiffView.tsx`. Its key listener already knows which view answers and has the commit scope.
- PR keys go through `prViewerKeyAction` in `src/lib/prViewerKeys.ts`; new context fields are optional because the tests pass a fixed context.
- The picker and the full view list read `prFilesCacheAtom`: `src/stores/git.ts:339`. A file of the picker can hold sections of several own files (quoted names); the viewer already has them as `copied`.
- `V` in the Linear panel: `src/stores/linearVaultKey.ts:10`, only inside its zone. `Ctrl+V` belongs to the terminal.

## Execution order

1. Migration `042_viewed_files.sql`: `viewed_files(session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE, path TEXT NOT NULL, digest TEXT NOT NULL, PRIMARY KEY (session_id, path))` and `viewed_pr_files(workspace_id TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE, pr_number INTEGER NOT NULL, path TEXT NOT NULL, digest TEXT NOT NULL, PRIMARY KEY (workspace_id, pr_number, path))`. Risk: a failed migration stops the start. Mitigation: only new tables, and a test migrates a database of version 41.
2. `src-tauri/src/db/viewed_files.rs`: set, remove, read, for both owners.
3. `src-tauri/src/commands/viewed_files.rs`:
   - `set_file_viewed(session_id, file_path, diff_text: Option<String>)`: a text saves its digest, none removes the mark. The path is stored relative to the working directory.
   - `get_viewed_files(session_id, paths)`: for each requested path the relative path, and for a marked one the digest of the mark and the digest of its current diff, or none when it has no diff against HEAD: a clean tracked file, or an empty diff, as after a committed deletion. None means no state. Paths without a mark cost no diff. Each path gets its own answer: one that fails, or lies outside the working directory (kept by its absolute path), does not fail the others. `set_file_viewed` gives the same answer for its path. The lock of the database is free while git runs.
   - `set_pr_file_viewed(workspace_id, pr_number, path, diff_text)` and `get_viewed_pr_files(workspace_id, pr_number, files)`, where each file has its path and text.
   - Answer shape: `{ requested, path, marked, current }` in snake_case, where `requested` is the path as it was asked, and `marked` and `current` are a digest or null. `get_viewed_files` and `get_viewed_pr_files` return a list of them; `set_file_viewed` returns one. A path whose check fails is left out of the list, so the store matches by `requested`, never by position. `get_file_diff` adds `digest` and `unchanged` (boolean) to its answer.
   - Coverage rows as not agent facing: a mark says that the user looked.
   - `get_file_diff` also says whether a tracked file has no changes, so the header hides the button. It asks git only on the fallback path. Both diff commands get fixed prefixes (`-c diff.mnemonicPrefix=false -c diff.noprefix=false`), because the user's git config can otherwise change the header when a new file is staged. No header is left out of the digest: for a binary file it holds the only sign of a change.
4. `src/stores/viewedFiles.ts`: the two maps (session scoped map for sessions, PR key for the others) and the actions refresh and toggle. Rules for an answer, each with a store test: it changes exactly the paths that it asked for, and clears those without a mark; checks of different paths never cancel each other; a path with a press that is not saved yet, or was pressed after the check started, ignores the answer (a counter per path, not per owner).
5. `src/components/diff/DiffHeader.tsx`: `ViewedButton`, used by both headers. States by text and icon, never by colour alone. Theme tokens only.
6. One hook, `useViewedFiles(sessionId, paths)`, checks when the session or the set of paths changes, on `files:modified` and every 10 seconds; the Files list also checks after each of its own status refreshes. A press before the first answer for a path is kept, and runs when that answer or its error arrives: without a known mark it saves the text on screen. It ends in a save, a removal or the notice, and it does not count as a press that ignores answers until it runs. The Files list, the full view and the header use it, each with its own paths; with a commit open they pass none. `DiffView.tsx`: the button and `V`, next to the chunk keys, and the new read when the digest changes.
7. `PrViewer.tsx`, `prViewerKeys.ts`: the button in the file bar, `V`, the hint, the picker rows, a check when the shown text changes.
8. `docs/patterns.md` §1.5 and §8: `V`.

Edge cases: the diff loads (no button until it shows); the file leaves the list and comes back (the mark is still compared); a list and a header ask for the same path, which is accepted; `V` with the focus in the commit field types a letter.

## Builder coordination

Group 1 (Rust) and the frontend can run at the same time against the signatures above. `DiffHeader.tsx`, `DiffView.tsx` and `PrViewer.tsx` are shared with `diff-panel-renderer`: start after its group 12 is committed.

Interfaces the locked frontend tests rely on:

- `@/stores/viewedFiles` exports `refreshViewedAtom` (set with `{ sessionId, paths }`), `toggleViewedAtom` (set with `{ sessionId, path, diffText, digest }`, the digest on screen) and `selectViewed(get, sessionId, path)`. The promises of both atoms never reject.
- A list mark is an element with the accessible name `Viewed` or `Changed since viewed` inside the row. The header button is named `Viewed` and has `aria-pressed`; `Changed since viewed` is visible text beside it. The full view title says `N viewed` beside `Files (N)`. The PR hint bar has a hint `viewed`.
- The 10 second check is a `setInterval`. The error notice says `Could not save the viewed mark`.
