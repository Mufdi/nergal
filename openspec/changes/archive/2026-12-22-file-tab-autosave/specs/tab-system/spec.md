## ADDED Requirements

### Requirement: File tabs save by themselves

An editable file tab SHALL write its text to disk 1 second after the last change, and at once when the user presses Ctrl+S, when the tab is hidden for any reason (another tab, a tool panel, a collapsed panel, another session), when the user closes the tab, and when the app quits or restarts. The tab SHALL be marked unsaved exactly while its text differs from its disk reference: the text last read from disk into the tab or last written to disk by a save of the tab. Text typed while a save runs SHALL be saved by a later save. The saves of one tab SHALL run one at a time. A save SHALL reach the file of the session that owns the tab, also when another session is active. A save SHALL keep the line ending that the file uses most. Opening and hiding a tab without a change SHALL NOT write the file.

#### Scenario: A pause saves the change

- **GIVEN** the tab `foo.ts` is open and unchanged
- **WHEN** the user types ` EDITX` and 1 second passes
- **THEN** the file SHALL hold ` EDITX` and the tab SHALL NOT be marked unsaved

#### Scenario: Hiding the tab saves at once

- **GIVEN** the user typed ` EDITX` in `foo.ts` 100 ms ago
- **WHEN** the user shows another tab and returns
- **THEN** the file SHALL hold ` EDITX`, and the editor SHALL show ` EDITX`

#### Scenario: A session switch saves in the right session

- **GIVEN** sessions `s1` and `s2` each have a tab for `src/foo.ts`, and the user typed ` EDITX` in the tab of `s1` 100 ms ago
- **WHEN** the user switches to `s2`
- **THEN** the file of `s1` SHALL hold ` EDITX`, and the file and the tab of `s2` SHALL NOT change

#### Scenario: Text typed during a save is saved too

- **GIVEN** a save of ` EDITX` is running
- **WHEN** the user types ` MORE`, or restores the original text, and shows another tab before the save ends
- **THEN** once all saves end, the file SHALL hold exactly the last text of the tab, and the tab SHALL NOT be marked unsaved

#### Scenario: Quitting saves pending text

- **GIVEN** the user typed ` EDITX` in `foo.ts` 100 ms ago
- **WHEN** the user closes the app window
- **THEN** the file SHALL hold ` EDITX` before the app ends

#### Scenario: Restarting saves pending text

- **GIVEN** the user typed ` EDITX` in `foo.ts` 100 ms ago
- **WHEN** the app restarts, from Settings or by an agent or an update
- **THEN** the file SHALL hold ` EDITX` before the restart

#### Scenario: Windows line endings survive a save

- **GIVEN** the file holds `a\r\nb\r\n`
- **WHEN** the user types `X` after `a` and the tab saves
- **THEN** the file SHALL hold `aX\r\nb\r\n`

#### Scenario: Looking at a file does not write it

- **WHEN** the user opens `foo.ts`, waits 2 seconds and shows another tab
- **THEN** Nergal SHALL NOT write `foo.ts`

### Requirement: Autosave never overwrites another version

A save SHALL compare the file on disk with the disk reference of the tab in the same backend operation that writes, and SHALL write only when they are equal. When they differ, or the file no longer exists, the save SHALL write nothing and the tab SHALL enter conflict: it SHALL keep the user's text, stay marked unsaved, stop saving by itself, and show a notice above the text. The notice SHALL read `This file changed on disk. Autosave is paused.` with the buttons `Keep mine` and `Load disk version`, or `This file was deleted. Autosave is paused.` with the button `Keep mine`. `Keep mine` SHALL write the user's text over the version the notice reported; a newer version SHALL raise the conflict again. `Keep mine` on a deleted file SHALL create the file; when a file is there again, the conflict SHALL return as a changed file, and when its folder is gone the save SHALL fail with an error. `Load disk version` SHALL replace the text of the tab with the file. Either one SHALL end the conflict and give the editor the focus. When the disk version cannot be read, the text and the conflict SHALL stay and a notice SHALL read `Could not load the disk version: ` followed by the error. Ctrl+S during a conflict SHALL NOT write. The text and the conflict SHALL survive hiding the tab.

#### Scenario: An agent changed the file under the edit

- **GIVEN** the tab `foo.ts` was read as `A`, the user typed ` EDITX`, and an agent then wrote `B` to the file
- **WHEN** the tab saves
- **THEN** the file SHALL still hold `B`, the tab SHALL show `A EDITX`, be marked unsaved, and show `This file changed on disk. Autosave is paused.`

