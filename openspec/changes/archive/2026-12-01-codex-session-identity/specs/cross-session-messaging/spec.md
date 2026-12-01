## ADDED Requirements

### Requirement: No wake before the first completed turn

The system SHALL NOT paste a wake note into a session's PTY unless the process group in the PTY's foreground is the one that completed the session's last turn. While there is no turn owner, or the foreground group differs from it, `send_to_session` SHALL report `queued`, messages SHALL stay queued, and they SHALL be drained when a turn completes. The rule SHALL hold for every agent.

#### Scenario: Fresh session queues until its first turn ends

- **GIVEN** a live Codex session that has not completed a turn
- **WHEN** another session calls `send_to_session` to it
- **THEN** the send status SHALL be `queued`, no text SHALL be written to its PTY and the message SHALL stay queued

#### Scenario: First completed turn drains the queue

- **GIVEN** a fresh session with a queued message
- **WHEN** its first top-level `Stop` arrives and its agent is ready
- **THEN** the wake note SHALL be pasted and submitted

#### Scenario: A fresh Claude Code session also waits

- **GIVEN** a fresh Claude Code session whose root status reports idle before any turn
- **WHEN** another session calls `send_to_session` to it
- **THEN** no text SHALL be written to its PTY until its first turn completes

#### Scenario: Every readiness state is covered

- **WHEN** the wake decision is evaluated over every combination of turn owner (none, group A, completed marker without group), foreground group (shell, A, another group B, unreadable), terminal mode (canonical, raw, unreadable) and session mode (idle, running)
- **THEN** on Unix a paste SHALL happen only for owner A, foreground A, raw mode and idle mode; the marker without a group SHALL allow a paste only on targets without process groups, with an unreadable foreground and idle mode

#### Scenario: Another program in the foreground

- **GIVEN** a session whose agent completed a turn as group 801 and then exited, and the user runs `vim` (group 950, raw mode) in that PTY
- **WHEN** a drain runs for it
- **THEN** no text SHALL be written to its PTY

### Requirement: A completed turn records its owner

When a turn completes (top-level `Stop`, root status from working to done or idle, or `agent_completed`), the system SHALL record the PTY's foreground process group as the turn owner, never the shell's group. On Linux, for a hook event, the hook process or one of its ancestors SHALL belong to that group; on macOS the group is recorded without that check. The record SHALL be cleared when the PTY stops being live. Targets without process groups SHALL record a marker without a group.

#### Scenario: An agent relaunched in the same PTY

- **GIVEN** a session whose agent completed a turn as group 801 and exited, and the user starts the agent again (group 960) in that PTY
- **WHEN** a message is sent before the new agent completes a turn
- **THEN** the send status SHALL be `queued` and no text SHALL be written until group 960 completes a turn

#### Scenario: The shell's group never becomes the turn owner

- **GIVEN** a session whose agent sent `Stop` and quit before the server read the foreground group, so the shell (pid 500) is in the foreground
- **WHEN** the `Stop` is processed
- **THEN** no turn owner SHALL be recorded, and a later drain SHALL write nothing

#### Scenario: A first idle report is not a turn

- **GIVEN** a fresh Claude Code session
- **WHEN** its first OSC 7501 report is `idle`
- **THEN** no turn owner SHALL be recorded

### Requirement: Codex root status counts only while Codex leads the terminal

Codex reports its root status with OSC 7501 without ever sending the query. For a Codex session, an unsolicited OSC 7501 report SHALL apply only while the PTY's foreground process group is not the shell's group and its leader executable file name is `codex` or starts with `codex-`. The check SHALL run for each report and SHALL NOT arm the PTY. Claude Code keeps the rule that reports apply once its query was seen.

#### Scenario: A Codex turn end shows done and enables the wake

- **GIVEN** a Codex session whose process leads the foreground group and whose root status is `working`
- **WHEN** the report `state=done:app=codex` arrives without any query
- **THEN** the root status SHALL become `done`, the session indicator SHALL show done, and the foreground group SHALL be recorded as the turn owner so a queued message can wake the session

#### Scenario: A report from another program is ignored

- **GIVEN** a Codex session whose agent exited, so the shell (or `cat`) is in the foreground
- **WHEN** a report `state=done:app=codex` is printed in that PTY
- **THEN** the root status SHALL NOT change and no turn owner SHALL be recorded

#### Scenario: A first idle report records no turn owner

- **GIVEN** a fresh Codex session whose process leads the foreground group
- **WHEN** its first report is `state=idle:app=codex`
- **THEN** the root status SHALL become `idle` and no turn owner SHALL be recorded

