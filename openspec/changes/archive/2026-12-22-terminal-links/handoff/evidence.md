
## Build

- `cd src-tauri && cargo clippy --all-targets -- -D warnings`: Finished `dev` profile, no errors (one pre-existing `unused_dependencies` warning for `pulldown-cmark`).
- `cd src-tauri && cargo test`: `test result: ok. 2500 passed; 0 failed; 5 ignored`.
- `rtk proxy cargo fmt --check`: no output (clean).
- `pnpm exec tsc --noEmit`: `TypeScript: No errors found`.
- `pnpm test`: `Test Files 184 passed (184)`, `Tests 1949 passed (1949)`.

Deviations:
- New-tab id scheme: `openFileTab` uses `file:<rel>` (the file browser identity) and falls back to `file:<sessionId>:<rel>` only when a tab with that id already exists but did not match `findFileTab` (another session's tab), so it is never re-activated for this session.
- `paintCursor` widens the block cursor rect by the cell span; `cursorPlan` itself is unchanged.
- Group 1-2 backend work from the checkpoint commit was kept unchanged.
- Left unchecked: 6.6 (spec text at archive time) and walk items 7.4-7.11.

## Gates (orchestrator, base d8a9e651)
- work-gates.sh: 5 SKIP, 6a PASS, 6b PASS, 6c PASS, 6d PASS, Red locks PASS (11 files). B5 security REQUIRED (path match + an outbound/env pattern): covered by the batch security review (path resolver and URI opener are real boundaries).
- Builder: clippy clean, cargo test 2500 passed / 5 ignored, fmt clean, tsc clean, vitest 184 files / 1949 tests.

## Review fixes

- Finding 1 (`file://` without confirmation, free shell): Red `linkTarget.test.ts` failed to load (`normalizeDetected` missing), Green 4/4 after `linkTarget.ts` was wired into `linkTargetAt`; `file://` now becomes a path candidate confirmed by the resolver, free shells keep URLs only.
- Finding 2 (unsaved edits across sessions): Red `openFileTab.test.ts` 2 failed (dirty tab of another session got a second editor; relative path under another base), Green 12/12 after `findDirtyFileTabAnywhere`. A relative path only matches across sessions that share one base. design.md D8 records the cross-session rule and the `file:<sessionId>:<rel>` fallback id.
- Finding 3: `openFileTab.test.ts` case "gives a clean tab of another session its own second tab" pins the `taken` branch (passes; the branch existed).
- Finding 4: Red `wordRange.test.ts` failed to load, Green 4/4 with the pure `wordRangeIn` (also fixes an empty cell after a space selecting from the space).
- Finding 5: `openFileTabRepeat.test.ts` (same line twice: one tab, active, line unchanged) and the free shell cases in `linkTarget.test.ts`.
- Nits: Ctrl is `e.type === "keydown"` for the modifier's own events; `spansEqual` (Red `linkHoverSpans.test.ts`, Green 2/2) skips the repaint when the hover did not change; `LinkHover.osc8Uri` removed. Kept because locked tests use them: `splitPathSuffix`, `HoverAfter.forceCtrlFalse`, the `"drag-start"` event. `session_base_dir` is not merged with `resolve_session_cwd`: it must tell an unknown session (`Ok(None)`) from a database error, which `resolve_session_cwd` cannot.
- Verification: tsc clean; vitest 2084 passed, 7 failed (all in the sibling's `terminalProgressBar.test.ts` and `sessionScope.test.ts`); clippy clean, cargo test 2597 passed, fmt clean.


## Lock ruling (orchestrator)
- The review fixer added two cases to the locked `src/lib/openFileTab.test.ts` (cross-session dirty tab) and extended one import; no existing assertion changed. Accepted as review coverage and re-locked.
- Full suite after both agents: vitest 203 files / 2091 tests, cargo 2600 passed / 6 ignored, clippy clean, fmt clean, tsc clean.

## Security review fixes
- Security nit 3 (canonicalize before confinement): red `a_double_slash_absolute_path_is_rejected_even_when_it_points_inside_the_base` and `a_double_slash_cwd_hint_is_ignored` (both resolved a file); green after `is_network_path` and `lexically_within` run before any filesystem call. The backslash and outside-base cases were already rejected on Linux and are guards; on Windows the backslash form is a UNC path and is rejected by the same check.

## Close checks 2 (2026-12-21, installed deb e7bf916a)
Driven with xdotool and `nergal ctl` in the test-clui session "test panes 22": its quake shell for paths, free shell panes for URLs, a 60-line `src/walk40.js` and a 300-line `src/long300.js` created for the walk and removed after. Screenshots in the work folder walk-shots/close2/.
- 7.4 PASS: a plain click on the OSC 8 `docs link` opened the browser (Example Domain). Ctrl+click on the plain URL: user walk T5. Hover parts passed in the first close checks.
- 7.5 PASS: Ctrl+click `src/walk40.js:12:3` opens one tab at line 12; Ctrl+click `src/walk40.js:30` moves the same tab to line 30 (l3s.png, l5s.png). The missing path does not underline (first close checks).
- 7.6 PASS: a click on the `tel:` OSC 8 link opens nothing (no window title changed). The webview console is not reachable from the test harness; the single warning is covered by `linkClick.test.ts` ("warns once and opens nothing for tel:+1555").
- 7.7 PASS: a local HTTP server logged the request. Free shell pane, URL wrapped on 4 rows: Ctrl+click on row 3 requested the whole 261-character path (u2.png). Claude Code: its reply printed the URL as one OSC 8 link per row; plain hover and Ctrl+hover underline only the hovered row, and Ctrl+click on row 3 requested the whole path (263 characters, matching the 262 `y` Claude wrote), so the documented fragment limitation does not occur with the current Claude Code (cl4.png, cl6.png).
- 7.8 PASS, with `nano --mouse -c` (vim is not installed; nano reports its cursor position): a plain click moves nano to line 6 col 5 (na.png); Ctrl+click on `src/walk40.js:20` opens the tab at line 20 and nano stays at line 6 col 5 (nbx.png); Ctrl+Shift+click on the URL opens nothing and nano moves to line 3 col 14 (ncd.png).
- 7.9 PASS: Ctrl+hover a URL typed at the prompt underlines it while the caret keeps drawing and a selection on another row stays (ph-all.png); a wheel scroll over a hovered link clears the underline and leaves no stale one (ws-all.png); Ctrl+click `src/long300.js:12` twice with the editor scrolled to line 134 in between: the tab activates and does not scroll back (rr-all.png). Emoji part: first close checks.
- 7.10 PASS: after `中文` on a blue background the Ctrl+hover underline sits exactly under the URL cells (cjk-ul.png); CJK width passed in the first close checks.
- 7.11 PARTIAL: a clean tab opened from the file picker moves to line 42 on Ctrl+click `src/walk40.js:42`, one tab (e42s.png); a press on the left margin clears the underline, and a drag started on a link shows no underline during or after the drag (mg-all.png); Ctrl+click on `and/or` in `nano --mouse` reaches nano (line 4 col 9, ncd.png); Ctrl held, focus away, Ctrl released, back while output streams: no underline (ct-all.png).
- 7.11 DEFECT, unsaved tab: open `src/walk40.js`, type ` EDITX` on line 6 without saving, Ctrl+click `src/walk40.js:30`. One tab remains and the edit is kept, but the cursor moves to line 30 instead of staying (d1c.png before, d2c.png after). `tab.list` reports `dirty: false` for the edited tab: `CodeEditor` never reports a dirty state for file tabs (RightPanel wires `onDirtyChange` only for spec tabs), so `openTabAction` and `openFileTab` treat the tab as clean and move its line.
- Observation (right panel, not this change): with the right panel collapsed and a file tab already active, Ctrl+click on a path activates the new tab but the panel stays collapsed, because the layout preset changes only when the panel category changes.

## Walk fix round 6: unsaved edits of a file tab (2026-12-21)
Task numbers: the new group 7 sits before Verification, so the former 7.x, 8.x and 9.x are now 8.x, 9.x and 10.x (the defect above is task 8.11).
- RCA: `CodeEditor` (`src/components/editor/CodeEditor.tsx`) had no dirty output and `RightPanel.tsx` rendered file tabs straight into it; only spec tabs (`SpecContentWrapper`) called `setDirtyAction`. Every file tab stayed `dirty: false`, so `openFileTab` and `openTabAction` (`src/stores/rightPanel.ts`) took the edited tab as clean and merged `line: 30`; the `gotoLine` change rebuilt the editor from the stash (text kept) at line 30. `tab.list` read the same flag.
- Fix: `CodeEditor` reports dirty transitions against a baseline `Text` of the last read or written content (kept across rebuilds by file identity, moved on a successful save), on its first build, and clears on unmount. `FileTabEditor` (`src/components/editor/FileTabEditor.tsx`) forwards it to `setDirtyAction` for the session that owns the tab (optional `sessionId` on the action) and keys the editor by that session. Consequence for the walk: an edited file tab shows the unsaved dot instead of the close button and Ctrl+W refuses it until saved or undone, as spec tabs already did.
- Red b38fd21e: `codeEditorDirty.test.ts` 3 failed by assertion ("An edit typed in the file view counts as unsaved" x2, "Unsaved edits are never lost"); lock 6d4c885d. Found while fixing, Red first: da8f0173 `codeEditorDirtyRemount.test.ts` 2 failed by assertion (lock e947982b), d7d493db `codeEditorDirtySessionSwap.test.ts` 1 failed by assertion (lock 725b716e). All 6 pass after the fix 11fb41b0.
- Gates after the fix: tsc clean; pnpm test 318 files, 2755 passed; clippy --all-targets clean; cargo test 4842 passed, 6 ignored; fmt clean; 278 `.red-tests` entries match.
- Left for the orchestrator: 7.4 re-check on the installed deb.

## Close checks 3 (2026-12-21, installed deb12 of 7f8ce605)
- 7.4 PASS. A 60-line file `fix6-lines.js` (created for the check in the "test panes 22" worktree, removed afterwards) opened as a file tab with `tab.open`. A click at the end of line 10 and the typed text ` // EDIT unsaved`: the tab shows the unsaved dot and `tab.list` reports `dirty: true`. `fix6-lines.js:30` printed in the session's quake shell, Ctrl+click on it: still one file tab, the edit kept, the cursor on line 10, `dirty: true`. Ctrl+S: the dot goes away, `dirty: false`, the file on disk holds the edit. The same Ctrl+click again: the tab moves to line 30 (fix6-dirty-tab-ctrlclick.png, in the work folder walk-shots/close3/).

Task 8.11 (the 7.11 walk of before the round 6 renumbering): every part except the unsaved tab passed in close checks 2 (margin press and drag clear the underline, Ctrl+click on `and/or` in nano reaches the app, Ctrl held across Alt+Tab shows no underline, clean tab moves to line 42 with no second tab); the unsaved tab part passed in the re-check 7.4 on deb12 of 7f8ce605 (close checks 3). Complete.
