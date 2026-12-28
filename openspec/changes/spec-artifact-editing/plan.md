# Plan: spec-artifact-editing

It builds on `openspec/changes/vault-note-editing/plan.md`. Rules named "V-R1" and so on are the rules there, unchanged.

## Decisions

**D1. All shown artifacts go through the document store, and only active ones offer Edit.** One read path gives late reads, refresh and states in one place. The read effect of `SpecPanel` goes away.
- Lost: the store only while the editor shows. The panel would have two owners of the text and a handover between them.

**D2. Unsent annotations block Edit.**
- Lost: annotations that follow the text. They are found by their quoted text, so an edit of that text loses the place without a word.
- Lost: a dialog that clears them. It destroys work of the user for a small edit.

**D3. Annotation mode pauses the poll.** The marks and an open popover sit on rendered elements, which a refresh replaces. Today the text also stays still while the panel is open.
- Lost: a refresh with the message "Annotations may be stale" of `AnnotatableMarkdownView`. It moves the text under the hand of the user.

**D4. `write_openspec_artifact` keeps its name and gains `expected`, around `save_if_unchanged`.** Nothing calls it today, so no caller breaks. The agent path has its own function and stays.
- Lost: `save_file_if_unchanged`. Its root is the session folder, and the openspec folder can be outside.

**D5. The change folder is judged after resolution.** The write accepts it only when its real parent is the `changes` folder and its name is not `archive`. One rule covers `archive/x`, `./archive/x`, an empty name and a link into the archive.
- Lost: more tests of the name as text, like `is_archived_change` alone. An empty name passes today and makes the whole `changes` folder the root.

**D6. A document can have an owner session.** The prune and cleanup paths save or copy the texts of that session, like the files. Notes of the vault have no owner.

```mermaid
stateDiagram-v2
  [*] --> Reading
  Reading --> Annotating: Annotate
  Annotating --> Reading: Annotate, Send. The poll reads again
  Reading --> Editing: Edit, active change, no unsent annotations
  Annotating --> Editing: Edit, no unsent annotations
  Editing --> Reading: Edit or key
  Editing --> Editing: Annotate gives the reason
  Editing --> Gone: file missing, nothing pending
  Reading --> Gone: file missing, nothing pending
  Gone --> Reading: file is back
```

### Rules

- **R1. Key of a document:** `spec`, session id, change name and artifact path. `SavedDocView` has it as its React key (V-R7b), and the edit flag of the tab holds it (V-R7).
- **R2. Reason not to edit**, first match wins: consolidated, archived, gone (`This file no longer exists.`), mixed line endings, unsent annotations. The spec has the other texts. `SavedDocView` and `EditToggle` get every text from their caller. The first four remove the edit flag, so they close the editor. Annotations are not a state of the document. They are tested once, when a press in the reading view would set the flag. The flag decides what shows, and a press in the editor always clears it.
- **R3. Unsent annotations** come from `specAnnotationMapAtom` at the key of the shown artifact. Never from `activeAnnotationsAtom`: when annotation mode ends, the scope goes to `null`, and that atom answers the annotations of the plan of the session. A key that is absent there counts as none: the block is a courtesy, not a protection of data, and the annotations keep their quoted text. The count effect of the panel changes to the same source, because today it writes the count of the plan into the badge of the artifact.
- **R4b. Held text first:** the change list of the backend decides which tabs exist, plus the artifacts of this session and change that hold unsaved text in the store. A change that the list no longer has counts as archived for its reasons (R2).
- **R4. Gone and load error** both show the existing `File not found` view, which already says that the change may have been moved or archived.
- **R5. Pause:** the handle has `setPaused`. While paused, no poll starts and the answer of a running one is dropped. The end of the pause polls at once. Saves go on, and they compare as always.
- **R6. Owner:** `copyBeforePrune(sessionIds)` saves for up to 2 s, writes a recovery copy for the rest, announces it, and hands a failed copy to the retry list of `src/stores/fileRecovery.ts`. `saveSession(sessionId)` only saves. `onSessionPruned` drops the documents of the session and their messages. The message of a text without a view names change and file, such as `demo/plan.md changed on disk`. A prune during an exit waits for the exit, so one text gets one copy. An exit during a prune waits for its copies too.
- **R7. Panel keys** skip `.cm-editor` and the body element of `SavedDocView` (V-R7c), where the user may still be typing.
- **R8. Recovery path:** `openspec/changes/<change>/<artifact>` with the session id. With an openspec folder outside the repository the path is only a label.

### Header

The order of `vault-note-editing`: name, status, date, Translate, live preview button (only while editing), Edit, then the annotation toolbar. Edit stays outside the toolbar, because the toolbar exists only for active changes. Consolidated and archived artifacts show Edit disabled with its reason. The `All specs` button goes above `SavedDocView`, so it shows in both views.

## Verified codebase facts (do not re-assume)

