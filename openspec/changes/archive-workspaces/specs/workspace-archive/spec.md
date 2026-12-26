## ADDED Requirements

### Requirement: Archiving hides a workspace and keeps its data

The system SHALL remove an archived workspace from the workspace list. It SHALL keep its sessions, worktrees, branches, pinned notes and settings. The archived state SHALL survive a restart. An upgrade SHALL leave every existing workspace visible.

#### Scenario: An upgraded database shows every workspace

- **GIVEN** a database of schema version 38 with workspaces `w1` and `w2`
- **WHEN** the app opens it
- **THEN** the workspace list holds `w1` and `w2`
- **AND** the archived list is empty

#### Scenario: Archive keeps the workspace data

- **GIVEN** workspaces `w1` and `w2`, and `w1` has session `s1` with branch `nergal/a`, merge target `main` and pinned note `n.md`
- **WHEN** the user archives `w1`
- **THEN** the workspace list holds only `w2`
- **AND** the archived list holds `w1` with `s1`, `nergal/a`, `main` and `n.md`
- **AND** the worktree folder of `s1` still exists

#### Scenario: Reorder works while a workspace is archived

- **GIVEN** workspaces `w1`, `w2`, `w3` and `w2` is archived
- **WHEN** the order `w3`, `w1` is saved
- **THEN** the workspace list is `w3`, `w1`
- **AND** `w2` stays archived

### Requirement: Archive warns before it closes running sessions

The system SHALL offer an "Archive workspace" action on the workspace row. A session is running when its terminal process is alive. With running sessions, the system SHALL ask before it archives. Enter SHALL NOT confirm that dialog. After the archive, the system SHALL close every terminal, tab and pane of the workspace.

#### Scenario: A workspace without running sessions archives at once

- **GIVEN** `w1` with session `s1` that is not running
- **WHEN** the user picks "Archive workspace"
- **THEN** no dialog shows
- **AND** `w1` leaves the workspace list

#### Scenario: Running sessions ask first

- **GIVEN** `w1` named `api` with running sessions `fix` and `docs`
- **WHEN** the user picks "Archive workspace"
- **THEN** a dialog titled "Archive workspace?" names `api`, `fix` and `docs`
- **AND** it says "Archiving closes these sessions. You can resume them after you restore the workspace."
- **AND** pressing Enter does not confirm it

#### Scenario: Cancel keeps the workspace and its sessions

- **GIVEN** the dialog for `w1` with running session `s1`
- **WHEN** the user picks "Cancel"
- **THEN** `w1` stays in the workspace list
- **AND** the terminal of `s1` keeps running

#### Scenario: Confirm closes the sessions of the workspace

- **GIVEN** `w1` with running session `s1` in a tab, and `w2` with running session `s2` in a tab
- **WHEN** the user picks "Archive" in the dialog for `w1`
- **THEN** the terminal of `s1` ends and its tab closes
- **AND** `s2` keeps its terminal and its tab

#### Scenario: A session that starts during the dialog closes too

- **GIVEN** the dialog for `w1` is open, and then session `s3` starts in `w1`
- **WHEN** the user picks "Archive"
- **THEN** the terminal of `s3` ends and its tab closes

#### Scenario: A failed archive closes nothing

- **GIVEN** `w1` with running session `s1`, and saving the archive fails with `disk full`
- **WHEN** the user confirms the archive
- **THEN** `w1` stays in the workspace list and `s1` keeps running
- **AND** an error toast "Could not archive workspace" shows `disk full`

### Requirement: The Archived section lists and restores

The sidebar SHALL end with an "Archived" section when at least one workspace is archived. The section SHALL start collapsed. Each row SHALL restore its workspace. A failed restore SHALL change nothing and show an error.

#### Scenario: The section starts collapsed

- **GIVEN** two archived workspaces `api` and `web`
- **WHEN** the sidebar shows
- **THEN** it shows "Archived (2)" and neither name
- **AND** a click on "Archived (2)" shows `api` and `web`

#### Scenario: No archived workspace, no section

- **GIVEN** no archived workspace
- **WHEN** the sidebar shows
- **THEN** no "Archived" text shows

#### Scenario: Restore brings the workspace back

- **GIVEN** `api` is the only archived workspace and has session `fix`
- **WHEN** the user picks "Restore api"
- **THEN** the workspace list holds `api` with `fix`
- **AND** the "Archived" section is gone

