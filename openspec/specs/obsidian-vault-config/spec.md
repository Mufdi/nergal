# obsidian-vault-config Specification

## Purpose
TBD - created by archiving change obsidian-bridge. Update Purpose after archive.

## Requirements

### Requirement: Vault root activation gate
The system SHALL treat `vault_root` as the master switch for every Obsidian-touching feature. When `vault_root` is null for the active workspace (after applying the optional global TOML override), the system SHALL NOT render any Obsidian-related UI affordances, MUST NOT register any Obsidian shortcut handlers as active, and MUST NOT load any Obsidian-touching backend writers.

#### Scenario: Workspace with no vault configured

- **WHEN** the user opens a workspace whose `obsidian_config` row has `vault_root = NULL` and no global TOML overrides it
- **THEN** the "Open in Obsidian" buttons SHALL NOT appear in file panel, OpenSpec viewer, or plan panel
- **AND** the keyboard shortcuts `ctrl+alt+q`, `ctrl+alt+v`, `ctrl+shift+v` SHALL surface a toast "Configure Settings → Obsidian Integration" instead of triggering the action
- **AND** the wikilink remark plugin SHALL no-op (no AST rewrites)

#### Scenario: Workspace with vault_root set

- **WHEN** the user opens a workspace whose resolved config has a non-null `vault_root`
- **THEN** every Obsidian feature whose specific channel is also configured SHALL be active
- **AND** features whose channel paths are still null (e.g. `quick_capture_path = null`) SHALL show their UI affordance as disabled with a tooltip explaining which setting is missing

### Requirement: Per-workspace channel registry with global override
The system SHALL store the Obsidian configuration per workspace in a SQLite table `obsidian_config` keyed by `workspace_id` (foreign key to `workspaces.id`, ON DELETE CASCADE). The system SHALL also support an optional global TOML override file whose fields override the matching SQLite columns when present.

The settings columns SHALL be: `vault_root TEXT`, `vault_name TEXT`, `quick_capture_path TEXT`, `templates_path TEXT`, `render_wikilinks INTEGER NOT NULL DEFAULT 1`, `updated_at INTEGER NOT NULL`. The table SHALL keep `session_log_path TEXT`, `moc_path TEXT` and `backlinks_enabled INTEGER NOT NULL DEFAULT 0`. The system SHALL NOT read or write these three columns of an existing row.

#### Scenario: Per-workspace configuration

- **WHEN** the user configures Settings → Obsidian Integration while workspace A is active
- **THEN** the settings SHALL be saved against workspace A's `obsidian_config` row
- **AND** switching to workspace B SHALL show B's own configuration (which may be empty or different)

#### Scenario: Global TOML override

- **WHEN** the global override file contains `vault_root = "/srv/obsidian"` and a workspace's SQLite row has `vault_root = NULL`
- **THEN** the resolved config for that workspace SHALL use `/srv/obsidian` as the vault root
- **WHEN** the same workspace's SQLite row sets `vault_root = "/srv/other"` and the TOML still has `/srv/obsidian`
- **THEN** the TOML value SHALL win (override semantics: any non-null TOML field beats the workspace field)

#### Scenario: Workspace deletion cascades

- **WHEN** a workspace is deleted from the sidebar
- **THEN** its `obsidian_config` row SHALL be deleted automatically via the foreign-key cascade
- **AND** the user's vault files SHALL NOT be touched

### Requirement: Settings section UX

The Settings dialog SHALL expose an "Obsidian" section in the "Integrations" group. The section MUST contain these controls: `Vault root`, `Vault name (override)`, `Quick capture channel`, `Templates channel (directory)`, `Search subdir (vault-relative)`, `Default pinned notes` and `Render wikilinks`. It SHALL NOT offer a session log, MOC or backlinks setting. Only `Vault root` SHALL validate its path. A failed validation SHALL NOT block saving. The section SHALL show the settings of the selected workspace only.

#### Scenario: Open Settings → Obsidian Integration

- **GIVEN** a workspace whose `vault_root` is `/srv/missing`, a folder that does not exist
- **WHEN** the user opens the "Obsidian" section of Settings
- **THEN** the section SHALL show the seven controls of this requirement
- **AND** it SHALL NOT show `Session log channel`, `MOC channel (directory)` or `Reverse backlinks`
- **AND** an error line SHALL show under `Vault root` only

#### Scenario: Settings shows no vault of another workspace

- **GIVEN** workspace `A` with `vault_root` `/srv/notes` and workspace `B` with no vault
- **WHEN** the user opens the "Obsidian" section for `B`
- **THEN** `Vault root` SHALL be empty

#### Scenario: Save with vault_root set, other paths empty

- **WHEN** the user enters only `vault_root` and clicks Apply
- **THEN** the configuration SHALL be saved
- **AND** quick capture SHALL show the notice `Quick capture path not set` until its path is set

### Requirement: Activation event for downstream consumers
The system SHALL emit a Tauri event `obsidian:config-changed` after every successful save of `obsidian_config`, carrying the updated `ResolvedObsidianConfig` for the affected workspace.

