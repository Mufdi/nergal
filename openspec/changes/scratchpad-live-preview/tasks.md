## 1. The write compares with the disk

- [x] 1.1 Test (Red): "A write with stale expected text leaves the file", "A write to a missing note creates nothing", "Two writes at once keep both intentions"
- [x] 1.2 `src-tauri/src/scratchpad/mod.rs`: `save_note(root, tab_id, content, expected)` over `save_if_unchanged`, behind one process lock, with the size limit
- [x] 1.3 `src-tauri/src/scratchpad/commands.rs`: `scratchpad_write_tab` takes `expected` and answers the outcome, `scratchpad_read_tab` answers `null` for a missing file, and both become async with `spawn_blocking`
- [x] 1.4 Test (Red): "An agent write meets a change after its read", "An agent write meets a deletion after its read", "A note over the size limit is not written"
- [x] 1.5 `src-tauri/src/ctl/commands/integrations/scratchpad.rs`: the core of the agent write takes the write as a parameter, passes the text it read as `expected`, and answers `tab_changed` when the file differs or is gone. `scratchpad_write_core` goes away

## 2. Watcher and startup cleanup

- [x] 2.1 Test (Red): "Crash recovery"
- [x] 2.2 `cleanup_orphan_tmps` also removes `.nergal-save-*.tmp`
- [x] 2.3 Remove `OwnWriteHashes`, its port and the tests named in plan.md (D6). The watcher reports every change of a note. Group 3 tests the behaviour

## 3. The editor follows the file

- [x] 3.1 Test (Red): "External edit refreshes a clean buffer", "External edit on a dirty buffer raises a soft conflict", "Debounced autosave". Reproduce FRI-790 first. The shared harness `src/test/scratchpadWorld.tsx` renders the real panel over a fake disk with holdable reads and writes, and mutes `selectionchange` like `src/test/markdownPreviewHarness.tsx:97-101`
- [x] 3.2 `src/lib/fileAutosaveRules.ts`: `TextRecord`, generic rules and the judge of a disk text (rule R5). The tests of the file editor stay unchanged and green
- [x] 3.3 `src/lib/savedText.ts`: the controller with rules R1 to R7
- [x] 3.4 `src/stores/scratchpad.ts`: one controller per opened note, projections (R9) and the drop rule (R6), watcher events to `diskChanged`
- [x] 3.5 `src/lib/storeText.ts`: the minimal change, the store annotation and the mapped cursor. `src/components/editor/CodeEditor.tsx` takes the minimal change and the annotation from there, and keeps its cursor rule
- [x] 3.6 `src/components/scratchpad/ScratchpadEditor.tsx`: attach to the controller of its tab. `src/components/editor/SaveNotices.tsx`: the notices of `CodeEditor`, used by both
- [x] 3.7 Test (Red): "Own-writes are suppressed", "A return to an earlier text is an outside change", "A return to the last text of the editor is an outside change". The fake disk reports every write, as the watcher does
- [x] 3.8 Fix what the three tests find

## 4. Interleavings of the save

- [x] 4.1 Test (Red): "The disk changes before the watcher reports it", "Typing during a save", "An outside change during a save"
- [x] 4.2 Complete the controller: one save at a time, the flag of R4, and the judge on a `changed` answer

## 5. Interleavings of the read

- [x] 5.1 Test (Red): "Typing during a refresh", "A late read of an old text is ignored", "Two reads answer in reverse order"
- [x] 5.2 Complete the controller: the revision of R3
- [x] 5.3 Test (Red): "Undo after an outside change", "A note deleted outside without unsaved text", "Typing while a deleted note leaves the list"
- [x] 5.4 The history rule of R2, the missing file of R5 and the drop rule of R6

## 6. Choosing a version

- [x] 6.1 Test (Red): "Keep mine writes the editor text", "Load disk version shows the disk text", "The disk changes again before the choice"
- [x] 6.2 Buttons of the notice, focus after the choice
- [x] 6.3 Test (Red): "Equal texts are not a conflict", "Keep mine restores a deleted note", "Discard note drops a deleted note"
- [x] 6.4 `src/stores/scratchpad.ts`: a delete event reads the file first, a tab with pending text stays in the list, `Discard note` drops it

