## ADDED Requirements

### Requirement: Every shortcut action is classified for agent control

Every action in the shortcut registry (`src/stores/shortcuts.ts`) SHALL have exactly one row in the agent control classification table (`ui.action`), and the coverage ledger SHALL cover it. A row SHALL state whether the action is runnable by an agent, and whether it is destructive. A developer who adds, renames or removes a shortcut action SHALL update the table in the same change. A test SHALL fail when the registry and the table differ, and SHALL print the missing or extra id with the remediation `Fix: add a row to ctl/commands/ui_actions.rs and an entry to ctl/coverage.rs`. This requirement adds no keybinding and changes no key.

#### Scenario: New shortcut without a row

- **GIVEN** a developer adds the action `open-foo` to the shortcut registry
- **WHEN** the test suite runs
- **THEN** the classification test SHALL fail and name `open-foo`

#### Scenario: Removed shortcut leaves a row

- **GIVEN** a developer removes the action `rename-branch` from the registry
- **WHEN** the test suite runs
- **THEN** the classification test SHALL fail and name `rename-branch` as extra

#### Scenario: Palette-only action is classified too

- **GIVEN** the key-less action `provider-status-claude`
- **WHEN** the test suite runs
- **THEN** it SHALL have a row, and it SHALL be runnable and not destructive
