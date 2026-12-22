# Plan: file-tab-autosave

## Decisions

- **The compare and the write are one backend call.** Alternative: read in the frontend, compare, then write. It lost because an agent can write between the two calls. The remaining window inside the backend call is a few microseconds and is accepted.
- **The text of a hidden tab lives in a session-keyed store only while it is unsaved or a save runs.** Alternative: keep edited editors mounted. It lost because the panel renders one tab.
- **The rules are pure functions over one record per tab** (text, disk reference, save running, conflict, error), and the editor and timers only feed them. Tests then cover orderings without timers. A record gets a new identity when its tab is discarded, so a late save cannot touch a reopened tab.
- **A failed write keeps the old content**: write a temporary file next to the target and rename it over the resolved target. It keeps the permissions and writes through a symlink. A rename ignores a read-only target, so the target is first opened for writing, without truncating; when that fails, the save fails and nothing changes. When the folder does not allow a new file, it fails with an error. A dangling symlink counts as a deleted file, and `Keep mine` writes through it, as the save does today. Alternative: truncate and write, as today; a full disk then leaves half a file, and the retry reads it as a foreign change.
- **The recovery copy is written by the backend** into the app data folder with mode 0600 and a unique name, and an index names the original path and the time the user was told, empty until then. Alternative: hold the exit with a dialog. The user declined it.
- **1 second, not the 300 ms of the scratchpad.** Each save of a source file can start a rebuild or a hot reload.

```mermaid
stateDiagram-v2
  Clean --> Pending: edit
  Pending --> Saving: 1 s, Ctrl+S, hide, close, quit
  Saving --> Clean: written, text unchanged
  Saving --> Pending: written, text changed meanwhile
  Saving --> Failed: disk error
  Saving --> Conflict: disk differs or file gone
  Failed --> Saving: edit, Ctrl+S, hide
  Conflict --> Saving: Keep mine
  Conflict --> Clean: Load disk version
```

## Verified codebase facts

- The editor saves only on Ctrl+S, and its text and baseline live in component refs: `src/components/editor/CodeEditor.tsx:87`, `src/components/editor/CodeEditor.tsx:104`. The unmount effect clears the mark: `src/components/editor/CodeEditor.tsx:129`. A save error replaces the editor: `src/components/editor/CodeEditor.tsx:237`.
- The panel mounts only the active tab: `src/components/layout/RightPanel.tsx:484`. Every hide path unmounts the editor. A theme change rebuilds the view inside the component.
- `FileTabEditor` resolves the session that owns the tab and keys the editor by it: `src/components/editor/FileTabEditor.tsx:13`. The tab's own `sessionId` is the one that reads and writes the file.
- File tab ids repeat across sessions, so a record needs the owner session and the tab id. `sessionScopedMapAtom` prunes a map at permanent close: `src/stores/sessionScope.ts:28`.
- The write command overwrites without a check and does not create folders: `src-tauri/src/commands/files.rs:504`, `src-tauri/src/commands/files.rs:513`. Two tests pin that core: `src-tauri/src/commands/files_webview_tests.rs:16`, `src-tauri/src/commands/files_review_tests.rs:56`. The command is synchronous, so it runs on the main thread.
- The read command returns the raw text: `src-tauri/src/commands/files.rs:414`. The editor text type splits on every line ending and joins with a line feed, so a save today turns Windows line endings into line feeds: `node_modules/@codemirror/state/dist/index.js:608`.
- Scratchpad precedent: debounce, flush on unmount, conflict banner: `src/components/scratchpad/ScratchpadEditor.tsx:26`, `src/components/scratchpad/ScratchpadEditor.tsx:149`.
- The quit handler returns early unless a delete or a layout save is pending: `src/App.tsx:138`. Both restart paths skip it and call `flushBeforeExit`: `src/lib/flushBeforeExit.ts:7`, `src/lib/relaunchApp.ts:4`, `src/lib/restartListener.ts:5`. So the flush and the copies live in `flushBeforeExit`, and any record (unsaved, saving, failed or in conflict) counts in the early check.
- `flushBeforeExit` starts the pending deletes at once, in one `Promise.all`, under one 5 s cap: `src/lib/flushBeforeExit.ts:4`, `src/lib/flushBeforeExit.ts:11`. Each delete prunes the session's maps before it calls the backend: `src/stores/pendingDeletes.ts:218`. An agent restart waits 6 s: `src-tauri/src/ctl/commands/integrations/restart.rs:7`.
- Prune hooks return nothing and are not awaited: `src/stores/sessionScope.ts:43`.
- An open by path picks the program by extension and has already failed silently once: `src-tauri/src/updater.rs:402`.
- The backend starts its cleanup at the close request and ends the window after 8 s: `src-tauri/src/lib.rs:457`.
- A closed session is pruned 5 s later: `src/stores/sessionTabs.ts:234`. The copy is made before the prune; a prune hook exists: `src/stores/sessionScope.ts:24`.
- The current save writes through symlinks, and a test pins it: `src-tauri/src/commands/files_webview_tests.rs:13`.
- Agent file changes arrive as `files:modified` with the session id and the path: `src-tauri/src/hooks/server.rs:2360`, `src/stores/hooks.ts:319`. The path is what the tool sent, usually absolute; file tabs hold relative or absolute paths. `findFileTab` already compares three spellings: `src/lib/openFileTab.ts:12`. The root is the one of the tab's own `sessionId`. An edit through a shell command or a Codex patch gives no event; the comparison at save time still protects the file.
- `closeTab` reads the active session when it runs, returns `tab_dirty`, and the user action ignores that: `src/stores/rightPanel.ts:200`, `src/stores/rightPanel.ts:212`, `src/stores/rightPanel.ts:224`. The tab button and the shortcut use that action: `src/components/ui/TabBar.tsx:152`, `src/stores/shortcuts.ts:560`.
- Agents close tabs by two routes: `tab.close` (`src/lib/ctl/layoutHandlers.ts:301`) and `ui.action` with `close-tab`, inside `runAgentInitiated` (`src/lib/ctl/uiAction.ts:50`). The second answers `effect: true` without a case in `noEffectReason`: `src/lib/ctl/uiAction.ts:12`.
- `confirm()` queues a second request instead of dropping it: `src/lib/confirm.ts:85`.
- A dirty tab renders a dot without a click handler: `src/components/ui/TabBar.tsx:291`.
- Three existing test files assert the manual save or that hiding clears the mark: `src/components/editor/codeEditorDirty.test.ts`, `src/components/editor/codeEditorDirtyRemount.test.ts`, `src/components/editor/codeEditorDirtySessionSwap.test.ts`. The test-writer updates what this change replaces and says so.

