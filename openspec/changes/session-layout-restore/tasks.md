Read `implementation.md` first. It holds the verified anchors, the FRI-639 symbols this change uses, the execution order and the per-step plan. Build after FRI-639 (`session-panes`).

## 1. Storage

- [ ] 1.1 Test (Red): Rust tests in `src-tauri/src/db/session_layout.rs` with `Database::open_in_memory()` for "First start has no saved layout" (`get_session_layout` gives `None`), "A save replaces the row" (two saves, `SELECT COUNT(*)` is 1, the second `tabs` read back), "A corrupt row reads as no layout" (raw `UPDATE` to `{not json` gives `None`), "An invalid layout is rejected" (`version` 2 and 17 panes return `Err`, the stored row is unchanged); move the schema version assertion in `src-tauri/src/db/mod.rs` (`:858-864`) to 34
- [ ] 1.2 Create `src-tauri/migrations/034_session_layout.sql`: table `session_layout` (`id INTEGER PRIMARY KEY CHECK (id = 1)`, `layout TEXT NOT NULL` holding the JSON layout, `updated_at INTEGER NOT NULL` in Unix seconds), no `BEGIN`/`COMMIT`; register it in the `migrate()` array after `:298`
- [ ] 1.3 Create `src-tauri/src/db/session_layout.rs` (`SavedPane`, `SessionLayout`, `validate`, `get_session_layout`, `set_session_layout`) and declare it in `db/mod.rs` (`:382-390`)
- [ ] 1.4 Create `src-tauri/src/commands/session_layout.rs` with `get_session_layout` and `save_session_layout`; export it in `commands/mod.rs` and register both in `src-tauri/src/lib.rs` after `commands::reorder_workspaces`

## 2. Layout helpers

- [ ] 2.1 Test (Red): `src/lib/layoutPersistence.test.ts` (node env) for `serializeLayout` ("Serialize two panes and three tabs", "Serialize a single empty pane"), `planRestore` ("A full restore": panes `[s1 60, s2 40]` focused 1; "A deleted pane session is skipped": `[s1 30, s2 30, s3 40]` focused 2 with `s3` gone gives sizes `[50, 50]` and focus 1; "Completed and pending-delete sessions are skipped"; "Nothing left to show"; a kept pane session missing from the saved tabs is appended; `null` gives no tabs and no panes; `launchOrder` for "Start order" is `[s2, s1, s3]`), `restoredLayout` (ids continue from `nextPaneId`; no panes gives one empty pane), `isStartState`, and `gridHasText` (all-space cells false, one `"a"` cell true)
- [ ] 2.2 Implement `src/lib/layoutPersistence.ts` (implementation.md step 3), with no Jotai and no DOM import

## 3. Launch queue

- [ ] 3.1 Test (Red): `src/lib/launchQueue.test.ts` with fake timers for "Start order" (turns resolve in `enqueue` order), "The next start waits for output" (`turn(s1)` pending after `started(s2)` until `settled(s2)`), "A silent session times out" (8000 ms after `started` releases `s1`), "A failed start does not block the queue" (`settled` without `started`), "A session opened by the user skips the queue" (`turn(s3)` for an id not enqueued resolves at once), "A closed tab leaves the queue" (`drop(s1)` resolves its `turn` with `false` and `s3` is next), `settled` idempotent, and `onChange` reporting the waiting ids
- [ ] 3.2 Implement `src/lib/launchQueue.ts` (implementation.md step 4)

## 4. Save and restore stores

