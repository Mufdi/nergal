# Plan: scratchpad-live-preview

## Decisions

**D1. One saved-text controller owns the text of a note, and the editor is a view of it.** The controller lives in the store, survives the editor, and holds the record: text, disk text, conflict, error, save in progress. It is built on the pure rules of the file editor (`src/lib/fileAutosaveRules.ts`), which already treat most interleavings.
- Lost: a refresh of the CodeMirror view from `scratchpadContentAtom`. It fixes the clean case only. The dirty flag, the debounce and the flush stay in three places that disagree, and that is how the losses below happen.
- Lost: a move of the scratchpad onto `src/stores/fileAutosave.ts`. That store is keyed by session and tab, and brings panel tabs, prunes and session roots. The scratchpad must not import session state (spec "No coupling with sessions or workspaces").

**D2. The write compares text, not a hash, and reuses `save_if_unchanged`.** It already compares twice, publishes with a rename, and never replaces a file that appeared. A lock around the note writes closes the gap between the last compare and the rename for writers inside Nergal. An outside writer keeps a gap of microseconds there, as in the file editor. That is accepted, because Linux has no rename that compares content.
- Lost: a hash as in `write_body_with`. The answer needs the disk text anyway, and the hash hides line-ending differences no better.

**D3. The theme and the mode change through compartments, never through a remount.** This removes the theme remount from the list of interleavings and keeps undo and cursor.
- Lost: the remount of today plus a saved history. More code for the same result.

**D4. Live preview is a view plugin with inline replacements, line classes and marks over `view.visibleRanges`.** No block widgets and no replaced line breaks, so no state field over the whole note is needed. A construct whose markup spans lines (a link with its address on the next line) stays as source.
- Lost: a state field. It must decorate the whole note on each change.

**D5. The parser is the GFM one without Autolink, Table, Subscript, Superscript and Emoji.** Strikethrough and task boxes need GFM. Autolink made one 231 KB paragraph of log lines parse in 8 s instead of 3 s. Bare web addresses are found with a pattern in the visible text instead. The rest is not rendered and would only change the colors of the source.
- Lost: the default parser. It has no `Strikethrough` and no `TaskMarker` node.

**D6. The own-write hashes go away, and the watcher reports every change.** The controller compares each report with its disk text, so its own write has no effect. The price is one more read per save.
- Lost: only the last hash, or a hash forgotten after a foreign text. Both swallow a report when an outside tool restores the last text of the editor. The second one still does it when both outside writes fall into one 200 ms window and a save saw the first.

**D7. `scratchpad_write_tab` keeps its name and gains `expected`.** The coverage table and the agent ledger do not change. An omitted `expected` means "only where no file is", so an old caller can never overwrite.

**D8. Text that a quit cannot save goes to the recovery folder that file tabs use.** Losing it silently would break the invariant.

**D9. A close that cannot save asks in the notice, not in a dialog.** The tab stays, becomes active, and the notice that shows, of the conflict or of the save error, gets `Close without saving`. Nothing queues, and no key confirms it.
- Lost: `confirm()`. Dialogs are at `z-50` (`src/components/ui/dialog.tsx:34`) and the panel at 55 (`src/components/scratchpad/ScratchpadPanel.tsx:96`), so the panel can cover the question. It also queues each call.

### States of a note

```mermaid
stateDiagram-v2
  [*] --> Clean: read
  Clean --> Clean: disk changed, show it
  Clean --> Dirty: typing
  Dirty --> Dirty: disk text equals the known one
  Dirty --> Clean: disk text equals the editor text
  Dirty --> Conflict: disk changed or file gone
  Dirty --> Saving: 300 ms, leaving the editor, quit
  Saving --> Clean: written
  Saving --> Dirty: written, typed meanwhile
  Saving --> Conflict: disk has other text
  Saving --> Failed: error
  Failed --> Saving: next edit, or a close request
  Failed --> [*]: Close without saving
  Conflict --> Saving: Keep mine, expects the reported text
  Conflict --> Clean: Load disk version
  Conflict --> [*]: Discard note or Close without saving
  Clean --> [*]: file gone
```

