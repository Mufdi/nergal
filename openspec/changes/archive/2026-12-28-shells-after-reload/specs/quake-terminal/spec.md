## ADDED Requirements

### Requirement: Quake shells reattach after a reload
The saved tab set of a session SHALL keep the shell id of each tab. A new interface load SHALL reuse the saved id, so each tab shows its own live shell. A tab saved without an id SHALL get `env-<position>`. Each interface load SHALL retire the ended shells of every session. A shell exit in a session whose tabs are not seeded SHALL kill that shell and SHALL NOT change the saved tab set: this is the exception to "Shell exit retires its tab", which applies to seeded tabs. Shape of a saved tab: `label` text, `command` text, `cwd` text or null, `shell_id` text, optional.

#### Scenario: A saved tab keeps its shell id
- **GIVEN** session `s1` has no quake tab
- **WHEN** the user adds a quake shell and its id is `shell-100-1`
- **THEN** the saved tab set is `[{label: "shell 1", command: "", cwd: null, shell_id: "shell-100-1"}]`

#### Scenario: A reload reuses the saved ids
- **GIVEN** the saved tabs `api` with id `env-1` and `shell 2` with id `shell-100-1`
- **WHEN** a new interface load seeds the quake tabs of the session
- **THEN** the tab ids are `env-1` and `shell-100-1`
- **AND** no shell is started by the seed

#### Scenario: The stored tab keeps the id
- **GIVEN** the tab JSON `{"label":"api","command":"pnpm dev","cwd":null,"shell_id":"env-1"}` and the same JSON without `shell_id`
- **WHEN** each one is stored and read back
- **THEN** the first keeps `shell_id` `env-1` and the second has no `shell_id` key

#### Scenario: A load retires ended quake shells
- **GIVEN** the workspaces hold sessions `s1` and `s2`
- **WHEN** the shells are reattached
- **THEN** the live shells of `s1` and of `s2` are listed once each

#### Scenario: An exit before the seed keeps the saved tabs
- **GIVEN** session `s2` has two saved tabs, `env-0` and `env-1`, and no tab is seeded yet
- **WHEN** the event `shell:exited` arrives with `s2::env-1`, and then the session is seeded
- **THEN** `kill_aux_shell` is called with `sessionId` `s2` and `shellId` `env-1`, and the tab set is not saved
- **AND** the seed creates the tabs `env-0` and `env-1`
