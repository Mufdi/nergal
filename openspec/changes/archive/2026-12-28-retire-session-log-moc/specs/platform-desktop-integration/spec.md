## ADDED Requirements

### Requirement: Detached docker-compose stop

The system SHALL spawn the docker-compose stop command detached, so it outlives the GUI process. On Unix it SHALL use `setsid`. On Windows it SHALL use `DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP`.

#### Scenario: App close stops only the compose projects of its folders

- **GIVEN** a workspace folder `/srv/repo` and two running compose projects: `demo` under `/srv/repo` and `other` under `/srv/elsewhere`
- **WHEN** the app closes
- **THEN** exactly one stop SHALL run, for `demo`

#### Scenario: Docker-compose stop completes after Nergal exits on Windows

- **WHEN** Nergal is quitting on Windows and a docker-compose stop is dispatched
- **THEN** the stop command SHALL be spawned detached so it stops every service although Nergal exits mid-stop

#### Scenario: Unix docker stop stays detached

- **WHEN** the docker-compose stop is spawned on Linux or macOS
- **THEN** it SHALL run in its own session through `setsid`

## REMOVED Requirements

### Requirement: Detached background spawn

**Reason**: The post-session runner no longer exists.

**Migration**: The docker-compose stop keeps the same behaviour in "Detached docker-compose stop".
