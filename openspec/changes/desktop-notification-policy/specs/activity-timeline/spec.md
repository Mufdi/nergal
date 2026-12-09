## MODIFIED Requirements

### Requirement: Background session notification entries

The system SHALL add a `subagent` activity entry and, when the notification policy allows it (desktop-notification-policy: kind `info`), a desktop notification for `Notification` hooks of type `agent_completed`, with message `Background agent finished` and the notification `message` as detail. For type `agent_needs_input`, the attention entry SHALL read `Background agent needs input`.

#### Scenario: Background session completes
- **WHEN** `Notification {notification_type: "agent_completed", message: "Refactor done"}` arrives for session 2
- **THEN** session 2 Activities SHALL gain the entry `Background agent finished` with detail `Refactor done`

#### Scenario: Background session waits for input
- **WHEN** `Notification {notification_type: "agent_needs_input", message: "Agent X is waiting"}` arrives for session 2
- **THEN** session 2 Activities SHALL gain the entry `Background agent needs input` with detail `Agent X is waiting`