### Rules of the controller

- **R1.** The document of the view and the text of the record are equal after every synchronous step. A refresh changes the record and the view in the same step. If the view were updated later, the next key would send old text as an edit of the new disk text, and the compare would accept it.
- **R2.** The edit listener of the view ignores transactions that carry the store annotation. Those transactions stay out of the undo history. The exception is `Load disk version`: it replaces text of the user by a choice of the user, so it is one undo step of its own.
- **R3.** Each read and each save bumps a revision when it starts, so only the newest read can apply. A read answer from another revision is thrown away. When a save made it stale, the note is read again once no save runs. Typing does not bump it: the answer is then judged against the current text.
- **R4.** A watcher report during a save only sets a flag, and the note is read again after the save ends.
- **R5.** One pure function judges every disk text (from a read or from a `changed` answer) against the record, in this order. Equal to the known disk text: drop a stale conflict. If there is unsaved text and neither a timer nor a save runs, start the timer. A running timer is never restarted, because each own save produces such a report. Equal to the editor text: adopt, clean. No unsaved text: show it. Otherwise: conflict with that text. A missing file (`null`) with unsaved text is the conflict "deleted". Without unsaved text, or at the first open, the store reads the list again. `null` never opens as an empty note.
- **R6.** A click on `Close without saving` or `Discard note` drops the controller at once, with its unsaved text. In any other case a controller is dropped only when the list answered without its tab and it has no unsaved text, and its editor unmounts with the tab. Until then it takes keys as before, and unsaved text makes it the conflict "deleted". If the list still has the tab, the file came back, and the note is read again.
- **R7.** No timer or flush writes in conflict. Only `Keep mine` does, and it expects the text of the conflict.
- **R8.** Leaving the editor calls save on the controller of its own id, never through a ref of the current tab.
- **R9.** `scratchpadContentAtom`, `scratchpadDirtyAtom` and `scratchpadConflictAtom` are projections, written only by the store. The dirty projection means "pending": unsaved, saving, conflict or error. Agents rely on it for `note_dirty`. They stay writable atoms because two test files set them.

### Reusable pieces

| Piece | Interface | Next users |
|---|---|---|
| `src/lib/savedText.ts` | `createSavedText({ read, write, delayMs, onChange })` returns `record`, `open`, `edit`, `save`, `diskChanged`, `keepMine`, `loadDisk`, `drop`. `read` answers the text or `null`. `write` takes `{ content, expected }` and answers a `SaveOutcome` | FRI-791 adapts its hash inside `read` and `write`; FRI-792 uses `save_file_if_unchanged` |
| `src/lib/livePreview/index.ts` | `previewMarkdown()` (language), `livePreview()` (decorations), `markdownLinkClicks({ openHref, openWikilink })` | both |
| `src/lib/storeText.ts` | `applyStoreText(view, text)` and the store annotation | both |
| `src/components/editor/SaveNotices.tsx` | conflict, load error and save error, with `subject` `file` or `note` | both, and `CodeEditor` now |
| `src/components/editor/LivePreviewToggle.tsx` | `live`, `onToggle` | both |

## Verified codebase facts

Data loss, reproduced on 2026-12-28 with the real component in happy-dom, except where a line says "read":
- The editor reads the content atom only at mount (`src/components/scratchpad/ScratchpadEditor.tsx:94`). An outside change to a clean note left the old text in the editor, and the next autosave overwrote the file.
- `tabIdRef` changes during render (`src/components/scratchpad/ScratchpadEditor.tsx:81`), before the cleanup of the old tab reads it (`src/components/scratchpad/ScratchpadEditor.tsx:157`). The panel gives the editor no key (`src/components/scratchpad/ScratchpadPanel.tsx:115`). A switch within 300 ms dropped the text. If the new tab is dirty, the cleanup writes the old text into the new tab (read).
- A failed read is only logged (`src/stores/scratchpad.ts:184-186`) and the editor opens with `""`. Typing one key replaced the unreadable note.
- `persistTabContent` clears the dirty flag even when the user typed during the write (`src/stores/scratchpad.ts:194`) (read).
- The citation takes the cached text or `""` and writes the whole note (`src/components/search/VaultSearchModal.tsx:164-167`). The first tab is active before any note is read (`src/stores/scratchpad.ts:99`) (read).
- `scratchpad:tab-deleted` drops the text and the dirty flag (`src/stores/scratchpad.ts:318-327`) (read). The watcher sends it for a remove event even if the file exists again (`src-tauri/src/scratchpad/watcher.rs:109`) (read).
- The quit handler asks only about file tabs (`src/App.tsx:144`), and the exit flush has one slot, which the file store holds (`src/lib/fileWork.ts:11-15`).
- The folder change saves nothing first (`src/components/settings/SettingsPanel.tsx:221`), although the living spec asks for it.

