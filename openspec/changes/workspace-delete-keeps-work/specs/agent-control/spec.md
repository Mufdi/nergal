## ADDED Requirements

### Requirement: An agent deletes only the work the user saw

The confirmation dialog of `workspace.delete` SHALL show one line for each worktree at risk and one line for each branch the deletion would delete, as "The workspace delete dialog names what would be lost" defines them. The labels SHALL be `Uncommitted changes`, `Commits on no branch`, `Work in a submodule`, `Could not check` and `Deletes branch`. An Allow SHALL accept the loss of the worktrees in those lines and of no other. When the check fails or takes more than 10 seconds, the dialog SHALL still show, with a line that says the worktrees were not checked and that Nergal keeps the ones with uncommitted work. Its Allow SHALL accept no loss.

A call that runs without a dialog SHALL accept no loss, so a worktree at risk stays with its session and the workspace. Such a call SHALL NOT wait for the check or fail because of it.

#### Scenario: The agent dialog names the work that would be lost

- **GIVEN** free mode is off, and workspace `W1` has session `docs` with an untracked file and session `api` clean with `nergal/api` on the remote
- **WHEN** an agent runs `workspace.delete workspace_id=W1`
- **THEN** the dialog has a line `Uncommitted changes` that contains `docs` and a line `Deletes branch` with `nergal/api`

#### Scenario: The agent dialog always shows the folder

- **GIVEN** free mode is off, and session `S1` of `W1` has a name of 200 characters, the folder `docs` and an untracked file
- **WHEN** an agent runs `workspace.delete workspace_id=W1`
- **THEN** the line `Uncommitted changes` contains `(docs)`

#### Scenario: Allow accepts only the worktrees the dialog named

- **GIVEN** the dialog of `workspace.delete` named `docs` (session `S1`), and session `S2` was clean
- **WHEN** the user clicks "Allow"
- **THEN** the deletion is scheduled with exactly `S1` as accepted loss

#### Scenario: The agent dialog opens when the check fails

- **GIVEN** free mode is off, and the check of `W1` fails or gives no answer for 10 seconds
- **WHEN** an agent runs `workspace.delete workspace_id=W1` and the user clicks "Allow"
- **THEN** the dialog has a line `Worktrees` that starts with `not checked`, and the deletion is scheduled with 0 accepted worktrees

#### Scenario: Free mode accepts no loss

- **GIVEN** free mode is on, workspace `W1` has session `docs` with an untracked file, and a check of the worktrees would fail
- **WHEN** an agent runs `workspace.delete workspace_id=W1`
- **THEN** no dialog shows, and the deletion is scheduled with 0 accepted worktrees
