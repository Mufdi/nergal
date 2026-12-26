## ADDED Requirements

### Requirement: Deleting a workspace treats each branch like a session delete

When a workspace is deleted, the system SHALL decide each session's branch with the rule of "Deleting a worktree session drops its branch when it is safe". The rule SHALL use that session's own merge target. It includes the restore record that is written before the branch is deleted. A branch the rule keeps SHALL NOT stop the deletion of the workspace. A worktree folder that no longer exists SHALL count as removed.

The user SHALL see one toast for the kept branches and one for the deleted branches, whatever their number. The toast of the deleted branches SHALL contain the restore command of each one. With 1 branch the titles SHALL be "Branch kept" and "Branch deleted"; with more, "Branches kept" and "Branches deleted". When the deletion fails after it deleted a branch, whatever the reason, the user SHALL still see these toasts.

#### Scenario: The restore command quotes an unusual branch name

- **GIVEN** a deleted branch `nergal/x;touch${IFS}pwn` at commit `S`, and a deleted branch `nergal/a` at commit `S`
- **WHEN** the notices show
- **THEN** the first command is `git branch 'nergal/x;touch${IFS}pwn' S` and the second is `git branch nergal/a S`

#### Scenario: Workspace delete keeps a branch with local-only commits

- **GIVEN** workspace `W` with session `docs` on branch `nergal/docs`, a clean worktree, and 1 commit `S` that is on no remote and not in the merge target
- **WHEN** `W` is deleted
- **THEN** `W` and the worktree are gone, `nergal/docs` still points to `S`, and a `branch_kept` notice names `nergal/docs`

#### Scenario: Workspace delete records the branch it deletes

- **GIVEN** workspace `W` with session `api` on branch `nergal/api`, a clean worktree, and its tip `S` also on `origin/nergal/api`
- **WHEN** `W` is deleted
- **THEN** `nergal/api` does not exist, the restore record has 1 new line with the repository path, `nergal/api` and `S`, and a `branch_deleted` notice contains `git branch nergal/api S`

#### Scenario: Workspace delete uses the merge target of each session

- **GIVEN** the repository root is on `main`, and `nergal/a` and `nergal/b` each have 1 commit that is on `dev` and not on `main` or a remote
- **AND** the session of `nergal/a` has the merge target `dev`, and the session of `nergal/b` has none
- **WHEN** the workspace is deleted
- **THEN** `nergal/a` does not exist and `nergal/b` still exists

#### Scenario: Workspace delete with a worktree folder deleted by hand

- **GIVEN** workspace `W` with session `docs`, whose worktree folder no longer exists, on branch `nergal/docs` with 1 commit on no remote
- **WHEN** `W` is deleted
- **THEN** `W` is gone, no error is returned, and `nergal/docs` still exists

#### Scenario: Many branch notices make two toasts

- **GIVEN** a workspace delete that kept `nergal/a`, `nergal/b` and `nergal/c`, and deleted `nergal/d` at `S1` and `nergal/e` at `S2`
- **WHEN** the deletion ends
- **THEN** 1 toast "Branches kept" names the 3 kept branches, and 1 toast "Branches deleted" contains `git branch nergal/d S1` and `git branch nergal/e S2`

#### Scenario: A database error still reports the deleted branches

- **GIVEN** a workspace delete that deleted branch `nergal/a` at `S`, and a database that then refuses to delete the session rows
- **WHEN** the deletion ends
- **THEN** the error carries a `branch_deleted` notice with `git branch nergal/a S`, and the workspace is still in the database