Backend:
- `write_note` writes without a compare (`src-tauri/src/scratchpad/mod.rs:287-296`). `validate_target` refuses links and escapes (`src-tauri/src/scratchpad/mod.rs:175-210`).
- `save_if_unchanged(root, path, content, expected, loaded_target)` answers `Written`, `Changed { disk }` or `Missing` (`src-tauri/src/commands/files.rs:525-531`, `src-tauri/src/commands/files.rs:572-605`), and compares again right before the publish (`src-tauri/src/commands/files.rs:670-685`). It is `pub(crate)` and `commands` re-exports it (`src-tauri/src/commands/mod.rs:29`).
- Its temporary name is `.nergal-save-<uuid>.tmp` (`src-tauri/src/commands/files.rs:840-845`). The startup cleanup knows only `.scratch-*.md.tmp` (`src-tauri/src/scratchpad/mod.rs:385`). The watcher skips dotfiles (`src-tauri/src/scratchpad/watcher.rs:102`).
- The agent write reads, checks `expected_hash` and then writes without a compare (`src-tauri/src/ctl/commands/integrations/scratchpad.rs:313-337`). It passes no own-write hashes on purpose (`src-tauri/src/scratchpad/commands.rs:127-128`). `tab_changed` is its existing refusal. `write_body_with` shows the seam: the core takes the write as a parameter (`src-tauri/src/linear/vault_notes.rs:372-390`), so a test changes the file between the read and the write.
- The own-write hashes reach the agent commands through a port (`src-tauri/src/ctl/commands/integrations/ports.rs:132`, `src-tauri/src/ctl/commands/integrations/app_ports.rs:490`) and one test asserts on them (`src-tauri/src/ctl/commands/integrations/scratchpad_tests.rs:140-164`).
- `list_notes` hides a note over 1 MB (`src-tauri/src/scratchpad/mod.rs:242-244`), and the editor save has no limit.
- `scratchpad_read_tab` and `scratchpad_write_tab` are synchronous commands (`src-tauri/src/scratchpad/commands.rs:107`, `src-tauri/src/scratchpad/commands.rs:116`), so they run on the main thread. `save_file_if_unchanged` shows the async form with `spawn_blocking` (`src-tauri/src/commands/files.rs:534-550`).
- A process lock without `unwrap` exists in `src-tauri/src/recovery.rs:162-164`. `write_recovery_copy` accepts an unknown session and then uses the path as given (`src-tauri/src/recovery.rs:40-43`).

