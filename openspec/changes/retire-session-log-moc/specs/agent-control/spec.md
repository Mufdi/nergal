## ADDED Requirements

### Requirement: Obsidian commands for vault notes

The registry SHALL hold `obsidian.config-get`, `obsidian.config-set`, `obsidian.uri`, `obsidian.pre-bootstrap`, `obsidian.create-project-note`, `obsidian.templates`, `obsidian.quick-capture`, `obsidian.pin`, `obsidian.unpin`, `obsidian.pins`, `obsidian.read-note`, `obsidian.resolve-note`, `obsidian.reinject-note` and `obsidian.injection-tier`. `obsidian.config-get` SHALL return the resolved config of a workspace and `enabled`. `obsidian.config-set` SHALL take `{workspace_id, config}`, SHALL be destructive with rule `always`, SHALL reject unknown config fields, and SHALL merge: only the fields present in `config` change and every other field, including `default_pinned_note_paths`, keeps its value. The call SHALL check each field it carries by the type of the field, and SHALL check the resulting config again in the executor after the dialog, against the stored row read at that moment (the base of the merge is the stored row, not the config resolved with the global override file; the root used for the checks is the stored `vault_root`, and a call that carries path fields with no stored root and no `vault_root` of its own SHALL return `no_vault`). The result SHALL list in `shadowed_by_override` every saved field that the global override file also sets, because `config-get` returns the override value and the agent would otherwise see no change. `vault_root` is an absolute folder: it SHALL pass "Vault file access rules" as a root. `quick_capture_path` is a note file: absolute, inside the vault root, extension `.md` after the normalization the app already applies. A relative note or folder path SHALL return `path_denied` naming the field, and every checked note and folder path SHALL be stored as the canonical path that the check returns. When the resulting config has no `vault_root` (the call clears it, or none is stored), a call that carries a path field with a value SHALL return `no_vault` and store nothing. `templates_path` is a folder: absolute, inside the vault root, with no `.md` requirement and no `.obsidian` or `.git` component. `search_subdir` is relative to the vault: no leading `/`, no `..` and no `.obsidian` or `.git` component. Each entry of `default_pinned_note_paths` is a note path, vault-relative or absolute, and SHALL resolve inside the vault with the `.md` rule; each entry SHALL be stored as the canonical path, so a vault-relative entry is stored absolute and a new session pins it. `vault_name` and `render_wikilinks` SHALL NOT be checked. `session_log_path`, `moc_path` and `backlinks_enabled` are unknown config fields. A failing field SHALL return `path_denied` naming the field, before the dialog and again before the write. When `vault_root` is in the call, every stored path field SHALL be checked against the new root; otherwise a stored value that the call does not carry SHALL NOT block the call, even when it lies outside the vault. The dialog details SHALL list each path field of the resulting config. `obsidian.uri`, `obsidian.pre-bootstrap`, `obsidian.templates`, `obsidian.pins`, `obsidian.read-note`, `obsidian.resolve-note` and `obsidian.injection-tier` SHALL be non-destructive reads. `obsidian.create-project-note` SHALL take `{workspace_id, target_path}` only and SHALL NOT take `suggested_layout`: it SHALL return `no_vault` when the workspace has no stored config row with a `vault_root`, and SHALL NOT copy a sibling workspace's vault or write any config field. `obsidian.create-project-note` and `obsidian.quick-capture` SHALL write only inside the workspace vault, SHALL never overwrite an existing note, and SHALL be non-destructive. `obsidian.pin`, `obsidian.unpin` and `obsidian.reinject-note` SHALL take `session_id` and a note path, SHALL reject a path outside the session's vault with `path_denied` (a stale pin outside the vault is removed by the user in the pin panel, not by the command), and SHALL be non-destructive. `obsidian.reinject-note` into a session other than the caller's SHALL apply the readiness rules of `session.send`: `not_ready` when the agent is busy or the user has a draft in its input. `obsidian.templates` SHALL list the templates of the workspace and SHALL move the watcher of the open window only when the workspace is the one the window shows. `obsidian.quick-capture` SHALL write the block of the window capture, which ends with the line `#nergal-inbox`, and SHALL open the note without following a symbolic link in any component of the path, so a link placed after the check returns `path_denied` and writes nothing. The command `obsidian_open_uri` stays a human-only action because it opens another application.

#### Scenario: Read the config

- **GIVEN** workspace `W1` has a vault root configured
- **WHEN** an agent runs `nergal ctl obsidian.config-get workspace_id=W1 --json`
- **THEN** the result SHALL hold `enabled` as `true` and the resolved `vault_root`

#### Scenario: Changing the vault root asks

- **GIVEN** agent control is on and free mode is off
- **WHEN** an agent runs `nergal ctl obsidian.config-set workspace_id=W1 --args '{"workspace_id":"W1","config":{"vault_root":"/srv/notes"}}'`
- **THEN** a dialog SHALL list the path fields of the resulting config before it changes

#### Scenario: Config-set merges

- **GIVEN** the workspace config holds a quick-capture path and two default pins inside `/srv/notes`
- **WHEN** an agent sets only `render_wikilinks` to `false`
- **THEN** the quick-capture path and both default pins SHALL be unchanged

#### Scenario: A quick capture path outside the vault is refused

- **GIVEN** the vault root is `/srv/notes`
- **WHEN** an agent sets `quick_capture_path` to `/srv/repo/CLAUDE.md`
- **THEN** the error reason SHALL be `path_denied`, no dialog SHALL show and the config SHALL NOT change

#### Scenario: A dot-dot escape is refused