- [ ] 4.1 Test (Red): `src/stores/layoutPersistence.test.ts` (node env, `vi.mock("@/lib/tauri")` for `invoke`, fake timers, `beforeEach` resets `paneLayoutAtom`, `sessionTabIdsAtom`, `layoutRestoredAtom`, the launch modes and the module state) for "No save before the restore", "Two quick changes save once" (one `save_session_layout` call 500 ms after the second change), "An unchanged layout is not saved again", "Close saves a pending change" (`flushLayoutSave` invokes at once and clears the timer), "A full restore" through `restoreSessionLayoutAction` (layout, tabs, `continue` launch modes for the pane sessions only, queue order, zone `terminal`), "The restore runs once" (a second `restoreLayoutOnce` invokes `get_session_layout` once in total), "A session opened before the restore wins", and the tab subscriber dropping a waiting id that left the tabs; plus a `src/stores/panes.test.ts` case for `replaceLayoutAction` applying the collapse carry (1 → 2 panes seeds `__panes__`)
- [ ] 4.2 Create `src/stores/restoreQueue.ts` and add `replaceLayoutAction` to `src/stores/panes.ts` through `commitLayout`
- [ ] 4.3 Create `src/stores/layoutPersistence.ts` (implementation.md step 5)

## 5. Spawn wiring

- [ ] 5.1 Test (Red): covered by 3.1 (queue rules) and 2.1 (`gridHasText`); the wiring inside `terminalService` (DOM and IPC) is covered by walk 8.5 and 8.6
- [ ] 5.2 `src/components/terminal/terminalService.ts`: `turn` before `start_claude_session` in the `showInPane` spawn, `started` after it, `settled` on the first text from the attach snapshot or a channel update (entry flag stops the check), `settled` in the catch, `LaunchDroppedError` without a toast, `drop` in `destroy`

## 6. Pane components

- [ ] 6.1 Screenshot check: a pane waiting in the queue shows `Waiting to resume` centered in `text-xs text-muted-foreground`, and the terminal replaces it when the session starts
- [ ] 6.2 `src/components/terminal/TerminalPane.tsx`: the placeholder from `queuedLaunchIdsAtom`
- [ ] 6.3 `src/components/terminal/TerminalManager.tsx`: the pane-list effect applies the render's pane sizes instead of `equalSizes`; run the FRI-639 size tests unchanged

## 7. Wiring

- [ ] 7.1 Test (Red): covered by 4.1 ("Close saves a pending change", "The restore runs once"); the `App.tsx` close order is covered by walk 8.3
- [ ] 7.2 `src/components/layout/Sidebar.tsx` (`:434-435`): `void restoreLayoutOnce(ws)` after `setWorkspaces(ws)`
- [ ] 7.3 `src/App.tsx`: start the persistence in a mount effect; in the close handler (`:96-97`) prevent the close also when a save is scheduled, and run `flushPendingDeletes()` then `flushLayoutSave()` inside the existing 5 s race

## 8. Verification

- [ ] 8.1 `cd src-tauri && cargo clippy -- -D warnings && cargo test && cargo fmt --check` (format check of touched files only; never a bare `cargo fmt`)
- [ ] 8.2 `npx tsc --noEmit` and `pnpm test`
- [ ] 8.3 Walk, save and close: open 3 panes, drag the widths to about 50/25/25, focus pane 2, reorder two TopBar tabs, and quit within one second; start the app again; the panes, widths, focused pane and tab order match
- [ ] 8.4 Walk, widths: restore a 70/30 layout; the panes keep 70/30 and do not reset to 50/50
- [ ] 8.5 Walk, queue: restore 3 panes; the focused pane starts first, the others show `Waiting to resume` and start one after another once the previous agent draws its screen; `htop` never shows two agents booting at once
- [ ] 8.6 Walk, during the queue: click a tab that is in no pane; it starts at once. Close the tab of a waiting pane; that agent never starts
- [ ] 8.7 Walk, gone sessions: quit with 3 panes; while the app is closed, set one pane session's status to `completed` with `sqlite3` on the app database; start again; the other two panes restore with scaled widths and no error toast
- [ ] 8.8 Walk, first start: with no saved row, the app starts with one empty pane and the sidebar focused, as before
- [ ] 8.9 Comment audit: `git diff -U0 <FRI-639 build base> | grep -nE '^\+\s*(#|//|/\*|\*|\{/\*)'`; every added comment states a WHY
- [ ] 8.10 Path check: no real machine path in the change directory or the diff