Frontend:
- `loadRecord`, `editRecord`, `nextWrite`, `keepMineWrite`, `startSave` and `endSave` are pure (`src/lib/fileAutosaveRules.ts:47-110`). Only `sessionId`, `path` and `target` of `FileRecord` belong to files. The rules keep the dominant line ending (`src/lib/fileAutosaveRules.ts:39-45`); a note with mixed endings gets the dominant one on the first edit.
- `endSave` answers a conflict for every `changed` (`src/lib/fileAutosaveRules.ts:103-104`), equal texts included. The controller applies R5 to that answer. The file store does not change.
- `applyStoreText` of the file editor restores line and column, not the mapped position (`src/components/editor/CodeEditor.tsx:77-96`). A line added above would move the cursor to other text.
- The conflict notice and its focus rule are in `src/components/editor/CodeEditor.tsx`.
- `leader shift+m` calls `toggleMarkdownPreview` (`src/stores/shortcuts.ts:663`), which knows only file tabs (`src/lib/markdownPreview.ts:87-92`). `isAgentInitiated` tells an agent run (`src/stores/shortcuts.ts:214`). The answer for agents depends on the file tab only (`src/lib/ctl/uiAction.ts:23-24`).
- The scratchpad is found in the DOM with `[data-floating-panel-id="scratchpad"]` (`src/hooks/useKeyboardShortcuts.ts:210`). `FloatingPanel` has a `toolbar` slot (`src/components/floating/FloatingPanel.tsx:35`, `src/components/floating/FloatingPanel.tsx:239`).
- Settings that belong to one view go to `localStorage`, not to the config (`src/stores/onboarding.ts:6-8`).
- `ExternalMarkdownLink` holds the address rules: `http`, `https`, `mailto` and `tel` open, `javascript`, `data` and `file` do nothing, other schemes show a toast (`src/components/ui/ExternalMarkdownLink.tsx:20-24`). Obsidian addresses go through `openObsidianHref` (`src/lib/markdown/obsidianMarkdown.ts`).
- The wikilink click works on the text of the line, so hidden symbols do not affect it (`src/components/scratchpad/obsidianWikilinkExtension.ts`).

CodeMirror, read in the sources and tried in a script:
- `markdown()` defaults to the CommonMark parser (`node_modules/@codemirror/lang-markdown/dist/index.js:407`). `extensions` accepts `{ remove: [...] }`, applied over the base (`node_modules/@codemirror/lang-markdown/dist/index.js:410-425`). All variants share the language data (`node_modules/@codemirror/lang-markdown/dist/index.js:56-58`), so list continuation and paste as link behave as today.
- Node names seen: `ATXHeading2` with `HeaderMark`, `SetextHeading2` with `HeaderMark` for the lone `-`, `StrongEmphasis` and `Emphasis` with `EmphasisMark`, `Strikethrough` with `StrikethroughMark`, `InlineCode` with `CodeMark`, `FencedCode` with `CodeMark`, `CodeInfo` and `CodeText`, `ListItem` with `ListMark`, `Task` with `TaskMarker`, `Blockquote` with `QuoteMark`, `HorizontalRule`, `Link`, `Image` and `Autolink` with `LinkMark` and `URL`. `[foo]` without an address is a `Link` without `URL`, and `[[Note]]` holds such a `Link`: hide symbols only when a `URL` child exists.
- A view plugin may not replace a line break or add a block decoration; it throws (`node_modules/@codemirror/view/dist/index.js:2870-2873`).
- The parser works in slices of 20 ms and goes on in the background (`node_modules/@codemirror/language/dist/index.js:534-540`). The plugin rebuilds also when the syntax tree changed, as the highlighter does (`node_modules/@codemirror/language/dist/index.js:1774`).
- In 20,000 headings the plugin visited 73 nodes and styled 36 lines.
- `Transaction.addToHistory.of(false)` over a change at the top keeps the undo of an edit below, and a compartment change keeps undo depth and cursor.
- The mouse selection reads the pointer position again on every move (`node_modules/@codemirror/view/dist/index.js:4959-4964`), so a layout shift during a press would select text. It ends on `mouseup` or on a move without buttons.
- The composition of an input method always sits on the line of the cursor, where nothing is hidden, so no special case is needed.
- happy-dom fires `selectionchange` inside the call and breaks CodeMirror updates with focus. The mute exists (`src/test/markdownPreviewHarness.tsx:97-101`). `posAtCoords` answers 0 there, so click tests stub `posAtCoords` and `posAndSideAtCoords`.

## Execution order

