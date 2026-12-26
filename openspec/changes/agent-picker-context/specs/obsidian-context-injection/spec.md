## ADDED Requirements

### Requirement: Workspace default pins are stored with the new session

A session created from the new-session picker, a deep link, agent control or a branch SHALL store the workspace default pinned notes on its own record when it is created. Later pins SHALL follow them. The stored list SHALL hold each path once.

#### Scenario: A new session stores the workspace default pins

- **GIVEN** a workspace whose default pinned notes are `/vault/Std.md`
- **WHEN** a session is created and then read back from storage
- **THEN** its pinned notes are exactly `/vault/Std.md`

#### Scenario: Picks follow the default pins without duplicates

- **GIVEN** a session created in a workspace whose default pinned notes are `/vault/Std.md`
- **WHEN** `/vault/Std.md` and then `/vault/Alpha.md` are pinned to it
- **THEN** the stored list is `/vault/Std.md`, `/vault/Alpha.md`

#### Scenario: No default pins stores no pins

- **GIVEN** a workspace with no default pinned notes
- **WHEN** a session is created and then read back from storage
- **THEN** its pinned notes are empty

### Requirement: The note watch follows every new session and offers only to running ones

Creating a session with pinned notes SHALL refresh the note watch, also when other sessions already pin the same notes. A changed note SHALL be offered for re-injection only to running sessions. Each offer SHALL name its session.

#### Scenario: A second session sharing a default pin is reported

- **GIVEN** session `S1` pins `/vault/Std.md` and is watched
- **WHEN** session `S2` is stored with the same pin and the watch is refreshed
- **THEN** the watch is rebuilt
- **AND** a change to `/vault/Std.md` is reported for `S1` and `S2`

#### Scenario: Creating a session refreshes the note watch

- **GIVEN** a workspace whose default pinned notes are `/vault/Std.md`
- **WHEN** one session is created as a new session and another by opening a branch
- **THEN** the watch refresh runs once for each of the two sessions

#### Scenario: Only a running session gets the offer

- **GIVEN** sessions `S1` "alpha" and `S2` "beta" pin `/vault/Std.md`, and only `S2` is running
- **WHEN** a change to that note is reported for both
- **THEN** exactly one offer shows
- **AND** its text is `Std changed in Obsidian. Session "beta".`
