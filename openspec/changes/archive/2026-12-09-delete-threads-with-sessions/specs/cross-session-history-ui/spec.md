## MODIFIED Requirements

### Requirement: Cross-session history right panel

The system SHALL provide a dedicated right-panel view ("Cross-session") that renders the persistent cross-session message history as a navigable thread list plus thread detail. It SHALL be reachable via a TopBar icon and a keyboard shortcut (bound respecting the `event.code` convention; verify `src/stores/shortcuts.ts` for collisions). The history SHALL be reviewable at any time, independent of whether the involved sessions are still active, until one of its participant sessions is deleted (see cross-session-messaging, "Threads are deleted with their sessions").

#### Scenario: Open the panel and read a past thread

- **WHEN** the user opens the Cross-session panel
- **THEN** it SHALL show the list of threads, and selecting one SHALL show its messages in order

#### Scenario: Thread detail shows provenance

- **WHEN** a thread is open
- **THEN** each message SHALL show its sender session, workspace, timestamp, and a hop indicator, and the thread SHALL show its status (active/closed)

#### Scenario: History survives session closure

- **WHEN** a session that participated in a thread is later closed (its terminal ends) but not deleted
- **THEN** that thread SHALL remain fully viewable in the panel


#### Scenario: Deleting a session removes its threads from the panel

- **GIVEN** the panel lists thread `t1` between sessions `A` and `B`, and session `B`'s row shows the chat icon for `t1`
- **WHEN** session `A` is deleted and the backend emits `crossmsg:threads-deleted` with `{ "thread_ids": ["t1"] }`
- **THEN** the panel SHALL reload its thread list and SHALL no longer list `t1`
- **AND** session `B`'s row SHALL no longer show the chat icon or unread badge for `t1`
- **AND** any session whose open thread was `t1` SHALL return to the thread list
- **AND** a session whose open thread is `t2` SHALL keep it