1. **Backend save** (`src-tauri/src/scratchpad/mod.rs`, `src-tauri/src/scratchpad/commands.rs`, `src-tauri/src/scratchpad/watcher.rs`, `src-tauri/src/ctl/commands/integrations/scratchpad.rs`). `save_note(root, tab_id, content, expected)` validates the target, refuses more than `MAX_NOTE_BYTES`, takes the lock and calls `save_if_unchanged`. Read answers `null` for a missing file. Risk: a deadlock or a frozen window. The lock is taken only inside `save_note`, never with another lock, and both commands become async. The compare in the agent write uses the text it read, and `Changed` or `Missing` becomes `tab_changed`.
2. **Rules** (`src/lib/fileAutosaveRules.ts`): split `TextRecord` out of `FileRecord`, make the functions generic, and add the judge of R5. Risk: the file editor. Its tests pass unchanged.
3. **Controller** (`src/lib/savedText.ts`), pure of React and Jotai.
4. **Store** (`src/stores/scratchpad.ts`): one controller per opened note, the projections, close, restore, delete, append and folder change. `reloadTabsFromBackend` keeps a tab that has pending text and no file. A conflict or an error of a note without an editor shows a toast with its own `id`.
5. **Editor** (`src/components/scratchpad/ScratchpadEditor.tsx`, `src/components/scratchpad/ScratchpadTabBar.tsx`): attach by tab, one view per tab, compartments for theme and mode, shared notices. Focus: after a choice and after a refused close it goes to the editor; after `Discard note` the next editor takes it at mount, as after a closed tab.
6. **Exit** (`src/lib/fileWork.ts`, `src/lib/flushBeforeExit.ts`, `src/App.tsx`): a second flush slot. It saves for at most 2 s, then writes recovery copies of what is left. Risk: a quit that hangs. The cap of 5 s stays.
7. **Live preview** (`src/lib/livePreview/`), then the switch and the links. Risk: untrusted addresses. The address rules move to one function that both the link component and the editor call, and only `Ctrl+click` reaches it.

The setting `scratchpad_path` can also change through an agent, without the frontend. Then a note with unsaved text meets a missing or different file in the new folder, and the compare turns that into a conflict. No text is lost, so no new event is added.

## Builder coordination

| Block | Groups | Files | Needs |
|---|---|---|---|
| Rust only | 1, 2 | `src-tauri/**` | nothing |
| Controller and editor | 3 to 8 | `src/stores/`, `src/lib/savedText.ts`, `src/lib/storeText.ts`, `src/lib/fileAutosaveRules.ts`, `src/lib/fileWork.ts`, `src/lib/flushBeforeExit.ts`, `src/App.tsx`, `src/components/{scratchpad,editor,settings,search}/`, `src/test/scratchpadWorld.tsx` | the command contract below |
| Preview extension only | 9 to 11 | `src/lib/livePreview/`, `src/lib/markdown/openMarkdownHref.ts`, `src/components/ui/ExternalMarkdownLink.tsx` | nothing; its tests use a bare CodeMirror view. The wikilink test needs the vault name, so it is in the wiring |
| Wiring | 12 | `ScratchpadEditor.tsx`, `ScratchpadPanel.tsx`, `obsidianWikilinkExtension.ts`, `src/lib/markdownPreview.ts`, `LivePreviewToggle.tsx`, docs | all the blocks above |

- The first three blocks share no file and can run at the same time. The last one runs after them.
- Command contract: `scratchpad_read_tab { tabId }` answers `string | null`. `scratchpad_write_tab { tabId, content, expected }` answers `{ status: "written" }`, `{ status: "changed", disk }` or `{ status: "missing" }`, and rejects with a text on an error. `scratchpad:tab-changed` keeps its payload.
- Existing Rust tests that change on purpose: `own_write_ring_absorbs_recent_hashes` and `own_write_ring_evicts_oldest_after_8` (`src-tauri/src/scratchpad/mod.rs:517-540`) go away with D6, and so does the own-write assertion of the agent tests. No open change locks them. `write_note` stays only for tests.
- `src/stores/scratchpadCtlWrite.test.ts` and `src/lib/ctl/scratchpadHandlers.test.ts` stay green without edits. They need `loadTabContentIfNeeded` and handlers that return their promise.
- `docs/patterns.md` has edits of another change in this worktree. Stage only the lines of this change.
- The panel headers start a drag on pointer down (`src/components/floating/FloatingPanel.tsx:233`). The mode button stops the pointer down from reaching the header, and keeps the focus of the editor by preventing the default of its own mouse down.
