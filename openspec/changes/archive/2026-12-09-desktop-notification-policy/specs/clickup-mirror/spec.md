## MODIFIED Requirements

### Requirement: First sync is silent; later assignments notify

The system SHALL seed the mirror on its first full sync **without** emitting notifications (the empty mirror would otherwise treat every already-assigned task as new). The system SHALL record that a baseline is established and SHALL emit a desktop notification only for assignments observed after the baseline. A bulk re-assignment SHALL be coalesced into a single notification rather than one per task. The same silent-baseline gate SHALL apply after a database reset.

#### Scenario: First sync of a pre-assigned workspace is silent

- **WHEN** the first full sync runs against a workspace where the user already has assigned tasks
- **THEN** the system SHALL seed the mirror
- **AND** SHALL emit zero assignment notifications

#### Scenario: Post-baseline assignment notifies once

- **WHEN** after the baseline a task is newly assigned to the token's user
- **THEN** the system SHALL emit one desktop notification, only when `notification_level` is `all` and the Nergal window is unfocused (see desktop-notification-policy)

#### Scenario: Bulk assignment is coalesced

- **WHEN** many tasks are assigned to the user between two polls
- **THEN** the system SHALL emit a single coalesced notification, not one per task
