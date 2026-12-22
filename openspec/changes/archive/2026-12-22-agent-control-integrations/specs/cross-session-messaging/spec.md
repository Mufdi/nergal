## ADDED Requirements

### Requirement: History reads and clearing are available through ctl

With agent control on, the history that the cross-session panel reads (threads, thread messages, conversations, conversation messages, unread counts, live sessions) SHALL be readable through `nergal ctl` for all sessions, marking a thread human-seen SHALL leave `agent_consumed_at` unchanged, and clearing conversations SHALL be a destructive ctl call that asks the user unless free mode is on. The dedicated MCP tools `list_threads` and `read_messages` SHALL stay scoped to the caller's own threads and no dedicated MCP tool SHALL clear history; the generic MCP `ctl` tool runs these commands through the same ctl dialog as the CLI. `nergal ctl crosssession.send` SHALL apply every rule of `send_to_session`, including the `cross_session.enabled` switch, the hop cap, the dedup and the readiness-aware delivery, and SHALL send as the caller's own session.

#### Scenario: ctl reads what MCP does not

- **GIVEN** a thread between sessions `B` and `C`
- **WHEN** the agent of session `A` calls `list_threads` and then runs `nergal ctl crosssession.threads`
- **THEN** the MCP result SHALL NOT list the `B`-`C` thread and the ctl result SHALL list it

#### Scenario: Clearing through ctl is announced to the UI

- **GIVEN** agent control and free mode are on and a conversation between `A` and `B` exists
- **WHEN** an agent runs `nergal ctl crosssession.clear --args '{"conversations":[["A","B"]]}'`
- **THEN** the threads SHALL be deleted and the `crossmsg:threads-deleted` event SHALL be emitted with their ids

#### Scenario: Send maps every status

- **GIVEN** a send whose result status is each of `thread_not_found`, `not_a_participant`, `hop_limit_reached` and `duplicate_suppressed`
- **WHEN** an agent runs `nergal ctl crosssession.send`
- **THEN** the first three SHALL fail with that reason and `duplicate_suppressed` SHALL be a success result

#### Scenario: Send keeps the hop cap

- **GIVEN** a thread already at its hop cap
- **WHEN** an agent in session `A` runs `nergal ctl crosssession.send to=B text=hi thread_id=T1`
- **THEN** the call SHALL fail with the same reason as `send_to_session` and nothing SHALL be stored
