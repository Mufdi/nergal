# session-fs-access Specification

## Purpose
TBD - created by archiving change harden-fs-command-path-traversal. Update Purpose after archive.

## Requirements

### Requirement: Path confinement for session filesystem commands

Every Tauri command that resolves a caller-supplied path against a session base (`read_file_content`, `write_file_content`, `list_directory`, `save_conflict_resolution`, `get_file_conflict_versions`, `read_openspec_artifact`, `write_openspec_artifact`) SHALL validate the resolved path stays within the base before any filesystem read or write, and SHALL return an error without touching the filesystem when it does not. For `read_openspec_artifact`/`write_openspec_artifact`, BOTH caller-controlled inputs (`change_name` and `artifact_path`) SHALL be validated against the openspec base.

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
- **WHEN** `write_openspec_artifact` targets `specs/cap/spec.md` (which `create_dir_all`s the subtree)
- **THEN** the guard walks up to the nearest existing ancestor inside the openspec base and the write succeeds

### Requirement: Agent-driven file access adds protected roots and a .git write rule

The `ctl` file, conflict, OpenSpec and plan-load commands SHALL use the confinement of this capability and SHALL add four rules the webview commands do not have. First, a canonical target inside a protected root (the Nergal config directory, the Nergal data directory, the per-user IPC directory, `~/.claude`, `~/.codex`, `~/.config`, `~/.ssh`, `~/.gnupg`, and `~/.nergal-active`) SHALL be rejected for read and write. Second, a write whose target has a `.git` component below the confinement root SHALL be rejected. Third, when the root is the user's home directory or an ancestor of it, a write whose canonical target lies under the home directory and whose first component below it is a dot-entry SHALL be rejected. Fourth, a write whose canonical target below the root starts with `.claude/` (other than `.claude/plans/`), `.codex/` or `.agents/`, or has the file name `AGENTS.md`, `AGENTS.override.md`, `CLAUDE.md`, `CLAUDE.local.md` or `.mcp.json` at any depth, SHALL be rejected, because those files run hooks and MCP servers when any session next starts in the repository. For `plan.load` the base is the resolved plans directory and the `~/.claude` root is waived for it alone. The `ctl` path guard SHALL also reject a path that crosses a dangling symlink and SHALL write without following a symlink at the final component; the webview commands use the guard without those two rules. The webview commands `read_file_content`, `write_file_content`, `list_directory`, `save_conflict_resolution`, `get_file_conflict_versions`, `read_openspec_artifact` and `write_openspec_artifact` SHALL keep their current behavior.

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

### Requirement: The editor save stays inside the session root

`save_file_if_unchanged` SHALL confine its path to the session root like the other session filesystem commands. It SHALL follow a symlink, also a dangling one, only when the end of the chain is inside the root, and SHALL return an error without a write otherwise. When the path leads to another file than it did when the tab last read it, and that file is below `.git` or is an agent configuration file (the names and folders that `file.write` refuses), it SHALL return an error without a write. While a save runs, the new text SHALL NOT wait on disk under a name that `git add -A` would stage.

#### Scenario: A path outside the root is refused

- **GIVEN** the session root `/home/u/proj` and a file `/home/u/outside.ts` that holds `A`
- **WHEN** `save_file_if_unchanged` is called with `../outside.ts`, with `/home/u/outside.ts`, or with a link in the root to that file
- **THEN** it SHALL return an error, and the file SHALL still hold `A`

#### Scenario: A dangling symlink that ends outside the root is refused

- **GIVEN** `proj/link.ts` is a symlink to `/home/u/later.ts`, which does not exist
- **WHEN** `save_file_if_unchanged` is called with `link.ts` and no expected file
- **THEN** it SHALL return an error, and `/home/u/later.ts` SHALL NOT exist

#### Scenario: A link into git or agent configuration is refused

- **GIVEN** the tab `tool.sh` was read as `A`, and an agent replaced the file with a link to `.git/hooks/pre-commit`, which holds `H`
- **WHEN** `save_file_if_unchanged` is called for `tool.sh` with the expected text `H`
- **THEN** it SHALL return an error, and `.git/hooks/pre-commit` SHALL still hold `H`
- **AND** a dangling link to `.claude/settings.json` SHALL be refused, and that file SHALL NOT exist

#### Scenario: A protected file opened as itself is saved

- **GIVEN** `CLAUDE.md` and `GEMINI.md` were symlinks to `AGENTS.md` when their tabs read them, and `.git/info/exclude` holds `x`
- **WHEN** `save_file_if_unchanged` is called for `CLAUDE.md`, `GEMINI.md` or `.git/info/exclude` with the current text
- **THEN** `AGENTS.md` or `.git/info/exclude` SHALL hold the new text