- **WHEN** an agent sets `templates_path` to `/srv/notes/../repo`
- **THEN** the error reason SHALL be `path_denied`

#### Scenario: Quick capture appends in the vault

- **GIVEN** the workspace has a quick-capture note path inside the vault
- **WHEN** an agent runs `nergal ctl obsidian.quick-capture workspace_id=W1 text="idea"`
- **THEN** the note SHALL end with a new entry holding `idea` and the tag line, and the result SHALL hold the note path

#### Scenario: Project note never overwrites

- **GIVEN** the target note already exists with the body `keep me`
- **WHEN** an agent runs `nergal ctl obsidian.create-project-note workspace_id=W1 target_path=Projects/Alpha/index.md`
- **THEN** the note body SHALL still be `keep me` and the result SHALL hold `"created":false`

#### Scenario: Project note never touches the config

- **GIVEN** workspace `W2` has no stored obsidian config and a sibling workspace has a vault
- **WHEN** an agent runs `nergal ctl obsidian.create-project-note workspace_id=W2 target_path=Projects/Beta/index.md`
- **THEN** the error reason SHALL be `no_vault` and the stored config of `W2` SHALL NOT exist

#### Scenario: Folder fields accept folders

- **GIVEN** the vault root is `/srv/notes`
- **WHEN** an agent sets `templates_path` to `/srv/notes/Templates`
- **THEN** `/srv/notes/Templates` SHALL be stored and SHALL NOT be refused for lacking `.md`

#### Scenario: A relative search subdir with dot-dot is refused

- **WHEN** an agent sets `search_subdir` to `../repo`
- **THEN** the error reason SHALL be `path_denied` naming `search_subdir`

#### Scenario: A stored value outside the vault does not block an unrelated change

- **GIVEN** the stored `templates_path` lies outside the vault
- **WHEN** an agent sets only `render_wikilinks` to `false`
- **THEN** the call SHALL succeed

#### Scenario: The vault root changes during the dialog

- **GIVEN** the dialog for a `templates_path` change is open and the user then changes `vault_root` in Settings
- **WHEN** the user clicks "Allow"
- **THEN** the executor SHALL check the path against the new root and SHALL return `path_denied` when it is outside

#### Scenario: A null vault root does not unlock the path fields

- **GIVEN** the vault root is `/srv/notes`
- **WHEN** an agent sets `vault_root` to `null` and `quick_capture_path` to `/srv/repo/CLAUDE.md` in one call
- **THEN** the error reason SHALL be `no_vault` or `path_denied` and the config SHALL NOT change

#### Scenario: A relative note or folder path is refused

- **WHEN** an agent sets `quick_capture_path` to `proj/inbox.md`
- **THEN** the error reason SHALL be `path_denied` naming `quick_capture_path` and the config SHALL NOT change

#### Scenario: Default pins are stored as canonical paths

- **GIVEN** the vault root is `/srv/notes` and `/srv/notes/Projects/Alpha.md` exists
- **WHEN** an agent sets `default_pinned_note_paths` to `["Projects/Alpha.md"]`
- **THEN** the stored list SHALL be `["/srv/notes/Projects/Alpha.md"]`

#### Scenario: A templates read does not move the watcher of another workspace

- **GIVEN** the open window shows the templates of `W2`
- **WHEN** an agent runs `nergal ctl obsidian.templates workspace_id=W1`
- **THEN** the templates of `W1` SHALL be listed and the watcher SHALL NOT change

#### Scenario: A quick capture ends with the inbox tag line

- **GIVEN** the workspace has a quick-capture note path inside the vault
- **WHEN** an agent runs `nergal ctl obsidian.quick-capture workspace_id=W1 text="idea"`
- **THEN** the note SHALL end with the lines `idea`, an empty line and `#nergal-inbox`

#### Scenario: A global override root does not give a workspace a vault

- **GIVEN** workspace `W2` has no stored config row and the global override file sets `vault_root`
- **WHEN** an agent runs `nergal ctl obsidian.create-project-note workspace_id=W2 target_path=Projects/Beta/index.md`
- **THEN** the error reason SHALL be `no_vault` and no note SHALL be written

#### Scenario: Unpin refuses a path outside the vault

- **GIVEN** session `S1` has a vault at `/srv/vault`
- **WHEN** an agent runs `nergal ctl obsidian.unpin session_id=S1 path=/srv/outside.md`
- **THEN** the error reason SHALL be `path_denied` and the pin list SHALL NOT change

#### Scenario: Reinjecting into another session with a draft is refused

- **GIVEN** session `S2` has text typed in its input box
- **WHEN** an agent in `S1` runs `nergal ctl obsidian.reinject-note session_id=S2 path=Pinned.md`
- **THEN** the error reason SHALL be `not_ready` and nothing SHALL be pasted

#### Scenario: Pin outside the vault

- **GIVEN** session `S1` has a vault at `/srv/vault`
- **WHEN** an agent runs `nergal ctl obsidian.pin session_id=S1 path=/etc/hosts`
- **THEN** the error reason SHALL be `path_denied` and the pin list SHALL NOT change

#### Scenario: A retired setting is an unknown field

- **WHEN** an agent sends `config` `{"moc_path": "/srv/notes/MOCs", "render_wikilinks": false}`
- **THEN** the error reason SHALL be `invalid_args` with the message "`moc_path` is not an Obsidian setting"
- **AND** no dialog SHALL show and `render_wikilinks` SHALL keep its value

## REMOVED Requirements

### Requirement: Obsidian commands

**Reason**: Three settings leave the config, and several scenarios named them.

**Migration**: See "Obsidian commands for vault notes". A call with a removed field gets `invalid_args`.