#### Scenario: Keep mine writes the user's text

- **GIVEN** that conflict
- **WHEN** the user chooses `Keep mine`
- **THEN** the file SHALL hold `A EDITX`, the notice SHALL go away, and the tab SHALL NOT be marked unsaved

#### Scenario: Load disk version drops the user's text

- **GIVEN** that conflict
- **WHEN** the user chooses `Load disk version`
- **THEN** the tab SHALL show `B`, the notice SHALL go away, and the tab SHALL NOT be marked unsaved

#### Scenario: A conflict survives hiding the tab

- **GIVEN** that conflict
- **WHEN** the user presses Ctrl+S, shows another tab, waits 2 seconds and returns
- **THEN** the file SHALL still hold `B`, and the tab SHALL show `A EDITX` and the notice

#### Scenario: A deleted file is not created again by itself

- **GIVEN** the user typed ` EDITX` in `foo.ts`, and the file is deleted before the save
- **WHEN** the tab saves
- **THEN** the file SHALL NOT exist, and the notice SHALL read `This file was deleted. Autosave is paused.`

#### Scenario: Keep mine creates a deleted file

- **GIVEN** the tab shows `This file was deleted. Autosave is paused.` and holds `A EDITX`
- **WHEN** the user chooses `Keep mine`
- **THEN** the file SHALL hold `A EDITX` and the notice SHALL go away

#### Scenario: A deleted file that came back

- **GIVEN** the tab shows the deleted notice, and an agent then creates the file with `C`
- **WHEN** the user chooses `Keep mine`
- **THEN** the file SHALL still hold `C`, and the notice SHALL read `This file changed on disk. Autosave is paused.`

#### Scenario: Says that the load failed, keeps text and conflict

- **GIVEN** the tab shows the changed notice and holds `A EDITX`, and the file cannot be read
- **WHEN** the user chooses `Load disk version`
- **THEN** a notice SHALL start with `Could not load the disk version: `, the tab SHALL still show `A EDITX` and the changed notice, and no notice SHALL start with `Not saved: `

### Requirement: Text that cannot be saved goes to a recovery copy

When the app quits or restarts, or a session is permanently closed (its tab was closed, or the session or its workspace was deleted, also by the cleanup after a merge), each file tab whose text could not be saved (a conflict, a failed save, or a save that did not end within 2 seconds of the exit) SHALL be written to a recovery copy in the app's own data folder, outside every repository, readable only by the user. A copy SHALL NOT replace an earlier copy. The exit SHALL NOT wait for an answer from the user. After a session close, a toast SHALL read `Unsaved text recovered: ` followed by the file name, with the file path below and a button `Show copy`. After a quit or a restart, the next launch SHALL show the same toast once for the copies of that exit; with more than one copy the title SHALL give the count as `N files` in place of the name. `Show copy` SHALL open the recovery folder in the system file manager, for one copy or more, and SHALL NOT open the copy itself. Text the user discarded SHALL NOT get a copy, and one exit SHALL make one copy of each unsaved text, also when the delete of its session is pending. A recovery toast SHALL also count the files of the same toast when it is still showing. At launch, copies announced more than 30 days ago SHALL be deleted. When a copy cannot be written outside an exit, the close or delete SHALL still complete, and an error toast SHALL read `Could not save a recovery copy: ` followed by the file name, with a button `Copy text` that puts the text on the clipboard. With more than one such file, one toast SHALL give the count as `N files`, and `Copy text` SHALL copy every text, each under a line with its file path. After the text is on the clipboard, a `Copied` toast SHALL show. Both recovery toasts SHALL stay until the user acts on them or dismisses them, and no other toast SHALL replace them. At exit, a copy that cannot be written SHALL NOT hold the exit or stop the other copies. When a restart does not happen after all, the tabs SHALL keep their text and their notices.

#### Scenario: Quitting with a conflict leaves a copy

- **GIVEN** the tab `foo.ts` holds `A EDITX` in conflict with the disk text `B`
- **WHEN** the user quits the app and opens it again
- **THEN** the file SHALL hold `B`, one recovery copy SHALL hold `A EDITX`, and one toast SHALL read `Unsaved text recovered: foo.ts`

#### Scenario: Restarting with a failed save leaves a copy

- **GIVEN** `foo.ts` is read-only and its tab holds ` EDITX`
- **WHEN** the app restarts
- **THEN** one recovery copy SHALL hold the text with ` EDITX`

