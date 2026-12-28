## ADDED Requirements

### Requirement: A timed out read ends its processes

On Linux and macOS, every `git` and `gh` process that agent control starts in its read pool SHALL run in its own process group. This includes the read steps of a command that changes state. When the deadline of the process passes, the system SHALL send `SIGTERM` to the group and `SIGKILL` at most 2 seconds later. It SHALL signal a group only while the group leader's process id still belongs to this read.

#### Scenario: A hung read is killed and frees its slot

- **GIVEN** a local read pool of 1 slot and a read limit of 1 s
- **AND** a read whose `git` process writes its process id to a file and then sleeps 30 s
- **WHEN** the read runs
- **THEN** the error reason is `command_timeout`
- **AND** within 5 s of that answer the pool has 1 free slot and the process id is gone

#### Scenario: A grandchild dies with its read

- **GIVEN** a read limit of 1 s and a read whose `git` process starts a 30 s sleep, records its process id and waits for it
- **WHEN** the read runs
- **THEN** the error reason is `command_timeout`
- **AND** within 5 s the sleep process is gone

#### Scenario: A process that ignores the first signal is still killed

- **GIVEN** a read limit of 1 s and a read process that ignores `SIGTERM`, records its process id and sleeps 30 s
- **WHEN** the read runs
- **THEN** the error reason is `command_timeout`
- **AND** within 5 s of that answer the process is gone and the slot is free

#### Scenario: A hung gh read is killed with its children

- **GIVEN** a network read pool of 1 slot, a read limit of 1 s and a `gh` program that starts a 30 s sleep, records its process id and waits
- **WHEN** a read calls `gh pr list`
- **THEN** the error reason is `command_timeout`
- **AND** within 5 s the sleep process is gone and the slot is free

#### Scenario: A read process can clean up before it dies

- **GIVEN** a read limit of 1 s and a read process that on `SIGTERM` creates the file `termed` and exits
- **WHEN** the read runs
- **THEN** within 5 s the file `termed` exists

### Requirement: A timed out read frees its slot

The system SHALL free the pool slot also when a process outside the group still holds the command output. After the read deadline the read SHALL start no further `git` or `gh` process. A read step with a `git` or `gh` process cut by any deadline SHALL end as `command_timeout`. A cut `gh` call SHALL end its command as `command_timeout`, before any dialog.

#### Scenario: A cut gh call ends the merge dialog as a timeout

- **GIVEN** a read limit of 6 s, so the `gh` deadline is 5.5 s, and a `gh` program whose `pr view` sleeps 30 s
- **WHEN** a session calls `pr.merge` with workspace `W1` and pull request 7
- **THEN** the error reason is `command_timeout`
- **AND** no confirmation dialog is shown

#### Scenario: A grandchild holding the output cannot keep the slot

- **GIVEN** a read limit of 1 s and a read whose `git` process leaves a 30 s background sleep on its output and exits at once
- **WHEN** the read runs
- **THEN** the error reason is `command_timeout`
- **AND** within 5 s the sleep process is gone and the slot is free

#### Scenario: A grandchild that left the group cannot keep the slot

- **GIVEN** Linux, a read limit of 1 s and a read process that starts a 30 s sleep in a new session on the same output
- **WHEN** the read runs
- **THEN** the error reason is `command_timeout`
- **AND** within 5 s of that answer the slot is free

#### Scenario: A chain of commands stops at the deadline

- **GIVEN** a read limit of 1 s and a read that runs a 30 s `git` command, then a `git` command that creates the file `second`
- **AND** the read ignores the failure of both commands and reports success
- **WHEN** the read runs
- **THEN** the error reason is `command_timeout`
- **AND** after the slot is free the file `second` does not exist

### Requirement: The deadline changes only the read pool

A `git status` of the read pool SHALL NOT write the index. A cut `git` process that ends on `SIGTERM` SHALL leave no index lock. The effect of a command that changes state and the `git` and `gh` calls of the window SHALL NOT be ended or changed by the read deadline.

#### Scenario: A git status of a read leaves the index unwritten

- **GIVEN** a repository with 5 committed files whose timestamps changed and whose content did not
- **WHEN** a ctl read runs `git status --porcelain`, and then a ctl command that changes state runs it
- **THEN** the index file is not rewritten by the read
- **AND** the index file is rewritten by the other command

#### Scenario: A cut git diff leaves no index lock

- **GIVEN** a read limit of 2 s and a repository whose clean filter sleeps 30 s only while `.git/index.lock` exists
- **AND** one committed file whose timestamp changed
- **WHEN** a read runs `git diff HEAD`
- **THEN** the error reason is `command_timeout`
- **AND** after the slot is free `.git/index.lock` does not exist

#### Scenario: A write outlives the read limit

- **GIVEN** a read limit of 1 s and a ctl command that changes state, whose `git` process sleeps 2 s and then creates the file `done`
- **WHEN** the command runs
- **THEN** it reports success
- **AND** the file `done` exists

#### Scenario: A read that ends in time returns its whole output

- **GIVEN** a read limit of 30 s and a read whose `git` process prints 3000000 zero bytes
- **WHEN** the read runs
- **THEN** it reports success with an output of exactly 3000000 bytes