## 7. Reads, errors and bytes

- [x] 7.1 Test (Red): "A failed save keeps the text", "Line endings are kept", "An unreadable note is not editable"
- [x] 7.2 Editor states for a read error and a save error, and a toast with its own `id` when the note has no editor
- [x] 7.3 Test (Red): "A citation into a note that was never opened", "A citation into a note with unsaved text"
- [x] 7.4 `src/components/search/VaultSearchModal.tsx`: the citation opens the controller, adds its line to the current text and saves. A read error shows a toast and writes nothing

## 8. Every way out

- [x] 8.1 Test (Red): "A tab switch right after typing", "Closing the panel right after typing", "A theme change keeps the edit". The first one also switches between two notes that both have unsaved text, and each file gets its own text
- [x] 8.2 `src/components/scratchpad/ScratchpadEditor.tsx`: save the own id on detach (R8), highlight style in a compartment, no remount on theme
- [x] 8.3 Test (Red): "A conflict waits in its tab", "Closing a tab saves first", "Closing a tab with a conflict asks"
- [x] 8.4 Tab mark in `src/components/scratchpad/ScratchpadTabBar.tsx`. `src/stores/scratchpad.ts` closes after the save, takes one close request per note at a time, and turns a close that cannot save into `Close without saving` in the notice (D9)
- [x] 8.5 Test (Red): "Closing a tab after a failed save asks"
- [x] 8.6 `src/components/editor/SaveNotices.tsx`: the button also in the notice of the save error
- [x] 8.7 Test (Red): "Quitting right after typing", "Quitting with a conflict"
- [x] 8.8 Exit flush: a second slot in `src/lib/fileWork.ts`, the check in `src/App.tsx:144`, saves for at most 2 s and then recovery copies
- [x] 8.9 Test (Red): "Changing the folder with unsaved text", "Changing the folder with a conflict"
- [x] 8.10 `src/components/settings/SettingsPanel.tsx`: Apply and Reset save the notes first, stop on pending text, and drop the clean controllers after the change

## 9. Preview extension: headings and the cursor line

- [x] 9.1 Test (Red): "Symbols follow the cursor", "A press does not move the text", "A long note styles only what shows". Tests of groups 9 to 11 use a bare CodeMirror view in `src/lib/livePreview/`
- [x] 9.2 `src/lib/livePreview/`: `previewMarkdown()` (D5) and `livePreview()` (D4) with the heading rule, the touched lines and the frozen press. The press ends on `mouseup`, on a move without buttons and on a key

## 10. Preview extension: inline and block constructs

- [x] 10.1 Test (Red): "Inline constructs", "Block constructs", "Fenced code"
- [x] 10.2 Marks, line classes and small inline widgets for bullet, box and rule. Colors come from the theme variables, and sizes are in `em`
- [x] 10.3 Test (Red): "Links show their text", "An underline that is being typed", "An image is not loaded". The first one also holds a link whose title spans two lines, which stays as source without an exception
- [x] 10.4 Links, wikilinks and bare addresses, outside code only. Reuse `WIKILINK_PATTERN` (`src/lib/markdown/remarkObsidianLinks.ts:5`)

## 11. Preview extension: links

- [x] 11.1 Test (Red): "Ctrl+click opens an address", "A plain click and an unsafe address open nothing"
- [x] 11.2 Move the address rules of `src/components/ui/ExternalMarkdownLink.tsx` into `src/lib/markdown/openMarkdownHref.ts`, and add the `obsidian` address there. `markdownLinkClicks` calls it through `openHref`, and works without `livePreview()`

## 12. Wiring: the editor and the switch

