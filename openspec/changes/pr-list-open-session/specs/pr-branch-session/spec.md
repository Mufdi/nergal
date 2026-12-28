## ADDED Requirements

### Requirement: The PR list offers a session on the pull request branch

The PR list SHALL show the label `No session` on each row whose branch no session of the workspace owns, with the ownership rule of the PR viewer. It SHALL read the branch of every session of the workspace once each time the list appears, a return from the PR viewer or from the full view and a switch between workspaces included, and the branch of a session that joins the workspace once when it joins. It SHALL NOT show the label while a session has no known branch and its read is running. A read that fails SHALL keep the branch known before; a session with none SHALL own nothing. A session whose tab closes while the list shows SHALL keep its branch. The cursor SHALL stay on its pull request when the order of the list changes.

`O` SHALL act on the pull request under the cursor as "Open session on branch" does in the PR viewer, with the same confirmation for files that can run commands. The row SHALL show `Opening…` instead of the label while the request runs. After a success the panel SHALL show the pull request in its session; after a failure or a cancel the list SHALL stay with its label. `O` SHALL do nothing on a row without the label, when held, with a modifier, as the second key of a leader chord, and when another handler took the key. No key of the list SHALL act while a dialog is open. The footer SHALL show the hint `open session` only when `O` can act on the row under the cursor.

#### Scenario: O in the PR list opens a session

- **GIVEN** the PR list with PR #12 under the cursor and no session on its branch `nergal/toast`
- **WHEN** the user presses `O` twice while the first request is running
- **THEN** exactly 1 session is requested, for PR #12, and its row shows `Opening…` while the request runs

#### Scenario: O in the PR list asks before launch files

- **GIVEN** PR #12 under the cursor changes `.claude/settings.json`, and no session is on its branch
- **WHEN** the user presses `O` and cancels the dialog "Open a session on this branch?"
- **THEN** no session is created and the list still shows `No session` on PR #12

#### Scenario: O in the PR list does nothing on an owned branch

- **GIVEN** session `S1` is on `nergal/toast`, the branch of PR #12, which is under the cursor
- **WHEN** the user presses `O`
- **THEN** no session is requested, and the footer has no hint `open session`

#### Scenario: Rows without a session carry a label

- **GIVEN** PR #12 on `nergal/toast` and PR #13 on `nergal/search`, and the only session is on `nergal/toast`
- **WHEN** the PR list shows
- **THEN** the row of PR #13 has the label `No session` and the row of PR #12 does not

#### Scenario: The label waits for the session branches

- **GIVEN** PR #12 on `nergal/toast`, and session `S1` whose branch was not read since the app started
- **WHEN** the PR list shows and the read of `S1` is still running
- **THEN** no row has the label `No session`, and `O` requests nothing

#### Scenario: A failed branch read does not hide the label

- **GIVEN** PR #12 on `nergal/toast`, and the only session `S1`, whose branch read fails
- **WHEN** the PR list shows and the read has failed
- **THEN** the row of PR #12 has the label `No session`

#### Scenario: Held or modified O in the PR list

- **GIVEN** PR #12 under the cursor without a session
- **WHEN** the user holds `O`, or presses `Ctrl+O`, `Alt+O` or `Shift+O`
- **THEN** no repeated or modified key press requests a session

#### Scenario: A successful open from the list shows the pull request

- **GIVEN** `O` on PR #12 requested a session and the list still shows
- **WHEN** the request returns the new session `S9`
- **THEN** `S9` is the active session and the panel shows PR #12

#### Scenario: A failed open from the list keeps the list

- **GIVEN** `O` on PR #12 requested a session
- **WHEN** the request fails with `fetch failed`
- **THEN** a toast "Could not open session" shows `fetch failed`, and the row of PR #12 has the label `No session` again

#### Scenario: Keys of the list wait behind a dialog

- **GIVEN** the cursor is on PR #12, the first of 2 rows, and a dialog is open over the list
- **WHEN** the user presses `ArrowDown`, `Enter` and `O`
- **THEN** the cursor is still on PR #12, no pull request opens and no session is requested

#### Scenario: A session that joins while the list shows is read

- **GIVEN** the list shows `No session` on PR #12, on `nergal/toast`
- **WHEN** session `S2`, on `nergal/toast`, joins the workspace without becoming active
- **THEN** the branch of `S2` is read once and the label on PR #12 goes away

#### Scenario: A cached owner with a deleted folder loses the branch

- **GIVEN** `S1` was last read on `nergal/toast`, its folder was deleted since, and PR #12 is on `nergal/toast`
- **WHEN** the PR list opens
- **THEN** the branch of `S1` is read exactly once and the row of PR #12 gets the label `No session`

#### Scenario: The list reads the branches again after the viewer

- **GIVEN** the PRs chip opened with PR #13 already open in the viewer, `S1` was last read on `nergal/toast`, the branch of PR #12, and its folder was deleted since
- **WHEN** the user presses `Backspace` to return to the list
- **THEN** the branch of `S1` is read exactly once after the return and the row of PR #12 gets the label `No session`

#### Scenario: The list reads the branches again after a workspace switch

- **GIVEN** the PR list of workspace A showed, with `S1` on `nergal/toast`, the branch of PR #12, then the PR list of workspace B showed, and the folder of `S1` was deleted meanwhile
- **WHEN** the user returns to workspace A and its PR list shows again
- **THEN** the branch of `S1` is read exactly once after the return and the row of PR #12 gets the label `No session`

#### Scenario: The cursor survives a visit to the viewer

- **GIVEN** PR #12 and PR #13 in that order, with the cursor on PR #13
- **WHEN** the user opens PR #13 with `Enter` and returns with `Backspace`
- **THEN** the cursor is on PR #13

#### Scenario: The list reads the branches again after the full view

- **GIVEN** the PR list shows, `S1` was read on `nergal/toast`, and the full view of PR #12 covers the list
- **WHEN** the user closes the full view
- **THEN** the branch of `S1` is read exactly once after the return

#### Scenario: Closing the tab of the owner keeps the ownership

- **GIVEN** the PR list shows and `S1` owns PR #12, on `nergal/toast`
- **WHEN** the user closes the tab of `S1`, which stays in the workspace
- **THEN** the row of PR #12 has no label and the branch of `S1` is not read again

#### Scenario: The cursor follows its pull request when the order changes

- **GIVEN** the cursor is on PR #13, the second of 2 rows, and neither pull request has a session
- **WHEN** a refresh puts PR #13 first and the user presses `O`
- **THEN** the cursor is on PR #13 and 1 session is requested, for PR #13

#### Scenario: A failed second read keeps the known branch

- **GIVEN** `S1` was last read on `nergal/toast`, the branch of PR #12
- **WHEN** the PR list opens and the new read of `S1` fails
- **THEN** the row of PR #12 has no label
