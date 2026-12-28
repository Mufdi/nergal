One builder does all groups, in order. The builder needs cargo.

## 1. Default pins

- [x] 1.1 Test (Red): "A new session stores the workspace default pins", "Picks follow the default pins without duplicates", "No default pins stores no pins" (Rust, new test module)
- [x] 1.2 Store `pinned_note_paths` in the session INSERT (plan step 1)
- [x] 1.3 Test (Red): "A second session sharing a default pin is reported", "Creating a session refreshes the note watch" (Rust, new test module)
- [x] 1.4 Compare the path-to-sessions map in `rebuild` and call the "session stored" function from both cores (plan step 1)
- [x] 1.5 Test (Red): "Only a running session gets the offer"
- [x] 1.6 Filter and name the offer in `src/stores/obsidian.ts` (plan step 1)

## 2. Store the picks

- [x] 2.1 Test (Red): "Picks are stored before the session opens", "Creation without picks is unchanged", "A failed pick keeps the session and raises one notice"
- [x] 2.2 Add `src/stores/sessionContext.ts` and await it in `spawnSession` (plan steps 2 and 3)

## 3. Existing picker behaviour

- [x] 3.1 Test (Red): "Keyboard flow", "Options follow the selected agent", "Zero installed agents skips the modal" (these pin current behaviour and pass before the change)

## 4. Context section

- [x] 4.1 Test (Red): "Both context rows are offered", "Only the configured integration shows its row", "No integration configured leaves the picker unchanged"
- [x] 4.2 Add `SessionContextRows.tsx` and `LinearIssueChipInput.tsx`, show each row only when configured, and forward the picks from `onPick` in `Sidebar.tsx` (plan steps 5 and 6)

## 5. Keyboard order

- [x] 5.1 Test (Red): "A late notes search does not move the current row"
- [x] 5.2 Test (Red): "Arrow keys reach the context searches after the add-shell row", "Enter in an empty context search creates the session", "Ctrl+Enter in a context search creates beside"
- [x] 5.3 Add the context rows, their identity and the focus effect to `AgentPickerModal.tsx` (plan step 6)

## 6. Focus sync

- [x] 6.1 Test (Red): "Typing in a clicked context search does not drive the picker", "Focusing a remove button makes its row current"
- [x] 6.2 Set the row index from focus in each context row

## 7. Picking

- [x] 7.1 Test (Red): "Notes are picked with the keyboard", "A second issue replaces the first", "Enter with typed text and no result does nothing"
- [x] 7.2 Apply the key contract to `VaultNoteChipInput.tsx` and `LinearIssueChipInput.tsx` (plan steps 4 and 5)

## 8. Current results

- [x] 8.1 Test (Red): "Enter never picks a result of earlier text", "A late result of cleared text never opens the list", "An exact identifier is listed first" (controlled search promises)
- [x] 8.2 Tie results to their text and rank the exact identifier first

## 9. Removing and closing

- [x] 9.1 Test (Red): "Removing a pick with the keyboard does not create the session", "Escape closes an open result list before the picker", "A reopened picker starts with no picks"
- [x] 9.2 Handle remove-button keys, focus after removal, `Escape` and the reset on open

## 10. Review round 1

- [x] 10.1 Test (Red): "The identifier of the picked issue keeps the pick", "A composing Enter does not pick", "A search with text opens its list again on focus"
- [x] 10.2 Keep the picked issue in the ranked matches, ignore composing keys and reopen the list on focus
- [x] 10.3 Test (Red): "The add-shell button keeps the keyboard"
- [x] 10.4 Make the add-shell row current on focus, and move to the new shell row after a click
- [x] 10.5 Hold one refresh lock from the read of the pins to the replacement of the watcher (checked by reading)
- [x] 10.6 Name the active option for screen readers, label the settings search, and correct the settings help text

## 11. Verification

- [x] 11.1 `npx tsc --noEmit` and `pnpm test` pass; component tests use Testing Library (`docs/conventions.md` "Component tests")
- [x] 11.2 `GIT_CONFIG_GLOBAL=/dev/null cargo test`, `cargo clippy -- -D warnings` and `rtk proxy cargo fmt --check` pass in `src-tauri`
- [x] 11.3 Walk (WebKitGTK, isolated profile): `↓`/`↑` through every row with one environment shell added; click each search and type; `Shift+Tab` to a remove button keeps the focus there; remove with `Enter` and keep navigating
- [x] 11.4 Walk: `Escape` closes an open list and leaves the picker open; the result lists are fully visible at the bottom of the picker
- [ ] 11.5 Walk: create with one default pin, one picked note and one issue on Claude Code; the first answer knows all three, no turn starts alone, the terminal has the focus, the tab chip shows the issue and both note tabs exist
- [ ] 11.6 Walk: the same on Codex; exactly one turn starts and carries all three; the issue's state in Linear is unchanged
- [x] 11.7 Walk: with two running sessions sharing a default pin and one stopped, editing the note offers exactly two re-injections, each naming its session
- [x] 11.8 Walk: the default-pins setting still searches, adds and removes notes with the keyboard