#### Scenario: Closing the session leaves a copy

- **GIVEN** the tab `foo.ts` of session `s1` is in conflict, and `s1` was closed
- **WHEN** the undo time of the close ends
- **THEN** one recovery copy SHALL hold the text of the tab, and the toast SHALL show at once
- **AND** when the user undoes the close in time instead, no copy SHALL exist and the tab SHALL keep its text and its notice

#### Scenario: Quitting during a pending session delete

- **GIVEN** session `s1` was deleted, its undo time has not ended, and its tab `foo.ts` is in conflict
- **WHEN** the user quits the app
- **THEN** exactly one recovery copy SHALL hold the text of the tab, and the next launch SHALL announce it with a toast that names `foo.ts`

#### Scenario: A stuck save does not cost the copy

- **GIVEN** the save of `a.ts` never returns and the tab `b.ts` is in conflict
- **WHEN** the user quits the app
- **THEN** a recovery copy of each tab SHALL exist before the app ends, within 5 seconds

#### Scenario: A recovery copy that fails offers the text

- **GIVEN** the tab `foo.ts` of `s1` is in conflict with the text `A EDITX`, and the recovery folder cannot be written
- **WHEN** `s1` is deleted and its undo time ends
- **THEN** the session SHALL be deleted, an error toast SHALL read `Could not save a recovery copy: foo.ts`, and `Copy text` SHALL put `A EDITX` on the clipboard

#### Scenario: Recovery toasts are not replaced

- **GIVEN** `s1` has two tabs, `a.ts` with `TA` and `b.ts` with `TB`, whose recovery copies fail, and its delete also reports `Branch deleted`
- **WHEN** the undo time of the delete ends and 10 seconds pass
- **THEN** the error toast SHALL still show with the count 2, and `Copy text` SHALL put both `TA` and `TB` on the clipboard, each under its file path

#### Scenario: A failed restart keeps the tabs

- **GIVEN** the tab `foo.ts` is in conflict
- **WHEN** the user restarts from Settings and the relaunch fails
- **THEN** the tab SHALL still show its text and its notice

#### Scenario: Show copy opens the folder

- **GIVEN** the toast names one recovered file `page.html`
- **WHEN** the user presses `Show copy`
- **THEN** the system file manager SHALL be asked to open the recovery folder, and nothing SHALL open `page.html`

#### Scenario: An old copy the user never saw is kept

- **GIVEN** two copies that are 40 days old, one announced 5 days ago and one never announced
- **WHEN** the app launches twice
- **THEN** the first launch SHALL keep both and announce the second one, and both SHALL still exist after the second launch
- **AND** a copy announced 31 days ago SHALL be deleted at launch

#### Scenario: No copy without unsaved text

- **GIVEN** the tab `a.ts` is saved and the user discarded the tab `b.ts`
- **WHEN** the user quits the app
- **THEN** no recovery copy SHALL exist

#### Scenario: Saves pending text before the cleanup

- **GIVEN** the user typed ` EDITX` 100 ms ago in a tab of a session whose pull request was merged
- **WHEN** the user cleans the session up, from the Git panel or from the PR viewer
- **THEN** the file SHALL hold ` EDITX` before the worktree is removed

#### Scenario: Leaves one copy of a tab in conflict

- **GIVEN** the tab `foo.ts` of a merged session is in conflict with the text `A EDITX`
- **WHEN** the session is cleaned up
- **THEN** one recovery copy SHALL hold `A EDITX`, and the toast SHALL name `foo.ts`
- **AND** when the cleanup is refused, no copy SHALL exist and the tab SHALL keep its text and its notice

### Requirement: A failed save keeps the text

A failed write SHALL leave the previous content of the file whole. When the disk refuses a save, the editor SHALL stay on screen with the user's text, the tab SHALL stay marked unsaved, and a notice above the text SHALL read `Not saved: ` followed by the error. The next change, Ctrl+S or hide SHALL try again. A save that succeeds SHALL remove the notice.

#### Scenario: A failed save keeps the text on screen

- **GIVEN** the file `foo.ts` is read-only on disk
- **WHEN** the user types ` EDITX` and 1 second passes
- **THEN** the editor SHALL show ` EDITX`, the tab SHALL be marked unsaved, and the notice SHALL start with `Not saved: `
- **AND** the file on disk SHALL keep its content and its permissions
- **AND** when the file becomes writable and the user presses Ctrl+S, the file SHALL hold ` EDITX` and the notice SHALL go away

