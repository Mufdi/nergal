## 1. Backend write and read

- [ ] 1.1 Test (Red): "A write compares the file first", "A write outside the vault is refused"
- [ ] 1.2 `src-tauri/src/commands/obsidian.rs`: `save_vault_note` (plan, step 1), registration in `src-tauri/src/lib.rs`, coverage row `NotAgentFacing`
- [ ] 1.3 The write refuses the resolved target of an issue note. Unit test: the file itself and a link to it
- [ ] 1.4 `read_vault_note`: async, `null` only for a missing file (R8). Unit tests: missing file, missing vault root, path outside, bytes that are not UTF-8

## 2. Shared pieces of the scratchpad

- [ ] 2.1 `src/stores/savedTextWork.ts` and the list in `src/lib/fileWork.ts`. Every scratchpad test stays unchanged and green
- [ ] 2.2 `src/components/editor/useMarkdownEditor.ts`, used by `ScratchpadEditor`. Every scratchpad test stays unchanged and green
- [ ] 2.3 `src/lib/markdown/frontmatter.ts`: move the pattern there, unless the translation change already did

## 3. Two views of a note

- [ ] 3.1 Test (Red): "A note opens in the reading view", "The key switches to the editor and back", "An edit is saved after a pause". Harness as in plan.md
- [ ] 3.2 `src/stores/savedDocs.ts`: attach, detach, poll, gone flag (R1 to R4)
- [ ] 3.3 `SavedDocView.tsx`, `EditToggle.tsx`, `ObsidianNoteView`, the edit flag (R7) and the branch in `toggleMarkdownPreview`
- [ ] 3.4 Test (Red): "Undo and cursor survive the reading view", "Undo never crosses two notes", "The editor stays open across a tab switch"
- [ ] 3.5 Invisible editor (D6), one view per document (R7b), focus (R7c), flag removed in `setTabPathAction` and `reopenTabAction`
- [ ] 3.6 Test (Red): "The scratchpad keeps the key while it has the focus", "An agent does not open the editor", "Wikilink navigates within the panel"
- [ ] 3.7 Fix what the three tests find

## 4. Saving

- [ ] 4.1 Test (Red): "An edit of the body keeps the frontmatter bytes", "Showing a note never writes it", "Ctrl+S saves a note at once"
- [ ] 4.2 `Ctrl+S` inside and outside the editor calls the save of the shown document
- [ ] 4.3 Test (Red): "An issue note is read-only", "A note with mixed line endings is read-only", "A note that cannot be read is not editable"
- [ ] 4.4 Rule R6, the disabled button with its reason, the message for the key, the load error in the panel

## 5. Outside changes

- [ ] 5.1 Test (Red): "An outside change shows without unsaved text", "An outside change with unsaved text asks", "The file changes right before a save"
- [ ] 5.2 Poll (R3) and `SaveNotices` over both views
- [ ] 5.3 Test (Red): "The user picks a version of a note", "A deleted note without unsaved text", "A deleted note with unsaved text"
- [ ] 5.4 Gone message (R4), `Discard note` (R5), focus after a choice and when the note goes (R7c), edit flag removed (R7)
- [ ] 5.5 Test (Red): "A deleted note returns with its old text", "An unreachable vault is not a deletion"
- [ ] 5.6 No automatic retry after a failed save (R3). Unit test: a read-only file gets one write, not one each 2 s

## 6. Every way out

- [ ] 6.1 Test (Red): "Leaving a note saves it", "Closing a note with a conflict keeps its text"
- [ ] 6.2 Message with its own id and no time limit, cleared when a view attaches
- [ ] 6.3 Test (Red): "Quitting right after an edit of a note", "Quitting with a conflict in a note"
- [ ] 6.4 Register the exit work and add the pending check in `src/App.tsx`

## 7. Live preview in the note editor

- [ ] 7.1 Test (Red): "The note editor follows the live preview mode", "Frontmatter shows as source", "Links open from the editor"
- [ ] 7.2 `livePreview({ frontmatter })`, the frontmatter lines without heading style (the test reads the computed style, and must fail first because of the bold heading), the mode button in the header without the key in its tooltip

## 8. Pinned notes and the panel around the view

- [ ] 8.1 Test (Red): "The re-inject offer waits for the editor", "Edited pinned note offers re-injection", "Re-inject writes the refreshed note to the live session"
- [ ] 8.2 Hold and release the offers (R10). Extra unit test: a held offer of a stopped session and of an unpinned note does not show
- [ ] 8.3 Test (Red): "Open the panel and read a pinned note", "Pinning from the panel feeds the injection set", "Panel entry point hidden without a vault". Existing behaviour: reuse the tests that cover it and add the missing ones
- [ ] 8.4 Test (Red): "Finder scope defaults to whole vault and toggles to the configured subdir". Existing behaviour, as in 8.3
- [ ] 8.5 If the translation change is merged: `loaded: null` while the editor shows (D7), with a test. If not, write this task in the handoff of that change
- [ ] 8.6 `docs/shortcuts.md` and `docs/patterns.md`: the key also switches a vault note between reading and editing

## 9. Verification

- [ ] 9.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && GIT_CONFIG_GLOBAL=/dev/null cargo test && rtk proxy cargo fmt --check`
- [ ] 9.2 `npx tsc --noEmit`, `npx vitest run`, `pnpm build`
- [ ] 9.3 Walk in an isolated profile with a temporary vault: edit a note, change the file from a terminal with and without unsaved text, delete it, close the tab in conflict and quit in conflict
- [ ] 9.4 Walk in WebKitGTK: focus after the key and the button, text scale of the panel, header at the smallest panel width, both themes
- [ ] 9.5 `/frontend-review` on the note view
