# Plan: vault-note-editing

## Decisions

**D1. Two views, one key, one mode.** The tab holds an edit flag. Reading is `MarkdownView`, editing is the shared editor, and live preview or source stays the global `livePreviewAtom`.
- Lost: three views in a strip (Rendered, Live, Source). The key would need a third meaning, and the mode atom a second home.
- Lost: only the live preview editor, without a reading view. Tables, images, translations and Tab over links live in the reading view.

**D2. A store of open documents owns the texts, not the tab.** `src/stores/savedDocs.ts` holds one `createSavedText` per key while a view shows it or text is pending. Tabs keep no dirty flag, so nothing blocks a close, and text without a view announces itself.
- Lost: `src/stores/fileAutosave.ts` with a vault source. It is keyed by session, tab and target, and its prune and rename rules do not fit a note that several sessions can open.
- Lost: a copy of the scratchpad store. Its list of tabs, trash and folder change belong to it alone. Both now share the exit flush and the message, extracted as they are.

**D3. Outside changes come from a re-read every 2 seconds, not from a watcher.** One small read of one shown file. The safety does not depend on it, because each write compares the text.
- Lost: a new watcher per shown note. It needs a command pair, a lifetime and events, and a vault on a network mount may send none.

**D4. A new command `save_vault_note` around `save_if_unchanged`.** It has the double compare, the atomic publish and the link rules already.
- Lost: `write_body_with` of the issue notes. It compares a hash of the body and rewrites the frontmatter it parsed.
- Lost: `save_file_if_unchanged`. Its root is the session folder.

**D5. A view switch travels as an event that the mounted view answers.** Only the view knows whether the note can be edited, and why not.
- Lost: the key writes the tab flag. A read-only note would keep a flag that opens the editor later.

**D6. The editor stays mounted but invisible under the reading view, from its first use on.** `src/components/editor/CodeEditor.tsx:251` does the same, so undo, cursor and scroll survive.

**D7. Edit wins over a translation.** While the editor shows, the translation hook gets `loaded: null`, which hides its button and notice. Returning to the reading view brings it back when the text is the same.

```mermaid
stateDiagram-v2
  [*] --> Reading: open
  Reading --> Editing: Edit or key, note editable
  Reading --> Reading: Edit or key, read-only gives the reason
  Editing --> Reading: Edit or key
  Editing --> Reading: refreshed text became read-only and nothing is pending
  Reading --> Gone: file missing, nothing pending
  Editing --> Gone: file missing, nothing pending
  Gone --> Reading: file is back
  Reading --> [*]: other path, tab closed
  Editing --> [*]: tab closed, text saved or kept in memory
```

The states of the text (clean, dirty, saving, conflict, failed) are those of `openspec/changes/scratchpad-live-preview/plan.md`, unchanged.

### Rules

- **R1. Key of a document:** `vault`, workspace id and path. Two sessions of one workspace share the document. Two workspaces on one vault have two documents, and the compare at each write protects them.
- **R2. Attach and detach** follow `attachNote`: attach reads (one read), detach saves. A document without a view and without pending text is dropped.
- **R3. Poll:** the store reads the file by itself every 2 s while a view is attached, never two at a time, and not during a save or after a failed one. A failed save is retried by the next key, `Ctrl+S`, leaving or a quit. The poll only compares, and wakes the controller when there is news. Without a record, any text calls `open()`, and so does "no file" when the note is not marked gone yet. With a record, the answer is compared with the last state that the controller judged, and a difference calls `diskChanged()`. That state is "no file" in a deleted conflict or when gone, the text of the conflict in a changed one, and `disk` otherwise. An error is logged once until the next good read.
- **R4. Gone** is a flag of the store. Only the controller sets it, through `onMissing`. The poll never sets it: it compares and lets the controller read. Any read that answers text clears it, and so does a written save, before the record changes: `Keep mine` leaves the user in the editor. It shows only when nothing is pending, and it wins over a load error.
- **R5. Discard note** drops the document and creates a new one for the attached view at once. Its first read finds no file, so the note is gone and the poll waits for the file. A late timer, read or save of the dropped controller does nothing.
- **R6. Editable:** a path ending in `.md` and not shaped as an issue note, a file that is not gone, and `diskContent(loadText(disk)) === disk`. A record with pending text always keeps its editor, whatever the check says.
- **R7. Edit flag:** `tab.data.editing` holds the document key and counts only when it equals the shown key. `setTabPathAction` and `reopenTabAction` remove it. Every finished read that leaves the note read-only or gone removes it, the first read of a new document included. A read in progress does not, so a note never opens its editor by itself.
- **R7b. One view per document:** `SavedDocView` has the document key as its React key. The editor, its history, its cursor and "was used" never pass to another document. The tab id is not enough: a wikilink changes the path in the same tab, and two workspaces can have the same tab id.
- **R7c. Focus:** after a switch by the user, the focus goes to the shown view through `focusIfPanelZone`. When the editor closes by itself (gone, read-only), it goes to the element of `SavedDocView`, below the header, and the bare `P` and `O` keys ignore that element as target. A click on the header or on the text does not focus it. The user is still typing there. In any other zone the hidden editor is blurred. No key may reach an invisible editor.
- **R8. Read answers:** text, `null` only when the vault root resolves and the file is missing, an error for the rest.
- **R9. Exit:** save with the 2 s limit, then a recovery copy for each document that still has text no copy holds. The scratchpad does this today, so its functions move, not their behaviour.
- **R10. Re-inject offers:** a set of paths with an open editor. An offer for such a path is held per session, newest wins. The editor that hides or unmounts, also by a tab switch, starts the release: wait for its save, then 1 s for the watcher (200 ms of grouping), then take the path out and show what is held. An editor that opens again cancels the release. A held offer checks again that its session runs and still pins the note. Without an entry in `pinnedNotesMapAtom`, the pins of the session record count, as in `src/components/layout/TopBar.tsx:561`.

