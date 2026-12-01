## MODIFIED Requirements

### Requirement: Cooperative identity from the env hint

On Linux, the system SHALL derive a caller's session from the connecting peer's process, not from the hint alone. At accept it SHALL read the peer pid from the socket credentials and record the peer's start time; on every frame it SHALL walk up to 16 of the peer's ancestors again and check that the start time is unchanged; the caller's session is the live session (the live set of `session-directory`, not the adapter cache) whose PTY shell pid is the nearest ancestor. A reported hint (`NERGAL_SESSION_ID`, or a `CLAUDE_CODE_SESSION_ID` that maps to a session) SHALL resolve to that same session, or the caller is unidentified. A peer with no live session shell among its ancestors SHALL be unidentified, and the error SHALL say that the agent does not run inside a Nergal session terminal. A failed walk leaves the caller unidentified for that frame; a peer whose start time changed SHALL stay unidentified on that connection. On other targets, the system SHALL keep identifying a caller by the hint it reports, validated against the live registry; there identity stays cooperative. Identity SHALL be re-validated on each tool call, and the binding SHALL be torn down on disconnect.

#### Scenario: Valid env id resolves

- **WHEN** a shim whose nearest live-session ancestor is the PTY shell of S reports `NERGAL_SESSION_ID=S`
- **THEN** the daemon SHALL bind the connection to S

#### Scenario: Unknown id is unidentified

- **WHEN** a shim reports an id that matches no live session, even if its ancestors include a live session's shell
- **THEN** the caller SHALL be unidentified (null `whoami`)

#### Scenario: Connect-before-register resolves lazily

- **WHEN** a shim connects before its session is registered or before its shell pid is known, and is initially unidentified
- **THEN** a later tool call SHALL walk again and bind the session once the registry knows the id and its shell pid

#### Scenario: Teardown on disconnect

- **WHEN** a shim disconnects (peer close)
- **THEN** the daemon SHALL drop the connection→session binding and any associated side-map entries

#### Scenario: A killed session's id is unidentified

- **GIVEN** session S had its agent PTY killed, but S is still in the adapter cache
- **WHEN** a shim reports `NERGAL_SESSION_ID=S`, or a `CLAUDE_CODE_SESSION_ID` that maps to S
- **THEN** the caller SHALL be unidentified (null `whoami`)

#### Scenario: A peer outside every Nergal PTY is unidentified

- **GIVEN** live session S with PTY shell pid 500
- **WHEN** a shim whose ancestors are `[app-server 121068, systemd --user 3108, init 1]` reports `NERGAL_SESSION_ID=S`
- **THEN** the caller SHALL be unidentified, and the error SHALL say it does not run inside a Nergal session terminal

#### Scenario: A hint that names another session is unidentified

- **GIVEN** live sessions S (shell 500) and T (shell 600)
- **WHEN** a shim whose ancestors include shell 600 reports `NERGAL_SESSION_ID=S`
- **THEN** the caller SHALL be unidentified

#### Scenario: A peer without a hint resolves by its process

- **GIVEN** live session T with PTY shell pid 600
- **WHEN** a shim whose ancestors include shell 600 reports no hint
- **THEN** the daemon SHALL bind the connection to T

#### Scenario: The nearest session shell wins

- **GIVEN** live session S (shell 500) and live session T (shell 600), where T's shell runs inside S's terminal
- **WHEN** a shim whose ancestors are `[codex 700, shell 600, nergal-dev 650, shell 500]` reports `NERGAL_SESSION_ID=T`
- **THEN** the daemon SHALL bind the connection to T

#### Scenario: A reused peer pid is unidentified

- **GIVEN** a connection bound to S whose peer pid 900 had start time 1000
- **WHEN** a later frame finds pid 900 with start time 2000
- **THEN** the caller SHALL be unidentified for the rest of that connection