- [x] 12.1 Test (Red): "A heading shows while it is typed", "Viewing never writes", "Ctrl+click opens a wikilink". All three use the real editor of the scratchpad
- [x] 12.2 Mode atom, with live as the default. `src/components/scratchpad/ScratchpadEditor.tsx`: `previewMarkdown()` and `markdownLinkClicks` are always on, and only `livePreview()` goes in the mode compartment. The click handler of `src/components/scratchpad/obsidianWikilinkExtension.ts` becomes the `openWikilink` of `markdownLinkClicks`
- [x] 12.3 Test (Red): "The key switches the scratchpad", "The key outside the scratchpad", "An agent does not switch the scratchpad"
- [x] 12.4 `src/lib/markdownPreview.ts`: when `document.activeElement` is inside the scratchpad panel and no agent runs the action, switch the scratchpad mode. The focus is read live, never from focus events
- [x] 12.5 Test (Red): "The button switches the mode", "The mode survives a restart"
- [x] 12.6 Keep the mode atom in `localStorage` (an unknown value means live), `src/components/editor/LivePreviewToggle.tsx` in the `toolbar` of `src/components/scratchpad/ScratchpadPanel.tsx`, with the key in its tooltip
- [x] 12.7 `docs/shortcuts.md:182` and `docs/patterns.md:92`: the key also acts in the scratchpad. Line 69 of the root README: the watcher reports every change, and the editor compares it with the last text it read or wrote. No hashes of own writes

## 13. Review fixes, round 1

- [x] 13.1 Test (Red): "Discard note on the only note", "Close without saving on the only note". Both with commands that answer after 5 ms
- [x] 13.2 `src/components/scratchpad/ScratchpadPanel.tsx`: the panel starts at most one automatic create at a time
- [x] 13.3 Test (Red): "The reason of a failed read"
- [x] 13.4 `src-tauri/src/scratchpad/commands.rs`: the read command answers the whole error chain, through `read_tab_text(root, tab_id)`
- [x] 13.5 Test (Red): "Undo after Load disk version", "A conflict after a failed save", "Keep mine after the conflict is gone"
- [x] 13.6 `src/lib/storeText.ts` and `src/components/scratchpad/ScratchpadEditor.tsx`: the text of `Load disk version` is its own undo step. `src/lib/fileAutosaveRules.ts`: a conflict clears the save error. `src/lib/savedText.ts`: only a write that starts clears the timer
- [x] 13.7 `src/lib/livePreview/decorations.ts`: keep only the wikilinks and addresses that touch the visible part. Measured with a 154 KB line, no layout in the tests
- [x] 13.8 Test (Red): "Undo after Load disk version in a file tab". `src/components/editor/CodeEditor.tsx` has the same defect through the same helper
- [x] 13.9 `CodeEditor.tsx`: the same option as the scratchpad editor
- [x] 13.10 Test (Red): "A drag over a whole line takes its hidden symbols" (walk finding), then `src/lib/livePreview/decorations.ts`
- [x] 13.11 Test (Red): "An old list never adds a second note" (walk finding: 4 of 8 runs left two notes). `src/stores/scratchpad.ts`: an older list answer never replaces a newer one, and the store, not the render, decides whether a first note is needed
- [x] 13.12 Test (Red): "A discarded note leaves no message" (walk finding), then `src/stores/scratchpad.ts`: a view that closes announces only a note that still exists

## 14. Verification

- [x] 14.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings && GIT_CONFIG_GLOBAL=/dev/null cargo test && rtk proxy cargo fmt --check`
- [x] 14.2 `npx tsc --noEmit`, `npx vitest run`, `pnpm build`
- [x] 14.3 Walk in an isolated profile with its own scratchpad folder, never the notes of the user: type `## TEXT`, move through each construct, and change the file from a terminal with and without unsaved text
- [x] 14.4 Walk in WebKitGTK, which the tests do not cover: accents and `ñ` inside bold and in a heading, a drag selection over hidden symbols, up and down through headings, `leader Shift+M` and the button with the focus kept and no drag of the panel, the tooltip of a link, and both themes
- [x] 14.5 `/frontend-review` on the panel