### Requirement: A wake pastes only into a ready agent

Right before a wake note is pasted, the system SHALL check that the PTY's foreground process group equals the session's turn owner (which excludes the shell) and that the terminal is in non-canonical mode. When a check fails, or on a Unix target (Linux, macOS) a value cannot be read, nothing SHALL be written and the messages SHALL stay queued. On targets without process groups (Windows) the completed-turn marker alone SHALL allow the paste.

#### Scenario: Shell in the foreground

- **GIVEN** an idle target that completed a turn and whose PTY foreground process group is its shell (pid 500)
- **WHEN** a drain runs for it
- **THEN** no text SHALL be written to its PTY and its messages SHALL stay queued

#### Scenario: Terminal still canonical

- **GIVEN** an idle target that completed a turn, with its agent in the foreground and `ICANON` set
- **WHEN** a drain runs for it
- **THEN** no text SHALL be written to its PTY

#### Scenario: Agent ready

- **GIVEN** an idle target that completed a turn, with its agent (pid 801) in the foreground and `ICANON` clear
- **WHEN** a drain runs for it
- **THEN** the wake note SHALL be pasted and submitted

### Requirement: On Linux a wake is withheld while another process may hold the terminal

On Linux the system SHALL also withhold a wake when the group leader's start time differs from the one recorded with the turn owner, when any process of the foreground group other than the agent's own recorded pids has its stdin on the session's PTY slave, or when `/proc` cannot be read. This check SHALL run only when the wake is evaluated.

#### Scenario: An editor opened by the agent holds the terminal

- **GIVEN** an idle target that completed a turn, with its agent (pid 801) in the foreground group, `ICANON` clear, and a child `$EDITOR` (pid 802) in the same group whose stdin is the session's PTY slave
- **WHEN** a drain runs for it on Linux
- **THEN** no text SHALL be written to its PTY and its messages SHALL stay queued

#### Scenario: A recycled leader pid is not the agent

- **GIVEN** a recorded turn owner whose group leader start time is 10 and a process now holding that pid with start time 11
- **WHEN** a drain runs for it on Linux
- **THEN** no text SHALL be written to its PTY

### Requirement: A withheld wake is retried by a readiness poll

While a session is live, idle and has queued messages, a readiness poll SHALL re-check the wake conditions with backoff and SHALL drain on the first ready check. Polling SHALL stop when the session is no longer live, no longer idle, or has no queued message.

#### Scenario: The poll delivers once the agent is ready

- **GIVEN** a withheld wake for a live idle target with queued messages
- **WHEN** a later poll finds the agent ready
- **THEN** that poll SHALL paste the wake note, and polling SHALL stop when the session is no longer live, no longer idle, or has no queued message

## MODIFIED Requirements

### Requirement: Relayed context is non-authoritative (labeling + documented limits only)

Cross-session relayed context SHALL be treated as carrying no user authority, scoped to what nergal can actually enforce. nergal CANNOT attribute a downstream autonomous action to a relayed message (the agent's reasoning is unobservable), so a provenance flag on nergal's gates is NOT used. The enforceable controls are: (1) injected wake/`additionalContext` SHALL be labeled as relayed and advisory, naming the origin session; (2) the system SHALL document that nergal's own gates (plan-review FIFO, the `agent-spawned-worktrees` human gate) are human-decided by construction (a relayed message cannot auto-satisfy them), and that nergal cannot override the target agent's own `--permission-mode`. The label SHALL also say that answering the sender with `send_to_session` is allowed, so an agent does not read "advisory" as a ban on replying.

#### Scenario: Injected context is framed as non-authoritative

- **WHEN** a wake prompt or `additionalContext` is injected for a relayed message
- **THEN** its text SHALL identify the originating session and mark the content as relayed/advisory, not an instruction carrying user authority

#### Scenario: The label permits a reply

- **WHEN** the wake note, the `read_messages` result note, or the `read_messages` tool description is produced
- **THEN** its text SHALL contain `advisory`, `not an instruction` and `send_to_session`, and SHALL state that the agent may reply with `send_to_session`

#### Scenario: No provenance flag is claimed

- **WHEN** a session acts on a relayed message and later reaches a nergal gate
- **THEN** the system SHALL rely on the gate's existing human decision (not a provenance flag), since the action cannot be attributed to the relayed message

#### Scenario: Agent permission-mode limitation is documented

- **WHEN** the target agent runs under a bypass/auto `--permission-mode`
- **THEN** the design SHALL document that nergal cannot override that posture, rather than implying an enforcement it does not have