#### Scenario: Restore keeps the mark of a worktree that waits for its delete

- **GIVEN** `api` is archived and the worktree folder of its session `fix` lost its `.git` entry
- **WHEN** the user picks "Restore api"
- **THEN** `fix` shows as pending delete, as after a restart, and opening it starts no terminal

#### Scenario: A failed restore keeps the workspace archived

- **GIVEN** `api` is archived and the restore fails with `disk full`
- **WHEN** the user picks "Restore api"
- **THEN** `api` stays in the "Archived" section and is not in the workspace list
- **AND** an error toast "Could not restore workspace" shows `disk full`

### Requirement: Other agents cannot see or reach an archived workspace

Agent tools SHALL answer for an archived workspace or session as for an unknown id. Agent control SHALL answer `unknown_session` or `unknown_workspace` for an archived `session_id` or `workspace_id`, and as for an unknown id for any other argument. Neither SHALL list it.

#### Scenario: The agent directory omits archived sessions

- **GIVEN** `s1` of archived `w1` has a summary with the word `invoice` and recent activity
- **WHEN** an agent lists sessions, reads `s1`, and searches `invoice`
- **THEN** the list and the search hold no `s1`
- **AND** reading `s1` finds no session

#### Scenario: A message to an archived session is refused

- **GIVEN** cross-session messaging is on and `s1` is in archived `w1`
- **WHEN** an agent sends a message to `s1`
- **THEN** the status is `inactive_target` with `revivable` false, as for an unknown id
- **AND** no message is stored

#### Scenario: A resume request for an archived session is refused

- **GIVEN** `s1` is in archived `w1`
- **WHEN** an agent requests the resume of `s1`
- **THEN** the status is `unknown_session`
- **AND** no request is pending

#### Scenario: A worktree request for an archived workspace is refused

- **GIVEN** `w1` is an archived git workspace
- **WHEN** an agent requests a worktree session in `w1`
- **THEN** the status is `invalid_workspace` with "no active workspace with that id"

#### Scenario: A request made before the archive cannot be approved

- **GIVEN** a pending worktree request for `w1` and a pending resume request for its session `s1`, and then `w1` is archived
- **WHEN** the user approves each request
- **THEN** the first fails with "workspace not found" and creates no worktree
- **AND** the second fails with "session no longer exists"

#### Scenario: Agent control refuses archived ids

- **GIVEN** agent control is on and `s1` is in archived `w1`
- **WHEN** a caller runs `session.open` with `s1` and `workspace.get` with `w1`
- **THEN** the first fails with code `unknown_session` and the second with `unknown_workspace`
- **AND** `workspace.list` and `session.list` hold neither `w1` nor `s1`

### Requirement: Search skips archived workspaces

Search SHALL NOT look in the folder, the vault or the OpenSpec folder of an archived workspace on its behalf. It SHALL NOT return Claude transcripts of its folder or of its sessions' worktrees. A visible workspace that contains the archived folder still finds its files.

#### Scenario: Search finds nothing from an archived workspace

- **GIVEN** the word `invoice` is in a file of archived `w1` and in the transcripts of `w1`'s folder and of the worktree of `s1`
- **AND** it is in the transcripts of visible `w2`'s folder
- **WHEN** a search for `invoice` runs over all scopes
- **THEN** the only hit is the transcript of `w2`

#### Scenario: An archived workspace gives no vault to a search

- **GIVEN** archived `w1` has its own vault with a note that holds `invoice`, and no global vault is set
- **WHEN** a caller runs `search.global` for `invoice` with `active_workspace_id` = `w1`
- **THEN** it finds 0 notes, as with an id that does not exist

### Requirement: An archived workspace changes only through restore

Adding the folder of an archived workspace SHALL fail. Deleting an archived workspace SHALL fail and change nothing.

#### Scenario: Adding the folder of an archived workspace fails

- **GIVEN** archived workspace `api`
- **WHEN** its folder is added as a workspace
- **THEN** the add fails with "This folder belongs to an archived workspace. Restore it from the Archived section."
- **AND** `api` stays archived

#### Scenario: Delete of an archived workspace is refused

- **GIVEN** archived `w1` with session `s1` and its worktree
- **WHEN** a delete of `w1` runs
- **THEN** it fails with "Restore the workspace before you delete it."
- **AND** the worktree folder, `s1` and `w1` still exist
