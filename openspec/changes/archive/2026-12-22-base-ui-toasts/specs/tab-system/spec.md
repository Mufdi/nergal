## MODIFIED Requirements

### Requirement: Text that cannot be saved goes to a recovery copy

When the app quits or restarts, or a session is permanently closed (its tab was closed, or the session or its workspace was deleted, also by the cleanup after a merge), each file tab whose text could not be saved (a conflict, a failed save, or a save that did not end within 2 seconds of the exit) SHALL be written to a recovery copy in the app's own data folder, outside every repository, readable only by the user. A copy SHALL NOT replace an earlier copy. The exit SHALL NOT wait for an answer from the user. After a session close, a toast SHALL show the title `Unsaved text recovered`, the file path below it and a button `Show copy`. After a quit or a restart, the next launch SHALL show the same toast once for the copies of that exit; with more than one copy the text below the title SHALL read `N files: ` followed by the paths. `Show copy` SHALL open the recovery folder in the system file manager, for one copy or more, and SHALL NOT open the copy itself. Text the user discarded SHALL NOT get a copy, and one exit SHALL make one copy of each unsaved text, also when the delete of its session is pending. A recovery toast SHALL also count the files of the same toast when it is still showing. Closing a recovery toast without pressing its button SHALL reset its count, so the next one lists only newer files. At launch, copies announced more than 30 days ago SHALL be deleted. When a copy cannot be written outside an exit, the close or delete SHALL still complete, and an error toast SHALL show the title `Could not save a recovery copy`, the file path below it and a button `Copy text` that puts the text on the clipboard. With more than one such file, the text below the title SHALL read `N files: ` followed by the paths, and `Copy text` SHALL copy every listed text, each under a line with its file path. Closing the toast without pressing `Copy text` SHALL NOT drop the text: the app SHALL still try to save it at exit. After the text is on the clipboard, a `Copied` toast SHALL show. Both recovery toasts SHALL stay until the user acts on them or dismisses them, and no other toast SHALL replace them. At exit, a copy that cannot be written SHALL NOT hold the exit or stop the other copies. When a restart does not happen after all, the tabs SHALL keep their text and their notices.

#### Scenario: Quitting with a conflict leaves a copy

- **GIVEN** the tab `foo.ts` holds `A EDITX` in conflict with the disk text `B`
- **WHEN** the user quits the app and opens it again
- **THEN** the file SHALL hold `B`, one recovery copy SHALL hold `A EDITX`, and one toast SHALL show the title `Unsaved text recovered` with the path of `foo.ts`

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
- **THEN** the session SHALL be deleted, an error toast SHALL show the title `Could not save a recovery copy` with the path of `foo.ts`, and `Copy text` SHALL put `A EDITX` on the clipboard

#### Scenario: Recovery toasts are not replaced

- **GIVEN** `s1` has two tabs, `a.ts` with `TA` and `b.ts` with `TB`, whose recovery copies fail, and its delete also reports `Branch deleted`
- **WHEN** the undo time of the delete ends and 10 seconds pass
- **THEN** the error toast SHALL still show with a text that starts `2 files: `, and `Copy text` SHALL put both `TA` and `TB` on the clipboard, each under its file path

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

#### Scenario: A copy that fails while Copy text runs stays listed

- **GIVEN** the error toast lists `/p/a.ts`, and the user pressed `Copy text` but the clipboard has not answered
- **WHEN** the copy of `/p/b.ts` fails, and the clipboard then answers
- **THEN** the toast SHALL list only `/p/b.ts`, and `Copy text` SHALL put only the text of `b.ts` on the clipboard

#### Scenario: Closing the recovery toast resets its count

- **GIVEN** the toast lists `/p/a.ts`, and the user presses its close button
- **WHEN** a copy of `/p/b.ts` is then announced
- **THEN** the toast SHALL list only `/p/b.ts`, with no `2 files: ` text

#### Scenario: Closing the failed-copy toast keeps the text for the exit

- **GIVEN** the copy of `/p/a.ts` with the text `TA` failed, the user closed that toast, and then the copy of `/p/b.ts` with `TB` fails
- **WHEN** the user presses `Copy text`, and later quits with the recovery folder writable again
- **THEN** the clipboard SHALL hold `TB` only, and a recovery copy SHALL hold `TA`
