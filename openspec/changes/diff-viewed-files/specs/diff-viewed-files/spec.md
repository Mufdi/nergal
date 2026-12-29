## ADDED Requirements

### Requirement: A file of the session diff can be marked as viewed

The header of a session diff SHALL offer the button `Viewed`, in the panel, in the Files list and in the full view. `V` without a modifier SHALL press it in the view that answers the chunk keys, except in a text field or on a held key. A press SHALL mark the diff on screen, and a second press SHALL remove the mark. A diff with any text SHALL offer the button, also a binary, renamed or empty new file. A diff of a commit, an empty diff, and a tracked file without changes SHALL offer no button. When the mark cannot be saved, the button SHALL return to its earlier state and a notice SHALL say so.

#### Scenario: V marks and unmarks the file

- **GIVEN** the diff of `src/a.ts` is open in the panel, without a mark
- **WHEN** the user presses `V`
- **THEN** the button `Viewed` is pressed
- **WHEN** the user holds `V`, and then presses `Ctrl+V`
- **THEN** the button stays pressed
- **WHEN** the user presses `V`
- **THEN** the button is not pressed

#### Scenario: Only the view with the keys takes the mark

- **GIVEN** the diff of `src/a.ts` is open in the panel, and the full view shows `src/b.ts`
- **WHEN** the user presses `V`
- **THEN** `src/b.ts` has a mark and `src/a.ts` has none

#### Scenario: A commit has no mark

- **GIVEN** the full view shows `src/a.ts` of commit `1a2b3c4`
- **AND** `src/a.ts` is viewed in the session diff
- **THEN** there is no button `Viewed`, and `V` saves nothing
- **AND** its file list shows no mark and no count

#### Scenario: A file without lines can be viewed

- **GIVEN** the diffs of the binary file `logo.png` and of the empty new file `empty.txt`
- **WHEN** the user presses `V` on each one
- **THEN** both are viewed

#### Scenario: A failed save returns the button

- **GIVEN** the diff of `src/a.ts` is open, and saving fails
- **WHEN** the user presses `V`
- **THEN** the button is not pressed and the notice reads "Could not save the viewed mark"

### Requirement: A viewed file that changes says so

A mark SHALL hold for the exact diff text that was on screen. When the diff of a marked file has other text, the header SHALL show "Changed since viewed" and the button SHALL NOT be pressed. A press SHALL mark the new text. When the diff has the marked text again, the file SHALL be viewed again. Staging or unstaging the file SHALL NOT change its mark. An edit that lands between the read of the diff and the press SHALL show as changed. The diff on screen SHALL be the current one when the header says that it changed, so that one press marks it. This holds for an edit from any program. A marked file without a diff against the last commit SHALL show no state, also when it no longer exists, and its mark SHALL stay.

#### Scenario: The agent edits a viewed file

- **GIVEN** `src/a.ts` is viewed with the line `+const x = 1;`
- **WHEN** the agent changes that line to `+const x = 2;`
- **THEN** the header reads "Changed since viewed" and the button is not pressed
- **WHEN** the user presses `V`
- **THEN** the button is pressed and the text "Changed since viewed" is gone

#### Scenario: A reverted edit is viewed again

- **GIVEN** `src/a.ts` is viewed, and then changed by the agent
- **WHEN** the agent restores the viewed content
- **THEN** the file is viewed

#### Scenario: Staging keeps the mark

- **GIVEN** the modified file `src/a.ts` and the untracked file `src/new.ts`, both viewed
- **WHEN** the user stages both, and then unstages both
- **THEN** both are viewed after each step

#### Scenario: An edit during the press shows as changed

- **GIVEN** the panel shows the diff with `+const x = 1;`, and the file on disk already holds `const x = 2;`
- **WHEN** the user presses `V` and the lists refresh
- **THEN** `src/a.ts` shows as changed since viewed, and the panel shows `+const x = 2;`
- **WHEN** the user presses `V`, and the lists refresh
- **THEN** the file is viewed

#### Scenario: One press clears a change made outside the agent

- **GIVEN** `src/a.ts` is viewed and its diff is open from the Files list
- **WHEN** a shell changes the file, and the next check runs
- **THEN** the header reads "Changed since viewed" and the diff shows the new line
- **WHEN** the user presses `V`, and another check runs
- **THEN** the file is viewed

#### Scenario: A commit is not a change

- **GIVEN** `src/a.ts` is viewed and its diff is open
- **WHEN** the user commits it
- **THEN** the header and the lists show no state for it
- **WHEN** the agent then changes the file
- **THEN** it shows "Changed since viewed"
- **WHEN** the user views the deletion of `old.ts`, and commits it
- **THEN** `old.ts` shows no state

#### Scenario: A replaced binary file is a change

- **GIVEN** the changed binary file `logo.png` is viewed
- **WHEN** the agent replaces its content, and it is still binary
- **THEN** it shows "Changed since viewed"

### Requirement: Space belongs to a button only by keyboard

In the diff of a file, in the pull request viewer and in the Files list, `Space` SHALL press a button that the keyboard focused. After a press of the mouse on a button, `Space` SHALL act on the diff or on the list, not on that button.

#### Scenario: Space after a click folds the chunk

