## 1. Write only over the known version

- [x] 1.1 Test (Red): "An agent changed the file under the edit", "A deleted file is not created again by itself", "Windows line endings survive a save"
- [x] 1.2 Add the backend write that compares with the expected text, off the main thread, with its registration and ctl coverage row
- [x] 1.3 Keep the dominant line ending of the file in every save

## 2. Autosave

- [x] 2.1 Test (Red): "A pause saves the change", "Looking at a file does not write it", "Text typed during a save is saved too"
- [x] 2.2 Test (Red): "Hiding the tab saves at once", "A session switch saves in the right session"
- [x] 2.3 Add the pure rules and the record store, and cover random orderings of edit, save start, save end, hide and show (refresh start and end included) with a seeded generator
- [x] 2.4 Feed the rules from the editor: timer, Ctrl+S and hide

## 3. Conflicts and failures

- [x] 3.1 Test (Red): "Keep mine writes the user's text", "Load disk version drops the user's text", "A conflict survives hiding the tab"
- [x] 3.2 Test (Red): "Keep mine creates a deleted file", "A deleted file that came back"
- [x] 3.3 Test (Red): "A failed save keeps the text on screen"
- [x] 3.4 Show the conflict and error notices above the editor, with their buttons

## 4. Clean tabs follow the disk

- [x] 4.1 Test (Red): "A visible clean tab shows an agent change", "Typing during a refresh wins"
- [x] 4.2 Refresh a clean visible tab on a reported file change

## 5. Closing

- [x] 5.1 Test (Red): "Closing saves without asking", "Close unsaved tab confirms", "The dialog stays bound to its session"
- [x] 5.2 Test (Red): "An agent close never asks", "Agent closes that still work", "Plan with edits shows dot" (the last one passes today and sets the mark through the store)
- [x] 5.3 Test (Red): "Quitting saves pending text", "Restarting saves pending text"
- [x] 5.4 Save, then close or ask, in the user close action
- [x] 5.5 Turn the dot into a labelled close button
- [x] 5.6 Report a refused agent close as `effect: false` with the reason `tab_dirty`
- [x] 5.7 Flush pending text on quit and on both restart paths

## 6. Recovery copies

- [x] 6.1 Test (Red): "Quitting with a conflict leaves a copy", "Restarting with a failed save leaves a copy", "Closing the session leaves a copy"
- [x] 6.2 Test (Red): "No copy without unsaved text", "Show copy opens the folder", "An old copy the user never saw is kept", "A recovery copy that fails offers the text", "Recovery toasts are not replaced"
- [x] 6.3 Test (Red): "Quitting during a pending session delete", "A stuck save does not cost the copy", "A failed restart keeps the tabs" (through the window close handler, not only the flush function)
- [x] 6.4 Add the backend recovery copy, its index and the 30-day cleanup, with their registration and ctl coverage rows
- [x] 6.5 Write the copies at exit and before every session prune (closed tab, deleted session, deleted workspace)
- [x] 6.6 Show the toast after a session close and at the next launch

## 7. Review fixes

- [x] 7.1 Test (Red): "Saves pending text before the cleanup", "Leaves one copy of a tab in conflict", "Asks after at most 2 s, keeps the tab on Cancel and closes it on Discard", "Says that the load failed, keeps text and conflict"
- [x] 7.2 Test (Red): "A link into git or agent configuration is refused", "A protected file opened as itself is saved", and the existing "A path outside the root is refused", "A dangling symlink that ends outside the root is refused"
- [x] 7.3 Save, copy and prune the tabs of a session that the merge cleanup removes
- [x] 7.4 Limit the wait of a user close to 2 s
- [x] 7.5 Give a failed load its own notice
- [x] 7.6 Announce at the next launch a copy that the exit retried
- [x] 7.7 Refuse a path that came to lead into git or agent configuration after the tab read it
- [x] 7.8 Keep the text of a running save out of git's view

## 8. Verification

- [x] 8.1 `cd src-tauri && cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo fmt --check`
- [x] 8.2 `npx tsc --noEmit`, `pnpm test`, `pnpm build`
- [x] 8.3 Walk on the rendered app: type and pause, change tab and session at once, change the file from a shell under an edit and use both buttons, make the file read-only, close and quit right after typing, quit during a conflict and find the copy