### Header

Order: name, Translate, live preview button (only while editing), Edit, Pin, Open in Obsidian. Below it: save notices, translation notice, content. The rule holds for the spec panel of FRI-792 too. The change that merges second does the wiring of D7.

`LivePreviewToggle` shows the key in its tooltip (`src/components/editor/LivePreviewToggle.tsx:30-33`). In a note that key switches the view, so the toggle gets an option to leave the key out.

## Verified codebase facts (do not re-assume)

- The controller calls `onMissing` and keeps its record when the file is gone and nothing is pending: `src/lib/savedText.ts:59-66`. The first read with `null` gives a load error and `onMissing`: `src/lib/savedText.ts:84-87`.
- `diskChanged()` without a record opens again and clears the error, so a poll there would flicker: `src/lib/savedText.ts:101-107`. A read during a save is repeated after it: `src/lib/savedText.ts:108-111`.
- A dropped controller ignores late answers and new saves: `src/lib/savedText.ts:116`, `src/lib/savedText.ts:136`, `src/lib/savedText.ts:205`.
- In conflict, each `diskChanged()` commits a new record: `src/lib/fileAutosaveRules.ts:122`. After a failed save, it schedules a new write: `src/lib/savedText.ts:65`. It logs each failed read: `src/lib/savedText.ts:122`. The compare of R3 avoids the three.
- `diskContent` writes the dominant line ending everywhere: `src/lib/fileAutosaveRules.ts:42-48`, `src/lib/fileAutosaveRules.ts:76-78`.
- Attach, detach and the message for a text without an editor: `src/stores/scratchpad.ts:235-254`, `src/stores/scratchpad.ts:158-174`. Save limit and recovery copies at exit: `src/stores/scratchpad.ts:406-415`, `src/stores/scratchpad.ts:436-463`.
- `src/lib/fileWork.ts:15-19` holds one note slot. A second registration replaces the first.
- The window close asks each store for pending work: `src/App.tsx:145-146`. The cap of the flush is 5 s, over the 2 s of the save.
- A recovery copy with an unknown session id keeps the path as given: `src-tauri/src/recovery.rs:40-43`.
- `ScratchpadEditor` builds its view in one effect with highlight and mode compartments, and applies store text in the same step as the store: `src/components/editor/useMarkdownEditor.ts:95-156` (moved there from `ScratchpadEditor` by this change). The scratchpad always takes the focus at mount: `src/components/scratchpad/ScratchpadEditor.tsx:58`.
- `invisible` does not take the focus away: `src/components/editor/CodeEditor.tsx:120-124`.
- Panel text scale needs a new measure in CodeMirror: `src/components/editor/textScaleMeasure.ts:8-11`.
- `Ctrl+S` outside an editor arrives as the event `nergal:save-file`: `src/stores/shortcuts.ts:706-707`.
- The bare `P` and `O` keys already ignore the editor: `src/components/obsidian/ObsidianNoteView.tsx:52-61`.
- Only the active tab is mounted, keyed by its id: `src/components/layout/RightPanel.tsx:516-520`. Tab state is not saved across a restart.
- `toggleMarkdownPreview` tests the scratchpad first, then file tabs: `src/lib/markdownPreview.ts:88-98`. The answer to an agent depends on `isMarkdownTab` alone: `src/lib/ctl/uiAction.ts:23-24`. Both stay true for an agent when the new branch asks `isAgentInitiated()`.
- The highlighter styles a frontmatter as a heading by itself, in both modes: the last two lines parse as a setext heading, and `src/lib/codemirrorHighlight.ts:78` makes them bold. It sits outside `livePreview()`: `src/components/editor/useMarkdownEditor.ts:117-118`.
- `livePreview()` takes no option today: `src/lib/livePreview/decorations.ts:263`. All nodes pass one `enter`: `src/lib/livePreview/decorations.ts:107-112`. Wikilinks and addresses come from the text, before the tree: `src/lib/livePreview/decorations.ts:87-95`.
- The frontmatter pattern is in `src/lib/markdownPreview.ts:56`. The parallel change moves it to `src/lib/markdown/frontmatter.ts` as `FRONTMATTER_PATTERN`. Use that name and place.
- `Ctrl+click` on a wikilink of an editor opens Obsidian: `src/components/scratchpad/obsidianWikilinkExtension.ts:14-17`.
- `read_vault_note` is synchronous and answers an error for a missing file: `src-tauri/src/commands/obsidian.rs:447-454`, `src-tauri/src/commands/obsidian.rs:509-516`. Two unit tests call `read_note_guarded`, which stays: `src-tauri/src/commands/obsidian.rs:551`, `src-tauri/src/commands/obsidian.rs:560`.
- `save_if_unchanged` answers `Missing` when the folder is gone and text was expected, an error when none was: `src-tauri/src/commands/files.rs:579-584`. It follows links and refuses an end outside the root: `src-tauri/src/commands/files.rs:698-730`. It creates no folder.
- A root that cannot be resolved is an error, not a missing file: `src-tauri/src/fs_guard.rs:57-58`. An absolute path inside the root is accepted, and `..` is refused: `src-tauri/src/fs_guard.rs:43-55`.
- The shape of an issue note is tested on the resolved path: `src-tauri/src/linear/vault_notes.rs:298-309`.
- A new command needs a row in `src-tauri/src/ctl/coverage.rs:452` style (`NotAgentFacing`) and a registration near `src-tauri/src/lib.rs:714`.
- The re-inject message has a fixed id per session and path: `src/stores/obsidian.ts:148-176`. Tests lock its text.
- Locked tests expect exactly one read of a note at mount, answered as a plain string, and the focus kept on a link: `src/lib/markdownLinkKeys.review.test.tsx:242-252`.