- **GIVEN** the diff of `a.ts` with its first chunk open and no mark
- **WHEN** the user clicks `Viewed` with the mouse and then presses `Space`
- **THEN** the first chunk is folded, and `a.ts` is still viewed
- **WHEN** the focus goes to another button and comes back to `Viewed` with the keyboard, and the user presses `Space`
- **THEN** `a.ts` has no mark

### Requirement: The file lists show the marks

The Files list and the file list of the full view SHALL show a viewed file dimmed with a check, and a changed one with a mark named "Changed since viewed". The title of the list in the full view SHALL count the viewed files. Every list SHALL load its marks when it opens, whatever view opened it. It SHALL follow an edit without a click, at its normal refresh. A list without marks SHALL read no diff.

#### Scenario: The Files list shows both states

- **GIVEN** `a.ts` viewed, `b.ts` viewed and then changed, and `c.ts` without a mark
- **WHEN** the Files list refreshes
- **THEN** `a.ts` is named "Viewed", `b.ts` is named "Changed since viewed", and `c.ts` has neither

#### Scenario: The full view counts the viewed files

- **GIVEN** the full view with `a.ts` viewed, `b.ts` changed since viewed and `c.ts` without a mark
- **THEN** the title of its file list reads "Files (3)" and "1 viewed"
- **WHEN** the user presses `V` on `c.ts`
- **THEN** it reads "2 viewed"

#### Scenario: The full view loads its own marks

- **GIVEN** the app starts with saved marks on `a.ts` and `b.ts`, and the Files list never opened
- **WHEN** the user opens the full view of `c.ts` from the Diff tab
- **THEN** its file list shows the states of `a.ts` and `b.ts`

#### Scenario: The marks do not wait for the timer

- **GIVEN** saved marks on `a.ts` and `b.ts`
- **WHEN** the Files list opens and its list of files arrives later, and the Diff tab moves from `c.ts` to `b.ts`
- **THEN** both files show as viewed, without a wait for the next refresh

#### Scenario: A press shows in the other views at once

- **GIVEN** the Files list shows `src/a.ts`, and the Diff tab shows `/repo/src/a.ts` of the session in `/repo`
- **WHEN** the user presses `V` in the Diff tab
- **THEN** the Files list shows `src/a.ts` as viewed before its next refresh

#### Scenario: No marks, no reads

- **GIVEN** a session with 40 changed files and no mark
- **WHEN** the Files list refreshes
- **THEN** no diff is read for it

### Requirement: A file of a pull request can be marked as viewed

The Diff view of a pull request SHALL offer the same button and `V` for the selected file, over all the changes that it shows for that file. The file picker and the file list of the full view SHALL show the same states. When a new head commit changes the diff of a viewed file, that file SHALL show "Changed since viewed", and the files with the same diff SHALL stay viewed. `V` SHALL mark no file while the file picker is open or in the Guide view. The hint bar SHALL list `V` with the label `viewed` when the Diff view shows a file.

#### Scenario: A push changes one of two viewed files

- **GIVEN** PR #12 with `a.ts` and `b.ts`, both viewed
- **WHEN** a refresh brings a diff with other lines in `b.ts` and the same `a.ts` section
- **THEN** the file picker names `a.ts` "Viewed" and `b.ts` "Changed since viewed"

#### Scenario: Marks belong to one pull request

- **GIVEN** `a.ts` viewed in PR #12
- **WHEN** the user opens PR #15, which changes `a.ts` with the same lines
- **THEN** `a.ts` has no mark there

#### Scenario: V waits for the file picker to close

- **GIVEN** PR #12 with its file picker open
- **WHEN** the user presses `V`
- **THEN** no mark is saved

#### Scenario: V marks no file in the Guide view

- **GIVEN** PR #12 with `a.ts` selected in the Diff view, and the Guide view on screen
- **WHEN** the user presses `V`
- **THEN** `a.ts` has no mark, and the hint bar has no hint `viewed`

### Requirement: Marks are kept with their owner

A mark SHALL survive a closed panel, a closed pull request and a restart of the app. The marks of a session SHALL go when the session is deleted, and the marks of a pull request SHALL go when its workspace is deleted. Nergal SHALL store a digest of the diff and never its text.

| Table | Fields |
|---|---|
| Session marks | session (deleted with it), path relative to the working directory, digest; one row per session and path |
| Pull request marks | workspace (deleted with it), pull request number, path, digest; one row per workspace, number and path |

#### Scenario: Marks survive a restart

- **GIVEN** `src/a.ts` viewed in session `s1`, and `a.ts` viewed in PR #12
- **WHEN** the app starts again
- **THEN** both files are viewed

#### Scenario: Marks go with their owner

- **GIVEN** marks in sessions `s1` and `s2`, and in PR #12 of workspace `w1`
- **WHEN** `s1` is deleted, and then `w1`, which holds `s2`
- **THEN** first only the marks of `s1` are gone, and then no mark is left

#### Scenario: One file has one mark

- **GIVEN** the session works in `/repo`, and `src/a.ts` is marked from the Files list
- **WHEN** its diff opens by the absolute path `/repo/src/a.ts`
- **THEN** the file is viewed
- **WHEN** the user removes the mark there
- **THEN** the Files list shows no mark

#### Scenario: The diff text is not stored

- **GIVEN** a diff with the line `+secret_token_name`
- **WHEN** the user marks the file
- **THEN** the database holds no `secret_token_name`
