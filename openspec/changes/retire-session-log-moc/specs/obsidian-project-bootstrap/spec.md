## ADDED Requirements

### Requirement: A new workspace shares the vault
When the user adds a folder that is not a workspace yet, from the sidebar or through a deep link that they confirm, and the active workspaces with a stored vault all have the same one, the system SHALL store that `vault_root`, `vault_name` and `render_wikilinks` for the new workspace, and nothing else from it. An archived workspace shares nothing. When the active workspaces have different vaults, nothing SHALL be stored. A vault that comes only from the global override file SHALL NOT be stored, because the file already applies to every workspace. It SHALL write no file in the vault and SHALL show no dialog. A failure to store them SHALL NOT stop the workspace from being added. A workspace that an agent adds through agent control SHALL NOT get the vault of another workspace.

#### Scenario: A new workspace inherits the shared vault only

- **GIVEN** workspace `A` with `vault_root` `/srv/notes`, `vault_name` `notes`, `render_wikilinks` `false` and a quick capture note
- **WHEN** the user adds the workspace `B`, which has no stored settings
- **THEN** the settings of `B` SHALL hold `/srv/notes`, `notes` and `render_wikilinks` `false`
- **AND** `B` SHALL hold no quick capture path, no templates path and no default pins

#### Scenario: A workspace with its own settings inherits nothing

- **GIVEN** workspace `A` with `vault_root` `/srv/notes` and `vault_name` `notes`
- **AND** workspace `B` with the stored `vault_root` `/srv/own` and no `vault_name`
- **WHEN** the vault of another workspace is offered to `B`
- **THEN** the settings of `B` SHALL still hold `/srv/own` and no `vault_name`

#### Scenario: The vault reaches a workspace that the user adds

- **GIVEN** workspace `A` with the stored `vault_root` `/srv/notes`
- **WHEN** the user adds a folder that is no workspace yet
- **THEN** the stored settings of the new workspace SHALL hold `/srv/notes`

#### Scenario: Adding an existing workspace again stores nothing

- **GIVEN** workspace `A` with the stored `vault_root` `/srv/notes` and workspace `C` with no stored settings
- **WHEN** the user adds the folder of `C` again
- **THEN** `C` SHALL still have no stored Obsidian settings

#### Scenario: An archived workspace shares no vault

- **GIVEN** the archived workspace `A` with `vault_root` `/srv/notes` and the active workspace `C` with `vault_root` `/srv/active`
- **WHEN** the user adds the workspace `B`
- **THEN** the settings of `B` SHALL hold `/srv/active`

#### Scenario: Different vaults share nothing

- **GIVEN** the active workspaces `A` with `vault_root` `/srv/notes` and `C` with `vault_root` `/srv/other`
- **WHEN** the user adds the workspace `B`
- **THEN** `B` SHALL have no stored Obsidian settings

#### Scenario: A vault from the override file only is not stored

- **GIVEN** workspace `A` with stored settings and no stored `vault_root`
- **AND** a global override file that sets `vault_root`
- **WHEN** the user adds the workspace `B`
- **THEN** `B` SHALL have no stored Obsidian settings

#### Scenario: A failure to store the vault does not stop the workspace

- **GIVEN** the settings of the new workspace cannot be stored
- **WHEN** the user adds the folder
- **THEN** the workspace SHALL be added

#### Scenario: Adding a workspace shows no dialog

- **GIVEN** a workspace with a vault
- **WHEN** the user adds another folder as a workspace
- **THEN** the workspace SHALL appear in the sidebar and no dialog SHALL open

#### Scenario: A workspace that an agent adds gets no vault

- **GIVEN** workspace `A` with `vault_root` `/srv/notes`
- **WHEN** an agent adds the workspace `B` through agent control
- **THEN** `B` SHALL have no stored Obsidian settings

## MODIFIED Requirements

### Requirement: Index note template
When an agent asks for a project note, the system SHALL write a markdown file at the target path inside the vault, `<vault_root>/Projects/<workspace name>/index.md` by convention (creating intermediate directories if needed). The file MUST contain:

- A `# <workspace name>` heading.
- A `## Workspace` section with a link to `nergal://open-workspace?path=<abs path>`, percent-encoded, and the plain path below it.
- A `## Decisions` section (empty placeholder).
- A `## Log` section (empty placeholder).

The system SHALL NOT overwrite an existing file at that path.

#### Scenario: Confirm writes a fresh template

- **WHEN** an agent asks for the project note of the workspace "foo"
- **AND** `<vault_root>/Projects/foo/index.md` does not exist
- **THEN** the file SHALL be written with the template body
- **AND** intermediate directories SHALL be created as needed

#### Scenario: Existing index.md is not overwritten

- **WHEN** an agent asks for the project note
- **AND** `<vault_root>/Projects/foo/index.md` already exists
- **THEN** no write SHALL occur
- **AND** the result SHALL say that the note was not created

## REMOVED Requirements

### Requirement: Post-workspace-create prompt

**Reason**: The user does not want the dialog (2026-12-26).

**Migration**: Existing project notes stay. A new workspace shares the vault without a dialog. An agent can still create the note through agent control.

### Requirement: Suggested layout easter egg

**Reason**: The layout set only the session log and MOC paths.

**Migration**: None. Stored paths stay in the database, unread.
