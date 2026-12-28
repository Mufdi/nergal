## 1. Backend write and read

- [x] 1.1 Test (Red): "A write compares the file first", "A write outside the vault is refused"
- [x] 1.2 `src-tauri/src/commands/obsidian.rs`: `save_vault_note` (plan, step 1), registration in `src-tauri/src/lib.rs`, coverage row `NotAgentFacing`
- [x] 1.3 The write refuses the resolved target of an issue note. Unit test: the file itself and a link to it
- [x] 1.4 `read_vault_note`: async, `null` only for a missing file (R8). Unit tests: missing file, missing vault root, path outside, bytes that are not UTF-8

## 2. Shared pieces of the scratchpad

- [x] 2.1 `src/stores/savedTextWork.ts` and the list in `src/lib/fileWork.ts`. Every scratchpad test stays unchanged and green
- [x] 2.2 `src/components/editor/useMarkdownEditor.ts`, used by `ScratchpadEditor`. Every scratchpad test stays unchanged and green
- [x] 2.3 `src/lib/markdown/frontmatter.ts`: move the pattern there, unless the translation change already did

## 3. Two views of a note

- [x] 3.1 Test (Red): "A note opens in the reading view", "The key switches to the editor and back", "An edit is saved after a pause". Harness as in plan.md
- [x] 3.2 `src/stores/savedDocs.ts`: attach, detach, poll, gone flag (R1 to R4)
- [x] 3.3 `SavedDocView.tsx`, `EditToggle.tsx`, `ObsidianNoteView`, the edit flag (R7) and the branch in `toggleMarkdownPreview`
- [x] 3.4 Test (Red): "Undo and cursor survive the reading view", "Undo never crosses two notes", "The editor stays open across a tab switch"
- [x] 3.5 Invisible editor (D6), one view per document (R7b), focus (R7c), flag removed in `setTabPathAction` and `reopenTabAction`
- [x] 3.6 Test (Red): "The scratchpad keeps the key while it has the focus", "An agent does not open the editor", "Wikilink navigates within the panel"
- [x] 3.7 Fix what the three tests find

## 4. Saving

- [x] 4.1 Test (Red): "An edit of the body keeps the frontmatter bytes", "Showing a note never writes it", "Ctrl+S saves a note at once"
- [x] 4.2 `Ctrl+S` inside and outside the editor calls the save of the shown document
- [x] 4.3 Test (Red): "An issue note is read-only", "A note with mixed line endings is read-only", "A note that cannot be read is not editable"
- [x] 4.4 Rule R6, the disabled button with its reason, the message for the key, the load error in the panel

## 5. Outside changes

- [x] 5.1 Test (Red): "An outside change shows without unsaved text", "An outside change with unsaved text asks", "The file changes right before a save"
- [x] 5.2 Poll (R3) and `SaveNotices` over both views
- [x] 5.3 Test (Red): "The user picks a version of a note", "A deleted note without unsaved text", "A deleted note with unsaved text"
- [x] 5.4 Gone message (R4), `Discard note` (R5), focus after a choice and when the note goes (R7c), edit flag removed (R7)
- [x] 5.5 Test (Red): "A deleted note returns with its old text", "An unreachable vault is not a deletion"
- [x] 5.6 No automatic retry after a failed save (R3). Unit test: a read-only file gets one write, not one each 2 s

## 6. Every way out

- [x] 6.1 Test (Red): "Leaving a note saves it", "Closing a note with a conflict keeps its text"
- [x] 6.2 Message with its own id and no time limit, cleared when a view attaches
- [x] 6.3 Test (Red): "Quitting right after an edit of a note", "Quitting with a conflict in a note"
- [x] 6.4 Register the exit work and add the pending check in `src/App.tsx`

## 7. Live preview in the note editor

- [x] 7.1 Test (Red): "The note editor follows the live preview mode", "Frontmatter shows as source", "Links open from the editor"
- [x] 7.2 `livePreview({ frontmatter })`, the frontmatter lines without heading style (the test reads the computed style, and must fail first because of the bold heading), the mode button in the header without the key in its tooltip

