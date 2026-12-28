## MODIFIED Requirements

### Requirement: Path confinement for session filesystem commands

Every Tauri command that resolves a caller-supplied path against a session base (`read_file_content`, `write_file_content`, `list_directory`, `save_conflict_resolution`, `get_file_conflict_versions`, `read_openspec_artifact`, `write_openspec_artifact`) SHALL validate the resolved path stays within the base before any filesystem read or write, and SHALL return an error without touching the filesystem when it does not. For `read_openspec_artifact`/`write_openspec_artifact`, BOTH caller-controlled inputs (`change_name` and `artifact_path`) SHALL be validated against the openspec base. `write_openspec_artifact` SHALL accept only a `.md` file inside the folder of an active change, SHALL write only over the text that the caller expects, and SHALL NOT create a folder.

The validation SHALL:
- reject any input containing a parent-directory (`..`) component,
- resolve an absolute input as the target directly (not joined onto the base) and accept it ONLY if it canonicalizes inside the base,
- reject any resolved target whose canonical form does not start with the canonical base (catches symlink escapes and absolute escapes).

#### Scenario: absolute path outside the base is rejected

- **WHEN** `read_file_content` is called with `path = "/etc/passwd"` for a session whose cwd is `/home/u/proj`
- **THEN** the command returns an error and performs no read

#### Scenario: absolute path inside the base is accepted

- **GIVEN** the editor opens a tab whose stored `filePath` is the absolute `/home/u/proj/src/main.rs`
- **WHEN** `read_file_content` is called with that absolute path for a session whose cwd is `/home/u/proj`
- **THEN** the path canonicalizes inside the base and the read succeeds (the editor flow is unbroken)

#### Scenario: openspec change_name traversal is rejected

- **WHEN** `read_openspec_artifact` is called with `change_name = "../../.."` (or an `artifact_path` with `..`)
- **THEN** the command returns an error and reads nothing

#### Scenario: parent-traversal is rejected

- **WHEN** `write_file_content` is called with `path = "../../secret.txt"` for a session cwd `/home/u/proj`
- **THEN** the command returns an error and writes nothing

#### Scenario: symlink escape is rejected

- **GIVEN** `proj/link` is a symlink pointing to `/home/u/.ssh`
- **WHEN** `read_file_content` is called with `path = "link/id_rsa"`
- **THEN** the canonical target does not start with the canonical cwd and the command returns an error

#### Scenario: legitimate nested path is accepted

- **WHEN** `list_directory` is called with `path = "src/components"` for a session cwd `/home/u/proj`
- **THEN** the command resolves `/home/u/proj/src/components` and returns its entries

#### Scenario: new file inside the base is accepted

- **GIVEN** `proj/notes/new.md` does not yet exist
- **WHEN** `write_file_content` is called with `path = "notes/new.md"`
- **THEN** the guard walks up to the nearest existing ancestor, validates it stays within the base, and the write succeeds

#### Scenario: new nested directory under the base is accepted

- **GIVEN** `openspec/changes/x/specs/cap/` does not yet exist
- **WHEN** an agent runs `openspec.write` for `specs/cap/spec.md` of the change `x`
- **THEN** the guard walks up to the nearest existing ancestor inside the openspec base, and the write creates the folders and succeeds
- **AND** `write_openspec_artifact` for the same path creates no folder and no file

### Requirement: Agent-driven file access adds protected roots and a .git write rule

The `ctl` file, conflict, OpenSpec and plan-load commands SHALL use the confinement of this capability and SHALL add four rules the webview commands do not have. First, a canonical target inside a protected root (the Nergal config directory, the Nergal data directory, the per-user IPC directory, `~/.claude`, `~/.codex`, `~/.config`, `~/.ssh`, `~/.gnupg`, and `~/.nergal-active`) SHALL be rejected for read and write. Second, a write whose target has a `.git` component below the confinement root SHALL be rejected. Third, when the root is the user's home directory or an ancestor of it, a write whose canonical target lies under the home directory and whose first component below it is a dot-entry SHALL be rejected. Fourth, a write whose canonical target below the root starts with `.claude/` (other than `.claude/plans/`), `.codex/` or `.agents/`, or has the file name `AGENTS.md`, `AGENTS.override.md`, `CLAUDE.md`, `CLAUDE.local.md` or `.mcp.json` at any depth, SHALL be rejected, because those files run hooks and MCP servers when any session next starts in the repository. For `plan.load` the base is the resolved plans directory and the `~/.claude` root is waived for it alone. The `ctl` path guard SHALL also reject a path that crosses a dangling symlink and SHALL write without following a symlink at the final component; the webview commands use the guard without those two rules. The webview commands `read_file_content`, `write_file_content`, `list_directory`, `save_conflict_resolution`, `get_file_conflict_versions` and `read_openspec_artifact` SHALL keep their current behavior. `write_openspec_artifact` SHALL follow the rules of the path confinement requirement, not these four.

#### Scenario: The extra rule does not reach the webview

- **GIVEN** a session root that holds `.git/info/exclude`
- **WHEN** the webview calls `write_file_content` for `.git/info/exclude`
- **THEN** the write SHALL succeed, and the ctl command `file.write` for the same path SHALL return `path_denied`

#### Scenario: Protected root reached through a relative symlink

- **GIVEN** `proj/link` is a symlink to `../../.ssh` relative to the root
- **WHEN** `file.read path=link/id_rsa` runs through ctl
- **THEN** the error reason SHALL be `path_denied`

#### Scenario: Non-protected sibling of a protected name

- **GIVEN** a directory `proj/.config-backup`
- **WHEN** `file.read path=.config-backup/a.txt` runs through ctl
- **THEN** the read SHALL succeed, because the rule matches whole path components of the canonical roots, not name prefixes
