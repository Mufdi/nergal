## ADDED Requirements

### Requirement: Hook events are bound to the sending process's session

On Linux, the hook server SHALL walk the peer's ancestors to the nearest live session's PTY shell before processing an event. An event whose `nergal_session_id` differs from that session SHALL be rejected before any processing (no activity or mode update, identity write, drain, plan-review release or frontend emit), and the rejection SHALL be logged with a rate limit. On other targets the hook server SHALL keep today's behavior.

#### Scenario: A shared agent daemon's Stop is rejected

- **GIVEN** session `s1` whose PTY shell has pid `500`, with mode `running`
- **WHEN** a `Stop` naming `s1` arrives from a peer whose ancestors are `[sh 9100, codex app-server 121068, systemd --user 3108, init 1]`
- **THEN** the event SHALL be rejected, `s1` SHALL stay `running`, and no queued message SHALL be drained for `s1`

#### Scenario: A forged event without a chain is rejected

- **GIVEN** sessions `s1` (shell 500) and `s2` (shell 600)
- **WHEN** a `Stop` naming `s1`, with no `agent_chain`, arrives from a peer whose ancestors include shell 600
- **THEN** the event SHALL be rejected

#### Scenario: An event from the session's own tree is processed

- **GIVEN** session `s1` whose PTY shell has pid `500`
- **WHEN** a `PreToolUse` naming `s1` arrives from a peer whose ancestors are `[nergal 8001, codex 801, shell 500]`
- **THEN** the event SHALL be processed as today




#### Scenario: A reused peer pid is rejected

- **GIVEN** a connection accepted from pid 7 with start time 5
- **WHEN** a line arrives and pid 7 now has start time 6
- **THEN** the line SHALL be rejected


#### Scenario: A forged event for an ended session is rejected

- **GIVEN** live session `s2` (shell 600) and ended session `s1` with stored conversation id `aaaa`
- **WHEN** a `SessionStart` naming `s1` with conversation id `zzzz` arrives from a peer whose ancestors include shell 600
- **THEN** the event SHALL be rejected and `s1`'s conversation id SHALL stay `aaaa`

### Requirement: An event outside every session tree is rejected

On Linux, when the ancestor walk finds no live session, the hook server SHALL reject every event except a `SessionEnd` naming a session that is no longer live, which SHALL follow today's path.

#### Scenario: A late SessionEnd from a killed session keeps today's path

- **GIVEN** session `s1` whose PTY was killed and marked dead
- **WHEN** a `SessionEnd` naming `s1` arrives from its dying agent, whose shell no longer exists
- **THEN** the event SHALL be processed as today and `session:end` SHALL be emitted for `s1`

#### Scenario: A forger outside every session tree is rejected

- **GIVEN** ended session `s1` with stored conversation id `aaaa`
- **WHEN** a `SessionStart` naming `s1` with conversation id `zzzz` arrives from a peer reparented to `systemd --user`, with no live session shell among its ancestors
- **THEN** the event SHALL be rejected and `s1`'s conversation id SHALL stay `aaaa`

### Requirement: The hook server answers each line with a verdict

On every target and for every line it reads, including control messages such as `rescan_agents`, the hook server SHALL write a one-line verdict: `ack`, or `reject` for an event the binding refuses. On Linux it SHALL write the verdict after the ancestor walk and before processing the event.

#### Scenario: The ack follows the walk

- **WHEN** a hook peer exits right after it receives the ack
- **THEN** the event SHALL already be bound to its session and SHALL be processed

### Requirement: The hook CLI waits for the verdict

After writing its event, the hook CLI SHALL wait for the verdict for at most 250 ms. `nergal hook plan-review` SHALL exit at once printing nothing on `reject`; a non-blocking sender SHALL treat `reject` like `ack`.

#### Scenario: The CLI waits for the ack

- **WHEN** `nergal hook send` writes an event
- **THEN** it SHALL wait for the server's ack line before exiting, and SHALL exit after 250 ms if no ack arrives

#### Scenario: A rejected plan review does not block the CLI

- **GIVEN** a `PlanReview` event whose sender is not under any session's PTY shell (Claude Code inside `tmux`)
- **WHEN** the server rejects it
- **THEN** it SHALL answer `reject`, and `nergal hook plan-review` SHALL exit at once printing nothing instead of waiting on its FIFO

#### Scenario: A non-blocking sender treats a reject as an ack

- **WHEN** the server answers `reject` to `nergal hook send`
- **THEN** the sender SHALL exit successfully
