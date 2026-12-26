## 1. Toggle and render

- [ ] 1.1 Test (Red): "A markdown tab opens in Source", "Preview renders unsaved text", "Only markdown names get the toggle"
- [ ] 1.2 Add the name check and the toggle action (plan step 1)
- [ ] 1.3 Add the toggle strip and preview surface, and hide the editor under it (plan steps 2 and 3)

## 2. Editor unaffected

- [ ] 2.1 Test (Red): "Undo and cursor survive the toggle", "Save works while Preview shows", "A disk change updates Preview"
- [ ] 2.2 Make the tests pass without changes to the autosave store

## 3. Conflicts

- [ ] 3.1 Test (Red): "A conflict is resolved from Preview"
- [ ] 3.2 Focus the preview after a conflict action while Preview shows

## 4. Line number opens

- [ ] 4.1 Test (Red): "A terminal link with a line shows Source", "The same line shows Source and does not move", "A dirty tab with a line shows Source", "A deep link with a line shows Source and one without keeps Preview"
- [ ] 4.2 Plan steps 4 (`sessionId` parameter) and 5

## 5. Mode per tab

- [ ] 5.1 Test (Red): "Two tabs keep their own mode", "A reopened tab starts in Source"
- [ ] 5.2 Drop the mode of a file tab on reopen

## 6. Preview content

- [ ] 6.1 Test (Red): "Frontmatter shows as a code block", "Frontmatter cannot close its own block", "Images and relative links are inert", "A large text is not rendered"
- [ ] 6.2 Add the frontmatter rewrite, the size limit and the memoized render

## 7. Keyboard and focus

- [ ] 7.1 Test (Red): "The chord switches the mode and moves the focus", "An agent switch does not take the focus", "An agent is told whether the toggle did anything", "The chord ignores other tabs and other zones"
- [ ] 7.2 Add the shortcut entry, the focus rule and the no-effect reason (plan steps 1, 3, 6 and 11)
- [ ] 7.3 Add the ledger rows in `ui_actions.rs` and `coverage.rs`, and the chord in `docs/patterns.md` (plan steps 7 and 8)

## 8. Obsidian links only open notes

- [ ] 8.1 Test (Red): "Open custom-scheme URI", "Links the app writes itself are accepted", "Other actions and forms are refused"
- [ ] 8.2 Test (Red): "Extra parameters and callbacks are refused", "Encoded separators stay inside the value"
- [ ] 8.3 Test (Red): "Wikilinks still open from a markdown view", "A refused link in a file shows a notice", "Open log file on macOS", "Open log file on Linux", "Open, reveal, and downloads resolve on Windows", "Notifications display on Windows when the AUMID is registered", "Health check does not require xdg binaries on Windows", "Notification + deep-link install prerequisites are recorded" (the log file and Windows scenarios need no new test)
- [ ] 8.4 Restrict the command and show the notice (plan steps 9 and 10)

## 9. Verification

- [ ] 9.1 `npx tsc --noEmit` and `pnpm test`
- [ ] 9.2 `cargo test --lib ctl`, `cargo test --lib obsidian`, `cargo test --lib config_misc` and `cargo clippy -- -D warnings`, through the batch wrapper
- [ ] 9.3 `rtk proxy cargo fmt --check`
- [ ] 9.4 Walk: scroll to the middle of a long markdown file, toggle twice; the editor scroll does not move
- [ ] 9.5 Walk: in Preview, arrow keys scroll, typing changes nothing, and text size and reading mode apply
- [ ] 9.6 Walk: after `leader shift+m` from the editor, typed letters do not reach the file or the terminal
- [ ] 9.7 Walk: a wikilink opens its note in Obsidian; a `[x](obsidian://new?vault=v&name=walk)` link shows the notice and creates no note
