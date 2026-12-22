## ADDED Requirements

### Requirement: Agent control opens and deletes branches through the guarded cores

The ctl commands `branch.open-session` and `branch.delete` SHALL run `open_branch_session_core` and `delete_local_branch_core`, so the delete guards, the restore record and the per-repository lock of this capability apply unchanged. `branch.delete` SHALL require the `expected_sha` of the listed row. A session created by `branch.open-session` SHALL get a session id that is unique within one process, even when two sessions are created in the same second. A repository lock wait SHALL never hold the database lock, as in the UI path.

#### Scenario: Delete through ctl keeps the SHA guard

- **GIVEN** the row for `nergal/a-1` was read at `S` and the branch now points to `T`
- **WHEN** `branch.delete expected_sha=S` runs after the user answers Allow
- **THEN** the branch SHALL remain at `T` with the "branch changed" reason

#### Scenario: Open and delete serialize on the repository lock

- **GIVEN** `branch.open-session` on `nergal/a-1` holds the lock of repository `R`
- **WHEN** `branch.delete` of the same branch in `R` starts
- **THEN** the delete SHALL check only after the open releases the lock and SHALL keep the branch and name the new session

#### Scenario: Same-second opens do not collide

- **GIVEN** two branches `nergal/a-1` and `nergal/b-1` without sessions in workspace `W`
- **WHEN** `branch.open-session` runs for both in one second
- **THEN** two sessions SHALL exist with different ids

#### Scenario: The restore record is written for a ctl delete

- **WHEN** `branch.delete` deletes `nergal/a-1` at `S`
- **THEN** the restore record SHALL end with a line holding the repository path, `nergal/a-1` and `S`
