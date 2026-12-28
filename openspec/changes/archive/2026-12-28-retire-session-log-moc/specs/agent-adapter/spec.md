## ADDED Requirements

### Requirement: A failed launch leaves no launch state and keeps the prompt

Any error in `start_claude_session` after the PTY reservation SHALL leave no reservation, no live mark, no shell, no prompt file for that launch, and SHALL keep the prompt. Before it returns the error, Nergal SHALL remove the reservation while this launch owns it, mark the session not live, kill the shell spawned for this launch, delete this launch's prompt file, and put the consumed prompt back in the session's prompt queue unless a newer prompt is already queued. At a shell's end of file, Nergal SHALL run the session-end cleanup only when that launch wrote its command to the PTY. Nergal SHALL NOT type the prompt into the shell on any failure. User decision 2026-11-23.

#### Scenario: Prompt file cannot be written
- **GIVEN** a session S reserved by launch L with the consumed prompt `hello`, and a prompt directory whose parent path is a regular file
- **WHEN** the launch delivery runs and fails
- **THEN** the start SHALL return an error and nothing SHALL be written to the PTY
- **AND** S SHALL NOT be live and SHALL hold no PTY reservation
- **AND** the queued prompt for S SHALL be `hello`

#### Scenario: Writing the command to the PTY fails
- **GIVEN** a launch whose prompt file was written and whose PTY writer returns an error
- **WHEN** the launch delivery runs
- **THEN** the start SHALL return an error
- **AND** the prompt file SHALL no longer exist
- **AND** the queued prompt for the session SHALL be the consumed prompt

#### Scenario: The session was killed during startup
- **GIVEN** a launch whose PTY instance was removed by a kill while the launch waited for the shell
- **WHEN** the launch delivery runs
- **THEN** no prompt file SHALL remain and the start SHALL return an error

#### Scenario: A newer queued prompt wins
- **GIVEN** a failed launch that consumed `old`, and a prompt `new` queued for the same session during the launch
- **WHEN** the rollback runs
- **THEN** the queued prompt for the session SHALL be `new`

#### Scenario: A launch that never wrote its command runs no session-end cleanup
- **GIVEN** a launch L that ended before writing its command: rolled back, closed during startup (`Gone`), or killed before delivery
- **WHEN** the shell of L reaches end of file
- **THEN** Nergal SHALL NOT run the session-end cleanup
- **AND** a later launch of the same session that writes its command SHALL run it when its PTY ends

#### Scenario: Retry after a failed launch spawns a new shell
- **GIVEN** a start of session S that failed and was rolled back
- **WHEN** Nergal starts S again
- **THEN** the reservation SHALL be free, so the second start SHALL spawn a new PTY with a new PTY id
- **AND** the second start SHALL consume the requeued prompt

## REMOVED Requirements

### Requirement: A failed launch leaves no trace and keeps the prompt

**Reason**: The requirement named the Obsidian session finalization, which no longer exists.

**Migration**: See "A failed launch leaves no launch state and keeps the prompt". Launch behaviour is unchanged.
