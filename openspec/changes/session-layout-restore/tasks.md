Read `implementation.md` first. It holds the verified anchors, the FRI-639 symbols this change uses (built and merged), the execution order and the per-step plan.

## 1. Storage

- [ ] 1.1 Test (Red): Rust tests in `src-tauri/src/db/session_layout.rs` with `Database::open_in_memory()` for "First start has no saved layout" (`get_session_layout` gives `None`), "A save replaces the row" (two saves, `SELECT COUNT(*)` is 1, the second `tabs` read back), "A corrupt row reads as no layout" (raw `UPDATE` to `{not json` gives `None`), "An invalid layout is rejected" (`version` 2 and 17 panes return `Err`, the stored row is unchanged), "A duplicate pane session is rejected" (panes `[s2, s2]` return `Err`, the stored row is unchanged); move the schema version assertion in `src-tauri/src/db/mod.rs` (`:864`) to 34
- [ ] 1.2 Create `src-tauri/migrations/034_session_layout.sql`: table `session_layout` (`id INTEGER PRIMARY KEY CHECK (id = 1)`, `layout TEXT NOT NULL` holding the JSON layout, `updated_at INTEGER NOT NULL` in Unix seconds), no foreign keys, no `BEGIN`/`COMMIT`; register it in the `migrate()` array after `:298`
- [ ] 1.3 Create `src-tauri/src/db/session_layout.rs` (`SavedPane`, `SessionLayout`, `validate` with the duplicate pane session check, `get_session_layout`, `set_session_layout`) and declare it in `db/mod.rs` (`:382-390`)
- [ ] 1.4 Create `src-tauri/src/commands/session_layout.rs` with `get_session_layout` and `save_session_layout`; export it in `commands/mod.rs` and register both in `src-tauri/src/lib.rs` after `commands::reorder_workspaces` (`:597`)

## 2. Layout helpers

- [ ] 2.1 Test (Red): `src/lib/layoutPersistence.test.ts` (node env) for `serializeLayout` ("Serialize two panes and three tabs", "Serialize a single empty pane"), `planRestore` ("A full restore": panes `[s1 60, s2 40]` focused 1; "A deleted pane session is skipped": `[s1 30, s2 30, s3 40]` focused 2 with `s3` gone gives sizes `[50, 50]` and focus 1; "Completed and pending-delete sessions are skipped"; "Nothing left to show"; "A duplicate session is restored once": panes `[s1 40, s2 30, s1 30]` and tabs `[s1, s2, s1]` give panes `[s1, s2]` and tabs `[s1, s2]`; a kept pane session missing from the saved tabs is appended; `null` gives no tabs and no panes; `launchOrder` for "Start order" is `[s2, s1, s3]`), `restoredLayout` (ids continue from `nextPaneId`, `focusedIndex` from the plan), and `isStartState`
- [ ] 2.2 Implement `src/lib/layoutPersistence.ts` (implementation.md step 3), with no Jotai and no DOM import

## 3. Launch queue

- [ ] 3.1 Test (Red): `src/lib/launchQueue.test.ts` with fake timers for "Start order" (turns resolve in `enqueue` order), "The next start waits for output" (`turn(s1)` pending after `started(s2)` until `settled(s2)`), "A silent session times out" (8000 ms after `started` releases `s1`), "A failed start does not block the queue" (`drop` of the in-flight id releases the next one), "A session opened by the user skips the queue" (`turn(s3)` for an id not enqueued resolves `true` at once), "A closed tab leaves the queue" (`drop(s1)` while waiting resolves its `turn` with `false` and `s3` is next), `isQueued` and `queued()` for waiting and in-flight ids, `started` and `settled` no-ops for an id not in flight, `settled` idempotent, and `onChange` reporting the waiting ids
- [ ] 3.2 Implement `src/lib/launchQueue.ts` (implementation.md step 4)

## 4. Save and restore stores