## 8. Pinned notes and the panel around the view

- [x] 8.1 Test (Red): "The re-inject offer waits for the editor", "Edited pinned note offers re-injection", "Re-inject writes the refreshed note to the live session"
- [x] 8.2 Hold and release the offers (R10). Extra unit test: a held offer of a stopped session and of an unpinned note does not show
- [x] 8.3 Test (Red): "Open the panel and read a pinned note", "Pinning from the panel feeds the injection set", "Panel entry point hidden without a vault". Existing behaviour: reuse the tests that cover it and add the missing ones
- [x] 8.4 Test (Red): "Finder scope defaults to whole vault and toggles to the configured subdir". Existing behaviour, as in 8.3
- [x] 8.5 If the translation change is merged: `loaded: null` while the editor shows (D7), with a test. If not, write this task in the handoff of that change
- [x] 8.6 `docs/shortcuts.md` and `docs/patterns.md`: the key also switches a vault note between reading and editing

## 9. Review fixes, round 1

- [x] 9.1 Test (Red): "Closing a note after its choice showed keeps the message"
- [x] 9.2 `src/stores/savedDocs.ts`: the last detach raises the message of a conflict that was already on screen. Same defect and fix in `src/stores/scratchpad.ts`, with `src/components/scratchpad/scratchpadUnseen.test.tsx`

## 11. Frontend review fixes

- [x] 11.1 Test (Red): "Frontmatter does not show as a heading", "Keep mine is reachable with the keyboard"
- [x] 11.2 Fence the frontmatter in the reading view and for the translation; native `Tab` in the save notice and a way into it from the reading view
- [x] 11.3 Test (Red): "The editor opens where the reader was", "The reading view keeps its position"
- [x] 11.4 The first Edit opens at the first visible block; the reading view keeps its scroll; a notice does not move the text
- [x] 11.5 Screenshot check (copy, labels and classes): header of the note view (names, sizes, focus rings, wrapping, name tooltip) against `docs/design.md`

## 12. Walk fixes

- [x] 12.1 Test (Red): "An editor off screen takes no text" (walk finding: after a deletion the keys still went into the hidden editor and raised a false conflict)
- [x] 12.2 `src/components/editor/SavedDocView.tsx`: the hidden editor is not editable

- [x] 12.3 `@codemirror/view` 6.44.5: 6.44.4 has an endless loop when a key is typed with the cursor line off screen (FRI-833, walk finding). No unit test: the test DOM has no rendered viewport. Checked in 12.5
- [x] 12.4 `src/components/editor/SavedDocView.tsx`: focus through the editor, which puts its selection back; the raw element made WebKit scroll to the top
- [x] 12.5 Test (Red), new `src/lib/editorSelectionGuard.test.ts`: "Keys never reach an editor that lost the focus" (walk finding: the keys of the file picker went into the spec behind it)
- [x] 12.6 `src/lib/editorSelectionGuard.ts`, installed in `src/main.tsx`: an editor that loses the focus loses the DOM selection
- [ ] 12.7 Walk of 12.6: the file picker over a spec, a note and a file after `Edit` with the mouse, and the terminal after a click on a panel button
- [x] 12.8 Walk with a memory limit: `Keep mine` and `Load disk version` by keyboard in a long note, and a key typed after scrolling away from the cursor in a note, a file and the scratchpad

## 10. Verification

- [x] 10.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && GIT_CONFIG_GLOBAL=/dev/null cargo test && rtk proxy cargo fmt --check`
- [x] 10.2 `npx tsc --noEmit`, `npx vitest run`, `pnpm build`
- [x] 10.3 Walk in an isolated profile with a temporary vault: edit a note, change the file from a terminal with and without unsaved text, delete it, close the tab in conflict and quit in conflict
- [x] 10.4 Walk in WebKitGTK: focus after the key and the button, text scale of the panel, header at the smallest panel width, both themes
- [x] 10.5 `/frontend-review` on the note view