#### Scenario: Settings save triggers downstream listeners

- **WHEN** the user saves changes in the Obsidian Integration section
- **THEN** `obsidian:config-changed` SHALL be emitted with the resolved post-override configuration
- **AND** the templates watcher SHALL tear down + re-spawn against the new `templates_path` if it changed
- **AND** the markdown remark plugin SHALL refresh its provider context so future renders pick up the new `vault_root` / `vault_name` / `render_wikilinks` toggle

### Requirement: Nergal writes no session notes

Nergal SHALL NOT write a session log, a per-session note or a backlink into any vault. Session end, app close, app start, session deletion and workspace deletion SHALL NOT create or change such a note. Existing notes and leftover files of earlier versions SHALL stay unchanged.

#### Scenario: Deleting a workspace writes no session note

- **GIVEN** a workspace whose stored row holds a log note `log.md` and a note folder `MOCs` in an empty vault, and one session with a worktree and one completed task
- **WHEN** the user deletes the workspace
- **THEN** the vault SHALL hold 0 files and 0 folders
- **AND** the worktree folder and the session row SHALL NOT exist

#### Scenario: Session end and app close leave an existing log unchanged

- **GIVEN** a stored log note `log.md` with the content `old entry` and a live session with a terminal
- **WHEN** the session ends and the user then closes the app
- **THEN** `log.md` SHALL hold exactly `old entry`
- **AND** the vault SHALL hold no new file
- **AND** the terminal shell of the session SHALL NOT be running

#### Scenario: Leftover marker files stay untouched

- **GIVEN** the app config folder holds `pending-mocs/S1.json` from an earlier version
- **WHEN** Nergal starts
- **THEN** `pending-mocs/S1.json` SHALL keep its content and no note SHALL be written
- **AND** no toast about session snapshots SHALL show

#### Scenario: The retired subcommand is refused

- **WHEN** a shell runs `nergal post-session`
- **THEN** the exit code SHALL be 2 and the error output SHALL contain `unrecognized subcommand`

### Requirement: Retired Obsidian settings are ignored and preserved

The system SHALL load an earlier configuration that holds `session_log_path`, `moc_path` or `backlinks_enabled` without an error. It SHALL NOT return these settings. A save SHALL leave their stored values unchanged, so an earlier version can read them again.

#### Scenario: A config read omits the retired settings

- **GIVEN** a workspace whose stored row holds a vault root and all three retired values
- **WHEN** an agent runs `nergal ctl obsidian.config-get workspace_id=W1`
- **THEN** the result SHALL hold `vault_root`
- **AND** it SHALL NOT hold the keys `session_log_path`, `moc_path` or `backlinks_enabled`

#### Scenario: An old override file still loads

- **GIVEN** a global override file with `vault_root = "/srv/notes"`, `session_log_path = "/srv/notes/log.md"`, `moc_path = "/srv/notes/MOCs"` and `backlinks_enabled = true`
- **WHEN** the config of a workspace is resolved
- **THEN** `vault_root` SHALL be `/srv/notes`

#### Scenario: An old settings payload keeps the stored values

- **GIVEN** a stored row with `session_log_path` `/srv/notes/log.md`, `moc_path` `/srv/notes/MOCs` and `backlinks_enabled` 1
- **WHEN** a save carries `session_log_path` `/srv/notes/other.md` and `render_wikilinks` `false`
- **THEN** the save SHALL succeed and `render_wikilinks` SHALL be `false`
- **AND** the three stored values SHALL be `/srv/notes/log.md`, `/srv/notes/MOCs` and 1

### Requirement: The other Obsidian features and session teardown keep working

Quick capture, pinned notes, templates, `obsidian://` links, project notes and the release of per-session state at session end SHALL work as before, with or without retired values stored.

#### Scenario: Quick capture, pins and templates work beside retired values

- **GIVEN** a vault with `Templates/daily.md` and `a.md`, a stored quick capture note `Inbox.md`, and all three retired values
- **WHEN** an agent captures `idea`, pins `a.md` into a session and lists the templates
- **THEN** `Inbox.md` SHALL end with `idea`, an empty line and `#nergal-inbox`
- **AND** the session pins SHALL hold `a.md` and the list SHALL hold `daily`

#### Scenario: Links to and from the vault still work

- **GIVEN** a vault folder named `notes` with `a.md`, and all three retired values stored
- **WHEN** an agent asks for the URI of `a.md` and creates the project note `Projects/Alpha/index.md`
- **THEN** the URI SHALL start with `obsidian://open?`
- **AND** the project note SHALL contain `nergal://open-workspace?path=`

#### Scenario: Session end releases the cached PR signature

- **GIVEN** a cached PR signature `pr:7` for session `S1` and `pr:9` for session `S2`
- **WHEN** session `S1` ends
- **THEN** no signature SHALL be cached for `S1` and `S2` SHALL keep `pr:9`