- [ ] 4.1 Test (Red): `src/stores/layoutPersistence.test.ts` (node env, `vi.mock("@/lib/tauri")` for `invoke`, fake timers, `beforeEach` resets `paneLayoutAtom`, `sessionTabIdsAtom`, `layoutRestoredAtom`, `focusZoneAtom`, the launch modes, the queue and the module state) for "No save before the restore", "Two quick changes save once" (one `save_session_layout` call 500 ms after the second change), "An unchanged layout is not saved again", "Close saves a pending change" (`flushLayoutSave` invokes at once and clears the timer), "Close waits for a save in flight" (the mocked `invoke` returns an unresolved promise; `flushLayoutSave` resolves only after it resolves, and `hasPendingLayoutSave` is true meanwhile), "A full restore" through `restoreLayoutOnce` with an immediate `nextFrame` (layout, tabs, `continue` launch modes for the pane sessions only, queue order, zone `terminal`), "The restore runs once" (a second `restoreLayoutOnce` invokes `get_session_layout` once in total), "A session opened before the restore wins" (layout keeps `[s7]`, and `save_session_layout` runs 500 ms later with panes `[s7]`), "First start changes nothing" (`null` layout: the `paneLayoutAtom` value is the same object, tabs empty, zone unchanged, no save after 1000 ms), "A failed read restores nothing" (`get_session_layout` rejects: `restoreLayoutOnce` resolves without throwing, the start layout and empty tabs stay, and a later tab change saves), and the pane subscriber dropping a queued id that leaves the panes (a plain activation that replaces the focused pane's session, and `closePaneAction`); plus a `src/stores/panes.test.ts` case for `replaceLayoutAction` applying the collapse carry (1 → 2 panes seeds `__panes__`)
- [ ] 4.2 Create `src/stores/restoreQueue.ts` and add `replaceLayoutAction` to `src/stores/panes.ts` through `commitLayout`
- [ ] 4.3 Create `src/stores/layoutPersistence.ts` (implementation.md step 7)

## 5. Spawn wiring

- [ ] 5.1 Test (Red): `src/components/terminal/gatedSpawn.test.ts` (node env) with a real `createLaunchQueue` and fake timers: the body does not run before `turn` resolves; `report.started` calls `started` after the start; a body that throws before `report.started` drops the key and the next queued id gets its turn; a body that throws after `report.started` drops the key too; a dropped waiting id never runs the body and never calls `onFailure`; any other error calls `onFailure` once; `report.output` settles once on the first update with a non-blank cell and ignores blank updates and later updates; a second `runGatedSpawn` of the same key while the first waits returns at once and the body runs once; `report.queued` is false for an id that is not enqueued; `gridHasText` (all-space cells false, one `"a"` cell true)
- [ ] 5.2 Implement `src/components/terminal/gatedSpawn.ts` (implementation.md step 5)
- [ ] 5.3 `src/components/terminal/terminalService.ts` (implementation.md step 8): `gated` option passed only by `showInPane`; `runGatedSpawn` replaces `pending.add` and the `try/catch/finally` of `showTerminal`; the host is read again after the turn; `report.started`, `report.output` on the attach snapshot and each channel update; the deferred focus guard on the final focus; `setDeferredFocusGuard`; `drop` in `destroy`

## 6. Pane components

- [ ] 6.1 Test (Red): `src/components/terminal/userResize.test.ts` (node env, injected `nextFrame`): `isMarked` is false before `mark`; true after `mark`; still true after a second layout change before `release`; false after `release` and the next frame; `release` without `mark` stays false
- [ ] 6.2 Implement `src/components/terminal/userResize.ts` (implementation.md step 6)
- [ ] 6.3 `src/components/terminal/TerminalManager.tsx`: the resize gate on `ResizableHandle` (capture-phase `pointerdown` and `keydown`) and on window `pointerup`/`keyup`; `onLayoutChanged` writes only while marked; the reset effect applies the stored sizes through `panesRef` with deps `[idKey, minSize, groupRef]`; register the deferred focus guard
- [ ] 6.4 `src/components/terminal/TerminalPane.tsx`: the `Waiting to resume` placeholder from `queuedLaunchIdsAtom`
- [ ] 6.5 Screenshot check: a pane waiting in the queue shows `Waiting to resume` centered in `text-xs text-muted-foreground` on the terminal background, and the terminal replaces it when the session gets its turn

## 7. Wiring

- [ ] 7.1 Test (Red): covered by 4.1 ("Close saves a pending change", "Close waits for a save in flight", "The restore runs once", "A failed read restores nothing"); the `App.tsx` close race and the `Sidebar.tsx` call are covered by walks 8.4 and 8.9
- [ ] 7.2 `src/components/layout/Sidebar.tsx` (`:435`): `void restoreLayoutOnce(ws)` after `setWorkspaces(ws)`
- [ ] 7.3 `src/App.tsx`: start the persistence in a mount effect; in the close handler (`:97`) prevent the close also when `hasPendingLayoutSave()`; inside the existing 5 s race (`:99-102`) run `Promise.all([flushPendingDeletes(), flushLayoutSave()])`

## 8. Verification

- [ ] 8.1 `cd src-tauri && cargo clippy -- -D warnings && cargo test`
- [ ] 8.2 `cd src-tauri && rustfmt --check --edition 2024 --config skip_children=true` on each touched Rust file (`src/db/mod.rs`, `src/db/session_layout.rs`, `src/commands/mod.rs`, `src/commands/session_layout.rs`, `src/lib.rs`); never a bare `cargo fmt`
- [ ] 8.3 `npx tsc --noEmit` and `pnpm test`
- [ ] 8.4 Walk, save and close: open 3 panes, drag the widths to about 50/25/25, focus pane 2, reorder two TopBar tabs, and quit within one second; start the app again; the panes, widths, focused pane and tab order match
- [ ] 8.5 Walk, widths: maximize the window, drag 2 panes to about 70/30, and quit. Start the app (it opens at 1200×800): the panes show the widest split the minimum pane width allows. Maximize: the panes show 70/30. Quit, start, and maximize again: still 70/30
- [ ] 8.6 Walk, queue and focus: restore 3 panes; the focused pane starts first, the others show `Waiting to resume` and start one after another once the previous agent draws its screen; `htop` never shows two agents booting at once. Restore again, click a waiting pane, then open the command palette before its turn: when it starts, the palette keeps the keyboard focus
- [ ] 8.7 Walk, during the queue: click a tab that is in no pane; it starts at once. Close the tab of a waiting pane; that agent never starts. Restore again, focus a waiting pane, and click another session in the sidebar; the replaced session never starts from the queue and stays in the TopBar tabs
- [ ] 8.8 Walk, gone sessions: quit with 3 panes; while the app is closed, set one pane session's status to `completed` with `sqlite3` on the app database; start again; the other two panes restore with scaled widths and no error toast
- [ ] 8.9 Walk, first start: with no saved row, the app starts with one empty pane and the sidebar focused, as before; quit without a change and start again: still the same
- [ ] 8.10 Comment audit: `git diff -U0 <FRI-641 build base> | grep -nE '^\+\s*(#|//|/\*|\*|\{/\*)'`; every added comment states a WHY
- [ ] 8.11 Path check: no real machine path in the change directory or the diff
