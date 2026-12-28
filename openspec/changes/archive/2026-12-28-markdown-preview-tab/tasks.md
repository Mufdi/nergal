## 1. Toggle and render

- [x] 1.1 Test (Red): "A markdown tab opens in Source", "Preview renders unsaved text", "Only markdown names get the toggle"
- [x] 1.2 Add the name check and the toggle action (plan step 1)
- [x] 1.3 Add the toggle strip and preview surface, and hide the editor under it (plan steps 2 and 3)

## 2. Editor unaffected

- [x] 2.1 Test (Red): "Undo and cursor survive the toggle", "Save works while Preview shows", "A disk change updates Preview"
- [x] 2.2 Make the tests pass without changes to the autosave store

## 3. Conflicts

- [x] 3.1 Test (Red): "A conflict is resolved from Preview"
- [x] 3.2 Focus the preview after a conflict action while Preview shows

## 4. Line number opens

- [x] 4.1 Test (Red): "A terminal link with a line shows Source", "The same line shows Source and does not move", "A dirty tab with a line shows Source", "A deep link with a line shows Source and one without keeps Preview"
- [x] 4.2 Plan steps 4 (`sessionId` parameter) and 5

## 5. Mode per tab

- [x] 5.1 Test (Red): "Two tabs keep their own mode", "A reopened tab starts in Source"
- [x] 5.2 Drop the mode of a file tab on reopen

## 6. Preview content

- [x] 6.1 Test (Red): "Frontmatter shows as a code block", "Frontmatter cannot close its own block", "Images and relative links are inert", "A large text is not rendered"
- [x] 6.2 Add the frontmatter rewrite, the size limit and the memoized render

## 7. Keyboard and focus

- [x] 7.1 Test (Red): "The chord switches the mode and moves the focus", "An agent switch does not take the focus", "An agent is told whether the toggle did anything", "The chord ignores other tabs and other zones"
- [x] 7.2 Add the shortcut entry, the focus rule and the no-effect reason (plan steps 1, 3, 6 and 11)
- [x] 7.3 Add the ledger rows in `ui_actions.rs` and `coverage.rs`, and the chord in `docs/patterns.md` (plan steps 7 and 8)

## 8. Obsidian links only open notes

- [x] 8.1 Test (Red): "Open custom-scheme URI", "Links the app writes itself are accepted", "Other actions and forms are refused"
- [x] 8.2 Test (Red): "Extra parameters and callbacks are refused", "Encoded separators stay inside the value"
- [x] 8.3 Test (Red): "Wikilinks still open from a markdown view", "A refused link in a file shows a notice", "Open log file on macOS", "Open log file on Linux", "Open, reveal, and downloads resolve on Windows", "Notifications display on Windows when the AUMID is registered", "Health check does not require xdg binaries on Windows", "Notification + deep-link install prerequisites are recorded" (the log file and Windows scenarios need no new test)
- [x] 8.4 Restrict the command and show the notice (plan steps 9 and 10)

## 9. The app window stays on the app

- [x] 9.1 Test (Red): "Loads away from the app page are refused", "The app page and its reload are allowed", "The dev server page is allowed only in a dev build"
- [x] 9.2 Test (Red): "Embedded frames keep loading", "A middle click on a link does nothing"
- [x] 9.3 Refuse other main-frame loads at WebKit's response decision and prevent `auxclick` on markdown links

## 10. Refused links

- [x] 10.1 Test (Red): "A refused custom link shows a notice", "An uppercase Obsidian link is checked like a lowercase one", "Stripped and relative links stay silent"
- [x] 10.2 Test (Red): "Open vault shows a notice when it fails", "Values that are not UTF-8 are refused"
- [x] 10.3 Show the notice for every refused custom link and refuse values that are not UTF-8

## 11. Render limits and nits

- [x] 11.1 Test (Red): "A long run without a blank line is not rendered", "Several runs add up", "A long run without an open bracket is rendered"
- [x] 11.2 Test (Red): "A long README and a changelog are rendered", "A big fenced log is rendered"
- [x] 11.3 Add the render cost budget
- [x] 11.4 Test (Red): "Frontmatter with a BOM or trailing spaces shows as a code block", "Loading an image does not open its link", "A render error shows a notice and Source still works"
- [x] 11.5 Test (Red): "A .markdown file has markdown highlighting", "A line open that leaves Preview focuses the editor", "An agent line open does not take the focus"
- [x] 11.6 Fix each case of 11.4 and 11.5

## 12. Blocks in markdown views

- [x] 12.1 Test (Red): "A code block keeps its lines", "Inline code stays inline", "A code block without a language can be annotated"
- [x] 12.2 Test (Red): "Deep headings are styled", "A list with a task item keeps its bullets"
- [x] 12.3 Draw blocks from `pre`, style h4 to h6, merge list class names, use real color tokens

## 13. Verification

- [x] 13.1 `npx tsc --noEmit` and `pnpm test`
- [x] 13.2 `cargo test --lib ctl`, `cargo test --lib obsidian`, `cargo test --lib config_misc` and `cargo clippy -- -D warnings`, through the batch wrapper
- [x] 13.3 `rtk proxy cargo fmt --check`
- [x] 13.4 Walk: scroll to the middle of a long markdown file, toggle twice; the editor scroll does not move
- [x] 13.5 Walk: in Preview, arrow keys scroll, typing changes nothing, and text size and reading mode apply
- [x] 13.6 Walk: after `leader shift+m` from the editor, typed letters do not reach the file or the terminal
- [x] 13.7 Walk: a wikilink opens its note in Obsidian; a `[x](obsidian://new?vault=v&name=walk)` link shows the notice and creates no note
- [x] 13.8 Walk (installed build): a middle click and the "Open Link" menu entry on a web link in Preview leave the app on screen; the browser panel, an artifact preview and a reload still work

## 14. Failed loads (found in the walk of 13.8)

- [x] 14.1 Test: "A link that cannot be reached leaves the app", "A failed load of the app page shows its error"
- [x] 14.2 Keep the app page when a load of another page fails before any response
