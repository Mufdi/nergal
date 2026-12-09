## ADDED Requirements

### Requirement: Threads are deleted with their sessions

The system SHALL delete a cross-session thread, with all its messages, when any of its participant sessions is deleted from the database. The deletion SHALL run in the same database transaction as the session deletion, so a crash never leaves a thread whose participant row is gone. Deleting a workspace SHALL delete the threads of every session the workspace deletion removes, including sessions removed by the foreign-key cascade. A thread SHALL be deleted for every participant, not only for the deleted session. Threads SHALL NOT be archived. Closing a session (its terminal or agent ends) SHALL NOT delete its threads; only deleting the session row does.

#### Scenario: Deleting a session deletes its threads for both sides

- **GIVEN** sessions `A` and `B` exist and thread `t1` has participants `[A, B]` with 3 messages
- **AND** thread `t2` has participants `[B, C]` with 1 message
- **WHEN** session `A` is deleted
- **THEN** `cross_session_threads` SHALL contain no row with id `t1`
- **AND** `cross_session_messages` SHALL contain no row with `thread_id = 't1'`
- **AND** thread `t2` and its message SHALL remain

#### Scenario: Deleting a workspace deletes the threads of its sessions

- **GIVEN** workspace `W` has sessions `A` and `B`, and session `C` belongs to another workspace
- **AND** thread `t1` has participants `[A, C]` and thread `t2` has participants `[B, C]`
- **WHEN** workspace `W` is deleted and the cascade removes `A` and `B`
- **THEN** threads `t1` and `t2` and their messages SHALL be deleted

#### Scenario: A failed session deletion keeps the threads

- **GIVEN** thread `t1` has participants `[A, B]`
- **WHEN** the deletion of session `A` fails and its transaction rolls back
- **THEN** session `A` and thread `t1` with its messages SHALL still exist

#### Scenario: Closing a session keeps its threads

- **GIVEN** thread `t1` has participants `[A, B]`
- **WHEN** session `A`'s terminal is closed and its row stays in the database
- **THEN** thread `t1` SHALL remain

### Requirement: Orphan threads are swept at startup

At startup, in the single running instance, the system SHALL delete every cross-session thread that has at least one participant id with no row in the `sessions` table, or no readable participant at all, together with all its messages. The sweep SHALL run once per startup, SHALL log each deleted thread id, and SHALL NOT fail the startup: an error SHALL be logged and the app SHALL continue.

#### Scenario: Startup removes a thread whose participant was deleted earlier

- **GIVEN** the database holds sessions `B` and `C` but no session `A`
- **AND** thread `t1` has participants `[A, B]` and thread `t2` has participants `[B, C]`
- **WHEN** the startup sweep runs
- **THEN** thread `t1` and its messages SHALL be deleted
- **AND** thread `t2` SHALL remain

#### Scenario: A thread with no readable participants is swept

- **GIVEN** thread `t3` has an empty or unparsable `participants` value
- **WHEN** the startup sweep runs
- **THEN** thread `t3` and its messages SHALL be deleted

#### Scenario: A second sweep deletes nothing

- **GIVEN** the startup sweep already ran and no session was deleted since
- **WHEN** the sweep runs again
- **THEN** it SHALL delete 0 threads

### Requirement: The UI learns about deleted threads

After a session or workspace deletion that removed at least one thread, the backend SHALL emit the event `crossmsg:threads-deleted` with payload `{ "thread_ids": [<deleted ids>] }`, also when a workspace deletion keeps some sessions and reports an error. A deletion that removed no thread SHALL NOT emit it. A deleted session SHALL stop being a valid `send_to_session` target at once.

#### Scenario: Deleting a session with threads emits the event

- **GIVEN** session `A` takes part in thread `t1`
- **WHEN** session `A` is deleted through the delete-session command
- **THEN** the backend SHALL emit `crossmsg:threads-deleted` once with `{ "thread_ids": ["t1"] }`

#### Scenario: Deleting a session without threads emits nothing

- **GIVEN** session `D` takes part in no thread
- **WHEN** session `D` is deleted
- **THEN** no `crossmsg:threads-deleted` event SHALL be emitted
