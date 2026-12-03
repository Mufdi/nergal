## ADDED Requirements

### Requirement: Each session keeps its own open thread

The Cross-session panel SHALL remember, per session, which thread is open in the detail view. Switching the active session SHALL show that session's open thread, or the thread list when it has none. A live auto-select of a new message's thread SHALL write only to the entries of that thread's participants, background sessions included: a participant's open thread moves to the thread with the newest message. A message fetch that resolves for a thread no longer open in the active session SHALL be dropped. Permanently closing a session SHALL forget its entry.

#### Scenario: Switching tabs restores each session's thread

- **GIVEN** session A has thread T1 open and session B has thread T2 open
- **WHEN** the user switches from B back to A
- **THEN** the panel SHALL show T1

#### Scenario: A session without an open thread shows the list

- **GIVEN** session A has thread T1 open and session C never opened a thread
- **WHEN** the user switches to C
- **THEN** the panel SHALL show the thread list

#### Scenario: Traffic between other sessions does not change the open thread

- **GIVEN** session A is active with thread T1 open
- **WHEN** a new message arrives in thread T2 between sessions B and C
- **THEN** the panel SHALL still show T1

#### Scenario: A late fetch for another thread is dropped

- **GIVEN** a message fetch for thread T2 started while session B was active
- **WHEN** the user switches to session A (thread T1 open) before the fetch resolves
- **THEN** the panel SHALL keep showing T1's messages
