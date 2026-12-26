## MODIFIED Requirements

### Requirement: Post-workspace-create prompt
The system SHALL, immediately after `create_workspace` resolves successfully, present a one-time modal prompt offering to create a matching vault note. The prompt MUST appear only when the new workspace or another workspace resolves a non-null `obsidian_config.vault_root`. The prompt MUST be dismissible without side effects. Confirming the prompt SHALL NOT set any channel path. When the workspace has no stored settings and another workspace has a vault, confirming SHALL store that `vault_root`, `vault_name` and `render_wikilinks` for the workspace, and nothing else from it.

#### Scenario: Workspace created with vault configured globally

- **WHEN** the user adds a new workspace
- **AND** the global override file provides `vault_root = /srv/obsidian`
- **THEN** after `create_workspace` resolves, a modal SHALL appear titled "Add a project note to your Obsidian vault?"
- **AND** the modal SHALL show the target path `/srv/obsidian/Projects/<workspace name>/index.md`
- **AND** the modal SHALL NOT offer "Apply suggested layout"

#### Scenario: A new workspace inherits the shared vault only

- **GIVEN** workspace `A` with `vault_root` `/srv/notes`, `vault_name` `notes`, `render_wikilinks` `false` and a quick capture note
- **AND** workspace `B` with no stored settings
- **WHEN** the user confirms the prompt for `B`
- **THEN** the settings of `B` SHALL hold `/srv/notes`, `notes` and `render_wikilinks` `false`
- **AND** `B` SHALL hold no quick capture path, no templates path and no default pins

#### Scenario: Workspace created with no vault

- **WHEN** the user adds a new workspace
- **AND** neither the new workspace nor any other workspace resolves a `vault_root`
- **THEN** no prompt SHALL appear
- **AND** the workspace SHALL be added silently as before

#### Scenario: User declines the prompt

- **WHEN** the user dismisses the prompt without confirming
- **THEN** no vault file SHALL be written
- **AND** no per-workspace config changes SHALL be applied

## REMOVED Requirements

### Requirement: Suggested layout easter egg

**Reason**: The layout set only the session log and MOC paths.

**Migration**: The prompt creates the project note and sets no channel path. The inheritance of the shared vault stays.