## Execution order

1. **Backend.** `read_vault_note` becomes async with R8. `save_vault_note {workspaceId, path, content, expected}` answers `SaveOutcome`: resolve the target, require `.md`, refuse `is_note_shaped` on the resolved target, then `save_if_unchanged`. `resolve_save_target` becomes `pub(crate)`. Risk: a missing parent folder must answer `Missing`, so a `None` target goes on to `save_if_unchanged`. The requested path must end in `.md` too.
2. **Shared pieces, with the scratchpad green after each.** `src/stores/savedTextWork.ts`: save limit, exit copies, message without a view. The file work slot becomes a list. `src/components/editor/useMarkdownEditor.ts`: view creation, both compartments, links, theme, store text, moved out of `ScratchpadEditor`. The caller passes its handle, extra extensions (the mention picker, the text scale), the font size, the first cursor, the focus rule and the selection callback. Risk: changed scratchpad behaviour. Mitigation: no scratchpad test changes in this step.
3. **Store.** `src/stores/savedDocs.ts` with R1 to R5 and R9.
4. **View.** `src/components/editor/SavedDocView.tsx` (notices, load error, gone message, invisible editor, reading view as a child) and `EditToggle.tsx`. `ObsidianNoteView` uses them. A load error now shows in the panel instead of a toast. Risk: a refresh replaces a focused link. The reading area takes the focus then, through `focusIfPanelZone` with `tabIndex={-1}`.
5. **Key, flag and preview option.** The branch in `toggleMarkdownPreview` dispatches a cancelable event and returns whether a view took it. `livePreview({ frontmatter: true })` skips nodes and links that start inside the block. A second small extension, on in both modes, puts a class on the lines of the block, and its theme rule takes weight, color and decoration away from the spans of the highlighter. The pattern reads only the first 64 KB.
6. **Re-inject offers** (R10), docs, and D7 if the translation is already merged.

Accepted: an outside writer has a gap of microseconds between the last compare and the rename, as in the file editor. A vault root changed in Settings with pending text gives a save error, and the text stays. A rename in Obsidian looks like a deletion. A link to an issue note opens the editor, because the view knows only the path. Its first save is refused, and the text stays with the error.

## Builder coordination

- Builders A (group 1, Rust) and B (the rest) share no file.
- Harness for B: a sibling of `src/test/scratchpadWorld.tsx` that mounts the real `ObsidianNoteView` over a fake disk with holdable reads and writes. FRI-792 reuses it.
- Tests use temporary folders. The walk uses an isolated profile with a temporary vault, never the vault of the user.
- Comments say why, never what. App copy is English. No path of the machine in the repository.
