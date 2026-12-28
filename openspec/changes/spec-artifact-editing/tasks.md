## 1. Backend

- [x] 1.1 Test (Red): "The artifact write compares the file first", "The artifact write refuses what is not an active change", "new nested directory under the base is accepted"
- [x] 1.2 `src-tauri/src/commands/openspec.rs`: the write of plan step 1 with the folder rule (D5). The ctl functions stay. The comment of `write_artifact_with` no longer names the window. `write_artifact_file` goes away, and its test in `src-tauri/src/commands/files_webview_tests.rs` moves to the new write
- [x] 1.3 `read_openspec_artifact`: async, `null` only for a missing file. Unit tests: missing file, missing openspec folder, archived change, missing change with and without an `archive` folder, traversal
- [x] 1.4 Test (Red): "absolute path outside the base is rejected", "absolute path inside the base is accepted", "openspec change_name traversal is rejected". Existing behaviour: reuse the tests that cover it and add the missing ones
- [x] 1.5 Test (Red): "parent-traversal is rejected", "symlink escape is rejected", "legitimate nested path is accepted". As in 1.4
- [x] 1.6 Test (Red): "new file inside the base is accepted", "The extra rule does not reach the webview", "Protected root reached through a relative symlink". As in 1.4
- [x] 1.7 Test (Red): "Non-protected sibling of a protected name". As in 1.4

## 2. The panel reads through the store

- [x] 2.1 Test (Red): "The agent writes an artifact without unsaved text", "Spec opens in read-only", "A missing artifact shows as not found until it returns"
- [x] 2.2 `SpecPanel` shows its artifact with `SavedDocView`. The tab tests of the panel stay unchanged and green
- [x] 2.3 `File not found` for a missing file and for a read error (R4). Extra unit test: a failed first read

## 3. Editing

- [x] 3.1 Test (Red): "An artifact opens in the editor and saves", "Another artifact opens in the reading view", "Navigation keys act on the text in the editor"
- [x] 3.2 Edit button, live preview button, the branch for `spec` tabs in `toggleMarkdownPreview`, the edit flag (R1), panel keys (R7)
- [x] 3.3 Test (Red): "Consolidated and archived artifacts are read-only", "The agent writes an artifact with unsaved text", "A change is archived during an edit"
- [x] 3.4 Test (Red): "An artifact with mixed line endings is read-only"
- [x] 3.5 Reasons (R2) and the write with `expected`

## 4. Annotations

- [x] 4.1 Test (Red): "Unsent annotations block the editor", "The editor blocks annotation mode", "The text stays still during annotation mode"
- [x] 4.2 Test (Red): "An annotation of an agent does not close the editor".
- [x] 4.3 Unsent annotations and counts of the artifact (R3), both annotation entry points, pause of the poll (R5)
- [x] 4.4 Test (Red): "Toggle into annotation mode via button", "Toggle into annotation mode via shortcut", "Exit annotation mode". Existing behaviour: reuse the tests that cover it and add the missing ones
- [x] 4.5 Test (Red): "Global comment captures non-anchored feedback", "Clear all wipes the current scope". As in 4.4

## 5. Every way out

- [x] 5.1 Test (Red): "Switching sessions saves the artifact", "Deleting a session with a conflict in an artifact"
- [x] 5.2 Owner of a document, copy before a prune, drop after it (R6)
- [x] 5.3 Test (Red): "Cleaning up a merged session saves first", "Quitting with a conflict in an artifact"
- [x] 5.4 `saveSession` for the documents of a session. The recovery path (R8)

## 6. Around the editor

- [x] 6.1 If the translation change is merged: `loaded: null` while the editor shows, with a test. If not, write this task in the handoff of that change
- [x] 6.2 `docs/shortcuts.md` and `docs/patterns.md`: the key also switches an artifact between reading and editing

## 7. Review fixes, round 1

- [x] 7.1 Test (Red): "Coming back to an artifact of an archived change", "Coming back to a deleted artifact"
- [x] 7.2 The panel offers the documents of the store with unsaved text, whatever the change list says (`src/components/spec/SpecPanel.tsx`, `src/stores/savedDocs.ts`)
- [x] 7.3 Test (Red): "One copy when an exit starts during a delete"
- [x] 7.4 `src/stores/savedDocs.ts`: the exit waits for the running copies before it chooses what to copy, and skips dropped documents, as `src/stores/fileAutosave.ts` does

## 9. Frontend review fixes

- [x] 9.1 Test (Red): "Another artifact keeps the focus in the panel", "The global comment box keeps its keys and gives the focus back", "Deleting an annotation from the drawer keeps the spec open"
- [x] 9.2 Keep the focus in the panel across artifacts and when the comment box closes; the panel leaves the keys of a text field and a Backspace of the drawer
- [x] 9.3 Test (Red): "Annotate says why it is off during a translation"
- [x] 9.4 `aria-disabled` reason of the annotate button and message of its key
- [ ] 9.5 Screenshot check (copy, labels and classes): spec panel header and toolbar (names, sizes, focus rings, contrast, wrapping, name tooltip) against `docs/design.md`

## 8. Verification

- [x] 8.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && GIT_CONFIG_GLOBAL=/dev/null cargo test && rtk proxy cargo fmt --check`
- [x] 8.2 `npx tsc --noEmit`, `npx vitest run`, `pnpm build`
- [x] 8.3 Walk in an isolated profile with a temporary repository: edit an artifact while a terminal writes the same file, with and without unsaved text. Archive the change during an edit, switch sessions, and delete the session in conflict
- [x] 8.4 Walk in WebKitGTK: focus after the key and the button, header at the smallest panel width with the annotation toolbar open, both themes
- [x] 8.5 `/frontend-review` on the spec panel