## Execution order

1. Backend: a write command with the expected state (a text, or "missing"), off the main thread, that answers written, changed (with the disk text), missing, or an error. Then the recovery copy command, its index and its 30-day cleanup. Risk: comparing text decoded in two ways; both sides are the raw file text.
2. Pure rules and the record store. Risk: two meanings of a missing record; a record exists while the text is unsaved, a save runs, or a conflict is open.
3. Editor: feed the rules, one timer per tab, flush on hide, notice rows, line endings, refresh of a clean tab.
4. Close flow, exit flush, recovery and the toast at launch. Exit order: take a snapshot of every record, leave the records in place, try the saves for at most 2 s, copy what is not saved and await the copies, and only then run the pending deletes and the layout save, all inside the cap. The exit marks the copied records, and a delete that the exit runs neither copies nor announces a marked record, so each text gets one copy, announced at the next launch. A failed relaunch clears the marks. If the app is still running afterwards (a failed relaunch), the tabs still hold their text. Each copy settles on its own: one that fails is logged and stops nothing. A save that ends after its copy was made leaves an extra copy, which loses nothing. Before a prune outside an exit (closed tab, deleted session, deleted workspace), the caller awaits the copies first; a prune hook alone is not enough. A copy that fails there keeps its text in a list of failed copies outside the session maps, and the close or delete still completes. One toast stands for the whole list. An entry leaves the list when `Copy text` copied it or when a later copy of it succeeds, never on a dismiss, because the library gives no callback for it. The exit tries the listed texts once more. The toast of recovered copies accumulates file names until `Show copy` is pressed. Both recovery toasts have their own `id` and stay until the user acts; the toast type has no duration today, and the library default is 6 s (`src/stores/toast.ts:6`, `node_modules/sileo/dist/index.mjs:23`). Without records both paths keep today's synchronous timing, which tests pin (`src/stores/sessionTabsReopen.test.ts:90`, `src/lib/relaunchFlush.test.ts:37`, `src/lib/restartFlush.test.ts:45`). With records, the check for a reopened session (`src/stores/sessionTabs.ts:225`) runs again after the await, and a copy still being written counts as pending work at exit. Risk: `closeTab` stays synchronous for agents; only the user action waits for the save.
5. `TabBar` dot button and the `ui.action` answer.