### Requirement: A clean file tab follows the disk

A file tab without unsaved changes SHALL read the file each time it shows. While it shows, it SHALL read the file again when an agent reports an edit of that file, with an absolute path or a path relative to the root of the session whose file the tab shows, and SHALL replace its text when it differs, keeping the cursor line and the scroll position when those lines still exist. Text the user types while that read runs SHALL NOT be replaced, and the disk reference SHALL then stay as it was.

#### Scenario: A visible clean tab shows an agent change

- **GIVEN** the tab `foo.ts` shows `A` without unsaved changes
- **WHEN** an agent writes `B` to the file and the change is reported with the absolute path `/work/proj/foo.ts`, while the tab holds the relative path `foo.ts`
- **THEN** the tab SHALL show `B` and SHALL NOT be marked unsaved

#### Scenario: Typing during a refresh wins

- **GIVEN** the tab `foo.ts` shows `A`, and a refresh that will return `B` is running
- **WHEN** the user types ` EDITX` before it returns
- **THEN** the tab SHALL show `A EDITX`
- **AND** when the tab saves, the file SHALL still hold `B` and the conflict notice SHALL show

## MODIFIED Requirements

### Requirement: Unsaved changes indicator
Tabs with unsaved modifications SHALL display a dot in the place of the close icon. The dot SHALL be a labelled close button and SHALL turn into the close icon under the pointer. A user close of a file tab SHALL save its pending text first. When that save succeeds the tab SHALL close without a question. When it fails, finds a conflict or does not end within 2 seconds, the tab SHALL stay open and a dialog SHALL ask `Discard unsaved changes?` with the file name in its body and the buttons `Discard` and `Cancel`. Plain Enter SHALL NOT confirm it. `Discard` SHALL close the tab and drop its text. A save that already runs when the user discards MAY still finish. `Cancel` SHALL keep both. The dialog SHALL act only on the session and the tab it opened for, and a repeated close request SHALL NOT open a second one. An agent close of a tab with unsaved changes SHALL be refused with the reason `tab_dirty`, without a dialog, unless it carries an explicit discard. An agent close of a tab without unsaved changes SHALL work as before.

#### Scenario: Plan with edits shows dot
- **WHEN** user modifies a plan in the editor
- **THEN** the plan tab shows a filled dot instead of the × close icon

#### Scenario: Close unsaved tab confirms
- **GIVEN** the tab `foo.ts` holds ` EDITX` and its save fails
- **WHEN** the user closes the tab and chooses `Cancel`
- **THEN** the tab SHALL stay open with ` EDITX`
- **AND** when the user closes it again and chooses `Discard`, the tab SHALL close

#### Scenario: Closing saves without asking
- **GIVEN** the user typed ` EDITX` in `foo.ts` 100 ms ago
- **WHEN** the user clicks the dot of the tab
- **THEN** the file SHALL hold ` EDITX`, the tab SHALL close, and no dialog SHALL open

#### Scenario: The dialog stays bound to its session
- **GIVEN** sessions `s1` and `s2` each have a tab for `src/foo.ts`, and the dialog is open for the tab of `s1`
- **WHEN** `s2` becomes active, the user requests the close once more and then chooses `Discard`
- **THEN** the tab of `s1` SHALL close, the tab of `s2` SHALL stay open, and no second dialog SHALL open

#### Scenario: An agent close never asks
- **GIVEN** the active tab `foo.ts` has unsaved changes
- **WHEN** an agent runs the `close-tab` action on the panel
- **THEN** no dialog SHALL open, the tab SHALL keep its text, and the result SHALL hold `effect: false` and the reason `tab_dirty`

#### Scenario: Agent closes that still work
- **GIVEN** the tab `a.ts` has no unsaved changes and the tab `b.ts` has them
- **WHEN** an agent runs the `close-tab` action on `a.ts`, and `tab.close` with `discard=true` on `b.ts`
- **THEN** both tabs SHALL close, and the file `b.ts` SHALL NOT receive the discarded text

#### Scenario: Asks after at most 2 s, keeps the tab on Cancel and closes it on Discard

- **GIVEN** the save of the tab `foo.ts` never returns
- **WHEN** the user closes the tab and 2 seconds pass
- **THEN** the dialog SHALL open, `Cancel` SHALL keep the tab with its text, and `Discard` SHALL close it