- The panel reads an artifact once: `src/components/spec/SpecPanel.tsx:385-413`. It fetches the change list once per change and session: `src/components/spec/SpecPanel.tsx:131-136`. So `status` can be old, and the write is the judge.
- `isEditable` is `status === "active"`: `src/components/spec/SpecPanel.tsx:146`. Two entry points start annotation mode, the event and the button: `src/components/spec/SpecPanel.tsx:247-257`, `src/components/spec/SpecPanel.tsx:327-337`. Both set the scope to `null` at the end.
- With a `null` scope, `activeAnnotationsAtom` falls back to the plan of the session: `src/stores/annotations.ts:39-52`. Spec annotations are keyed by change and path, without the session: `src/components/spec/SpecPanel.tsx:143`.
- Stored annotations are loaded when the artifact shows, and a failure leaves the key absent: `src/components/spec/SpecPanel.tsx:200-224`. The count effect uses `activeAnnotationsAtom`: `src/components/spec/SpecPanel.tsx:173-180`.
- `Escape` closes only the annotation toolbar, on purpose: `src/components/plan/AnnotatableMarkdownView.tsx:390-398`.
- `Backspace` and `Shift+arrows` skip only inputs and text areas: `src/components/spec/SpecPanel.tsx:438-458`. The bare `C`, `R` and `X` already skip the editor: `src/components/spec/SpecPanel.tsx:291-295`.
- `subTab` of a spec tab already holds the artifact tab, so the edit flag needs its own field: `src/components/spec/SpecPanel.tsx:94-104`.
- The panel is keyed by session: `src/components/spec/SpecContentWrapper.tsx:31-33`. The dirty callback is only ever called with `false`: `src/components/spec/SpecPanel.tsx:127-129`.
- The write resolves only `changes/<name>` and refuses `_master` and a missing folder, but not `archive/<name>` nor an empty name: `src-tauri/src/commands/openspec.rs:344-360`. It creates folders: `src-tauri/src/commands/openspec.rs:383-385`.
- The read falls back to `archive/<name>`: `src-tauri/src/commands/openspec.rs:304-309`. An archived folder has a date prefix, so a change that was archived reads as missing. Without an `archive` folder that fallback is an error today, because its base cannot be resolved: `src-tauri/src/fs_guard.rs:57-58`.
- The ctl write uses `writable_artifact_path` and `write_artifact_with` in `src-tauri/src/ctl/commands/git_files/openspec.rs`. Both stay as they are. `write_artifact_file` has no other caller than the old command and one test, `src-tauri/src/commands/files_webview_tests.rs:37-48`, so it goes away. That test then calls the new write for the window half, with the same assertion on the end of the link.
- `save_if_unchanged` keeps the end of a link inside its root, so the root is the change folder: `src-tauri/src/commands/files.rs:721-725`.
- Files save and copy per session: `src/stores/fileAutosave.ts:297-331`, `src/stores/fileAutosave.ts:352-355`, `src/stores/fileAutosave.ts:375-379`. The callers go through `src/lib/fileWork.ts:32-38`, which `vault-note-editing` turns into a list.
- The merged cleanup saves before it removes the worktree: `src/stores/git.ts:333-336`. A deletion copies before it prunes: `src/stores/pendingDeletes.ts:264-267`.
- Locked tests answer the read with a string or a rejection, and expect `File not found` and `Loading...`: `src/test/specTabsBackend.ts:20-49`.
- `write_openspec_artifact` is registered and has its coverage row: `src-tauri/src/ctl/coverage.rs:329-332`. The row stays: the agent command compares nothing and covers the same action.

## Execution order

1. **Backend.** `write_openspec_artifact {sessionId, changeName, artifactPath, content, expected}` answers `SaveOutcome`, async: folder rule (D5), `.md` only, then `save_if_unchanged` with the change folder as root. A missing change folder answers `Missing` when text was expected, so the autosave reaches the deleted conflict, and an error when none was, so `Keep mine` creates nothing. `read_openspec_artifact`: async, `null` for a missing file or change below a readable `changes` folder, with or without an `archive` folder. A traversal stays an error. Risk: the ctl write. Mitigation: its functions and tests do not change.
2. **Store.** Owner (D6, R6) and pause (R5) in `src/stores/savedDocs.ts`. The copy of a prune is shared with the exit code in `src/stores/savedTextWork.ts`.
3. **Panel.** The read effect, `content`, `loading` and `error` of `SpecPanel` give way to `SavedDocView`, with `AnnotatableMarkdownView` or `MarkdownView` as its reading child. Risk: the tab and late-read behaviour of the panel. Mitigation: `src/components/spec/SpecPanel.tabs.test.tsx` and its review file stay unchanged and green.
4. **Key and buttons.** The branch of `toggleMarkdownPreview` accepts the tab type `spec`. Edit, reasons (R2, R3), annotation entry points, panel keys (R7).
5. **Docs** and the translation wiring (`loaded: null` while the editor shows), if that change is already merged.

Accepted: a change moved by hand to `archive/<same name>`, without the date that the CLI adds, is still found by the read. Its notice comes and goes, and no text is lost. An agent has the same gap of microseconds as any outside writer between the last compare and the rename. A file that the hook of an agent reads during a save is complete, because the save publishes with a rename.

## Builder coordination

- Start after `vault-note-editing` is built. Builder A takes group 1 (Rust), Builder B the rest. They share no file.
- Harness: the one of `vault-note-editing`, with the real `SpecPanel` in `SpecContentWrapper`.
- Tests and the walk use a temporary repository, never this one.
- Comments say why, never what. App copy is English. No path of the machine in the repository.
